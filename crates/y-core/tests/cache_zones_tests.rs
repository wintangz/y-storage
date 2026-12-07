use std::collections::BTreeMap;

use y_core::cache_zones::{
    CacheZoneCatalog, CleanupLog, CleanupLogEntry, CleanupOutcome, EMBEDDED_CACHE_ZONES,
    aggregate_cleanup, apply_cleaned_location_measurement, classify_report_cache_zones,
    classify_report_cache_zones_with_catalog,
};
use y_core::model::{
    AppCategory, AttributedApp, AttributionBasis, BreakdownItem, CacheZoneClass, DriveInfo,
    GrowthDelta, RegistryDiscoveryStats, ScanReport, SystemDriveBreakdown, UnattributedItem,
    ZoneKind,
};

#[test]
fn embedded_catalog_parses_validates_and_has_no_internal_conflicts() {
    let cat = CacheZoneCatalog::parse_and_validate(EMBEDDED_CACHE_ZONES)
        .expect("embedded cache_zones.toml must parse and validate");
    assert_eq!(cat.entries.len(), 147);

    // Every seeded pattern must classify itself cleanly with zero equal-specificity conflicts.
    for entry in &cat.entries {
        let synthetic_path = format!(r"C:\Users\Win\{}", entry.pattern);
        let mut conflicts = Vec::new();
        let res = cat.classify_path_with_conflicts(&synthetic_path, &mut conflicts);
        assert!(
            conflicts.is_empty(),
            "embedded catalog conflict for '{}': {conflicts:?}",
            entry.pattern
        );
        let (cls, reason) = res.unwrap_or_else(|| {
            panic!("seeded pattern '{}' failed to classify '{synthetic_path}'", entry.pattern)
        });
        assert_eq!(cls, entry.class);
        assert_eq!(reason, entry.reason);
    }
}

#[test]
fn invalid_overrides_fail_validation_and_fall_back_to_embedded() {
    assert!(CacheZoneCatalog::parse_and_validate("").is_err());
    assert!(
        CacheZoneCatalog::parse_and_validate(
            r#"[[entries]]
pattern = 'C:\Temp'
class = "green"
reason = "Has drive letter"
"#
        )
        .is_err()
    );
    assert!(
        CacheZoneCatalog::parse_and_validate(
            r#"[[entries]]
pattern = 'AppData\Local\Temp'
class = "green"
reason = "   "
"#
        )
        .is_err()
    );

    let tmp_dir = std::env::temp_dir().join(format!(
        "y_storage_cache_zones_override_test_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();

    // Invalid override -> warns + falls back to embedded
    let override_path = tmp_dir.join("cache_zones.toml");
    std::fs::write(&override_path, "not valid toml = [").unwrap();
    let (cat_fallback, src_fallback) = CacheZoneCatalog::load_for_exe_dir(Some(&tmp_dir));
    assert_eq!(src_fallback, "embedded");
    assert!(
        cat_fallback
            .classify_path(r"C:\Users\Win\AppData\Local\NVIDIA\DXCache")
            .is_some()
    );

    // Valid override -> loads override
    std::fs::write(
        &override_path,
        r#"[[entries]]
pattern = 'Custom\CacheZone'
class = "green"
reason = "Override test entry."
"#,
    )
    .unwrap();
    let (cat_override, src_override) = CacheZoneCatalog::load_for_exe_dir(Some(&tmp_dir));
    assert_eq!(src_override, override_path.display().to_string());
    assert_eq!(
        cat_override.classify_path(r"D:\Work\Custom\CacheZone"),
        Some((CacheZoneClass::Green, "Override test entry."))
    );

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn suffix_matching_respects_whole_segment_boundaries_and_rejects_raw_substrings() {
    let cat = CacheZoneCatalog::embedded();

    // Positive matches: exact suffixes, case-insensitive, forward slashes, relocated roots, deeper children
    let expected_yellow = [
        r"C:\Users\Win\AppData\Local\NVIDIA\DXCache",
        r"c:/users/win/appdata/local/nvidia/glcache",
        r"C:\Users\Win\AppData\Local\AMD\DxCache",
        r"C:\Users\Win\AppData\Local\AMD\DxcCache",
        r"C:\Users\Win\AppData\Local\AMD\VkCache",
        r"C:\Users\Win\AppData\Local\D3DSCache",
        r"C:\Users\Win\AppData\Local\Intel\ShaderCache",
        r"C:\Users\Win\AppData\Local\Intel\DXCache",
        r"C:\ProgramData\Microsoft\Search",
        r"C:\Users\Win\AppData\Local\Spotify\Storage",
        r"C:\Users\Win\AppData\Local\Spotify\Data",
        r"C:\Users\Win\AppData\Roaming\discord\Cache",
        r"C:\Users\Win\AppData\Roaming\discord\Code Cache",
        r"C:\Users\Win\AppData\Roaming\discord\GPUCache",
        r"E:\ToolCaches\npm-cache",
        r"C:\Users\Win\AppData\Local\pip\Cache",
        r"C:\Users\Win\AppData\Local\NuGet\v3-cache",
        r"D:\Dev\.nuget\packages",
        r"D:\Dev\.cargo\registry\cache",
        r"Y:\Apps\Rust\cargo\registry\cache",
    ];
    for p in expected_yellow {
        let res = cat.classify_path(p);
        assert_eq!(
            res.map(|(c, _)| c),
            Some(CacheZoneClass::Yellow),
            "expected YELLOW for '{p}', got {res:?}"
        );
    }

    let expected_green = [
        r"C:\ProgramData\NVIDIA Corporation\Downloader",
        r"C:\Users\Win\AppData\Local\CrashDumps",
        r"C:\Users\Win\AppData\Local\Microsoft\Windows\Explorer",
        r"C:\Users\Win\AppData\Local\Temp",
        r"C:\Users\Win\AppData\Local\Temp\SubInstaller",
        r"C:\Windows\Temp",
        r"C:\Users\Win\AppData\Local\SquirrelTemp",
        r"D:\SteamLibrary\steamapps\temp",
    ];
    for p in expected_green {
        let res = cat.classify_path(p);
        assert_eq!(
            res.map(|(c, _)| c),
            Some(CacheZoneClass::Green),
            "expected GREEN for '{p}', got {res:?}"
        );
    }

    // Negative matches: substring near-misses and broader parent folders must NOT classify
    let must_not_match = [
        r"C:\Users\Win\AppData\Local\MyNVIDIA\DXCache",
        r"C:\Users\Win\AppData\Local\NVIDIA\DXCacheBackup",
        r"C:\Users\Win\AppData\Local\Temporary",
        r"C:\Users\Win\AppData\Roaming\Microsoft\Templates",
        r"D:\Tools\npm-cache-old",
        r"C:\Users\Win\AppData\Local\SuperD3DSCache",
        r"C:\Users\Win\AppData\Local\CrashDumpsArchive",
        r"C:\Users\Win\AppData\Local\TempBackup\Work",
        r"C:\Users\Win\AppData\Roaming\discord",
        r"C:\Users\Win\AppData\Local\Spotify",
        r"C:\Users\Win\AppData\Local\NuGet",
        r"C:\Users\Win\AppData\Local\pip",
        r"C:\Program Files\EA Games\FIFA 23",
        r"C:\Users\Win\Documents",
        r"C:\ProgramData\Package Cache\{11111111-2222-3333-4444-555555555555}",
    ];
    for p in must_not_match {
        assert_eq!(
            cat.classify_path(p),
            None,
            "path '{p}' must NOT classify via raw substring or parent match"
        );
    }
}

#[test]
fn longer_pattern_wins_over_shorter_pattern_regardless_of_order() {
    let raw = r#"
[[entries]]
pattern = 'Temp'
class = "yellow"
reason = "Generic temp"

[[entries]]
pattern = 'AppData\Local\Temp'
class = "green"
reason = "Specific Windows user Temp"

[[entries]]
pattern = 'Local\Temp'
class = "yellow"
reason = "Medium temp"
"#;
    let cat = CacheZoneCatalog::parse_and_validate(raw).unwrap();
    assert_eq!(
        cat.classify_path(r"C:\Users\Win\AppData\Local\Temp"),
        Some((CacheZoneClass::Green, "Specific Windows user Temp"))
    );
    assert_eq!(
        cat.classify_path(r"C:\Users\Win\AppData\Local\Temp\Nested"),
        Some((CacheZoneClass::Green, "Specific Windows user Temp"))
    );
}

#[test]
fn equal_specificity_conflicts_resolve_to_no_class_and_log() {
    let raw = r#"
[[entries]]
pattern = 'Alpha\Beta'
class = "green"
reason = "Rule A"

[[entries]]
pattern = 'Gamma\Delta'
class = "yellow"
reason = "Rule B"

[[entries]]
pattern = 'Dup\Zone'
class = "green"
reason = "Dup 1"

[[entries]]
pattern = 'Dup\Zone'
class = "yellow"
reason = "Dup 2"
"#;
    let cat = CacheZoneCatalog::parse_and_validate(raw).unwrap();

    let mut c1 = Vec::new();
    assert_eq!(
        cat.classify_path_with_conflicts(r"D:\Alpha\Beta\Gamma\Delta", &mut c1),
        None
    );
    assert_eq!(c1.len(), 1);
    assert!(c1[0].contains("equal-specificity conflict"));

    let mut c2 = Vec::new();
    assert_eq!(
        cat.classify_path_with_conflicts(r"C:\Users\Win\Dup\Zone", &mut c2),
        None
    );
    assert_eq!(c2.len(), 1);
    assert!(c2[0].contains("equal-specificity conflict"));
}

#[test]
fn report_classification_leaves_bytes_untouched_and_yellow_never_enters_reclaimable() {
    let mut report = ScanReport {
        scan_timestamp_unix: 1000,
        scan_timestamp_display: "2026-12-07 17:00:00".into(),
        duration_ms: 50,
        drives: vec![DriveInfo {
            letter: 'C',
            root: r"C:\".into(),
            total_bytes: 500_000_000,
            free_bytes: 200_000_000,
            used_bytes: 300_000_000,
            is_system_drive: true,
            full_walk_enabled: true,
            exclusions: vec![],
            last_scanned_unix: Some(1000),
            last_scanned_display: Some("2026-12-07 17:00:00".into()),
        }],
        registry_stats: RegistryDiscoveryStats {
            raw_display_name_entries: 2,
            raw_with_install_location: 2,
            canonical_apps: 2,
            canonical_with_direct_install_location: 2,
            canonical_with_inferred_install_location: 0,
        },
        apps: vec![
            AttributedApp {
                id: "reg:nvidia-driver".into(),
                display_name: "NVIDIA Graphics Driver".into(),
                publishers: vec!["NVIDIA Corporation".into()],
                install_location: None,
                total_bytes: 2_000_000_000,
                previous_bytes: None,
                growth: GrowthDelta::NoBaseline,
                per_drive_growth: BTreeMap::new(),
                no_touch: None,
                bases: vec![AttributionBasis::Token],
                items: vec![
                    BreakdownItem {
                        path: r"C:\ProgramData\NVIDIA Corporation\Downloader".into(),
                        bytes: 1_500_000_000,
                        zone: Some(ZoneKind::Green),
                        qualifier: None,
                        basis: Some(AttributionBasis::Token),
                        basis_detail: None,
                        no_touch: None,
                        drive_letter: 'C',
                        cache_class: None,
                        cache_reason: None,
                    },
                    BreakdownItem {
                        path: r"C:\Program Files\NVIDIA Corporation\DisplayDriver".into(),
                        bytes: 500_000_000,
                        zone: Some(ZoneKind::Body),
                        qualifier: None,
                        basis: Some(AttributionBasis::InstallLocation),
                        basis_detail: None,
                        no_touch: None,
                        drive_letter: 'C',
                        cache_class: None,
                        cache_reason: None,
                    },
                ],
                carved_out_apps: vec![],
                dependencies: vec![],
                display_icon: None,
                icon_rgba: None,
                category: AppCategory::Utilities,
                category_basis: String::new(),
            },
            AttributedApp {
                id: "reg:discord".into(),
                display_name: "Discord".into(),
                publishers: vec!["Discord Inc.".into()],
                install_location: None,
                total_bytes: 300_000_000,
                previous_bytes: None,
                growth: GrowthDelta::NoBaseline,
                per_drive_growth: BTreeMap::new(),
                no_touch: None,
                bases: vec![AttributionBasis::ExactName],
                items: vec![BreakdownItem {
                    path: r"C:\Users\Win\AppData\Roaming\discord\Cache".into(),
                    bytes: 300_000_000,
                    zone: Some(ZoneKind::Red),
                    qualifier: None,
                    basis: Some(AttributionBasis::ExactName),
                    basis_detail: None,
                    no_touch: None,
                    drive_letter: 'C',
                    cache_class: None,
                    cache_reason: None,
                }],
                carved_out_apps: vec![],
                dependencies: vec![],
                display_icon: None,
                icon_rgba: None,
                category: AppCategory::Communication,
                category_basis: String::new(),
            },
        ],
        shared_caches: vec![
            BreakdownItem {
                path: r"C:\Users\Win\AppData\Local\Temp".into(),
                bytes: 2_400_000_000,
                zone: Some(ZoneKind::Green),
                qualifier: None,
                basis: None,
                basis_detail: None,
                no_touch: None,
                drive_letter: 'C',
                cache_class: None,
                cache_reason: None,
            },
            BreakdownItem {
                path: r"C:\Users\Win\AppData\Local\NVIDIA\DXCache".into(),
                bytes: 7_900_000_000,
                zone: Some(ZoneKind::Green),
                qualifier: None,
                basis: None,
                basis_detail: None,
                no_touch: None,
                drive_letter: 'C',
                cache_class: None,
                cache_reason: None,
            },
        ],
        shared_caches_total_bytes: 10_300_000_000,
        your_files: vec![BreakdownItem {
            path: r"C:\Users\Win\Documents".into(),
            bytes: 1_000_000,
            zone: None,
            qualifier: None,
            basis: None,
            basis_detail: None,
            no_touch: None,
            drive_letter: 'C',
            cache_class: None,
            cache_reason: None,
        }],
        your_files_total_bytes: 1_000_000,
        windows_system: vec![SystemDriveBreakdown {
            drive_letter: 'C',
            root_files: vec![],
            os_folders: vec![],
            remainder_bytes: 100_000_000,
            hardlink_overlap_bytes: 0,
            total_bytes: 100_000_000,
            scanned_non_system_bytes: 12_601_000_000,
            drive_used_bytes: 12_701_000_000,
            drive_free_bytes: 87_299_000_000,
            drive_total_bytes: 100_000_000_000,
        }],
        windows_system_total_bytes: 100_000_000,
        unattributed: vec![
            UnattributedItem {
                path: r"C:\ProgramData\Microsoft\Search".into(),
                bytes: 95_000_000,
                drive_letter: 'C',
                zone_hint: Some(ZoneKind::Red),
                is_loose_files: false,
                cache_class: None,
                cache_reason: None,
            },
            UnattributedItem {
                path: r"C:\Users\Win\AppData\Roaming\Microsoft\Templates".into(),
                bytes: 34_000_000,
                drive_letter: 'C',
                zone_hint: Some(ZoneKind::Red),
                is_loose_files: false,
                cache_class: None,
                cache_reason: None,
            },
        ],
        unattributed_total_bytes: 129_000_000,
        reverse_dependencies: vec![],
        installed_registry_names: vec![],
        catalog_source: "embedded".into(),
        cache_zones_source: String::new(),
        warnings: vec![],
        applied_containers: None,
        applied_zones: None,
        evidence_curated_conflicts: vec![],
    };

    classify_report_cache_zones(&mut report);
    assert_eq!(report.cache_zones_source, "embedded");

    // Zero byte/owner mutation
    assert_eq!(report.apps[0].total_bytes, 2_000_000_000);
    assert_eq!(report.apps[1].total_bytes, 300_000_000);
    assert_eq!(report.shared_caches_total_bytes, 10_300_000_000);
    assert_eq!(report.your_files_total_bytes, 1_000_000);
    assert_eq!(report.windows_system_total_bytes, 100_000_000);
    assert_eq!(report.unattributed_total_bytes, 129_000_000);

    // Unmatched locations have no class
    assert_eq!(report.apps[0].items[1].cache_class, None);
    assert_eq!(report.apps[0].items[1].cache_reason, None);
    assert_eq!(report.your_files[0].cache_class, None);
    assert_eq!(report.unattributed[1].cache_class, None);

    // Aggregation: GREEN reclaimable excludes YELLOW completely, sorted descending inside each group
    let sum = aggregate_cleanup(&report);
    assert_eq!(sum.green_rows.len(), 2);
    assert_eq!(sum.green_reclaimable_bytes, 3_900_000_000);
    assert_eq!(sum.green_rows[0].path, r"C:\Users\Win\AppData\Local\Temp");
    assert_eq!(sum.green_rows[0].owner, "Shared & system caches");
    assert_eq!(
        sum.green_rows[1].path,
        r"C:\ProgramData\NVIDIA Corporation\Downloader"
    );
    assert_eq!(sum.green_rows[1].owner, "NVIDIA Graphics Driver");

    assert_eq!(sum.yellow_rows.len(), 3);
    assert_eq!(sum.yellow_total_bytes, 8_295_000_000);
    assert_eq!(
        sum.yellow_rows[0].path,
        r"C:\Users\Win\AppData\Local\NVIDIA\DXCache"
    );
    assert_eq!(
        sum.yellow_rows[1].path,
        r"C:\Users\Win\AppData\Roaming\discord\Cache"
    );
    assert_eq!(sum.yellow_rows[1].owner, "Discord");
    assert_eq!(sum.yellow_rows[2].path, r"C:\ProgramData\Microsoft\Search");
    assert_eq!(sum.yellow_rows[2].owner, "Unattributed");

    // Re-running with custom catalog replaces labels cleanly
    let custom = CacheZoneCatalog::parse_and_validate(
        r#"[[entries]]
pattern = 'Documents'
class = "yellow"
reason = "Test custom"
"#,
    )
    .unwrap();
    classify_report_cache_zones_with_catalog(&mut report, &custom, "custom-test");
    assert_eq!(report.cache_zones_source, "custom-test");
    assert_eq!(report.apps[0].items[0].cache_class, None);
    assert_eq!(report.your_files[0].cache_class, Some(CacheZoneClass::Yellow));
}

#[test]
fn detailed_classifier_reports_exact_segment_count_and_log_roundtrips_atomically() {
    let cat = CacheZoneCatalog::embedded();
    let m = cat
        .classify_path_detailed(r"C:\Users\Win\AppData\Local\Temp\Sub")
        .expect("Temp should classify");
    assert_eq!(m.class, CacheZoneClass::Green);
    assert_eq!(m.matched_segment_count, 3);

    let tmp_dir = std::env::temp_dir().join(format!(
        "y_storage_cleanup_log_test_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let log_path = tmp_dir.join("cleanup_log.json");

    let mut log = CleanupLog::default();
    log.append(CleanupLogEntry {
        timestamp_unix: 1_795_800_000,
        timestamp_display: "2026-12-07 18:10:00".into(),
        owner: "Shared & system caches".into(),
        path: r"C:\Users\Win\AppData\Local\SquirrelTemp".into(),
        class: CacheZoneClass::Green,
        bytes_before: 32_064,
        bytes_freed: 32_064,
        skipped_files: 0,
        skipped_paths: Vec::new(),
        outcome: CleanupOutcome::Cleaned,
    });
    log.append(CleanupLogEntry {
        timestamp_unix: 1_795_800_010,
        timestamp_display: "2026-12-07 18:10:10".into(),
        owner: "Discord".into(),
        path: r"C:\Users\Win\AppData\Roaming\discord\Cache".into(),
        class: CacheZoneClass::Yellow,
        bytes_before: 500_000,
        bytes_freed: 0,
        skipped_files: 0,
        skipped_paths: Vec::new(),
        outcome: CleanupOutcome::Refused {
            reason: "Discord is running — close it to clean".into(),
        },
    });
    log.save_atomic(&log_path).unwrap();

    let reloaded = CleanupLog::load_or_default(&log_path);
    assert_eq!(reloaded, log);
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn in_place_clean_merge_updates_app_pool_and_reconciliation_to_zero_diff() {
    let mut report = ScanReport {
        scan_timestamp_unix: 2000,
        scan_timestamp_display: "2026-12-07 18:15:00".into(),
        duration_ms: 100,
        drives: vec![DriveInfo {
            letter: 'C',
            root: r"C:\".into(),
            total_bytes: 100_000_000,
            free_bytes: 70_000_000,
            used_bytes: 30_000_000,
            is_system_drive: true,
            full_walk_enabled: true,
            exclusions: vec![],
            last_scanned_unix: Some(2000),
            last_scanned_display: Some("2026-12-07 18:15:00".into()),
        }],
        registry_stats: RegistryDiscoveryStats {
            raw_display_name_entries: 1,
            raw_with_install_location: 1,
            canonical_apps: 1,
            canonical_with_direct_install_location: 1,
            canonical_with_inferred_install_location: 0,
        },
        apps: vec![AttributedApp {
            id: "reg:nvidia".into(),
            display_name: "NVIDIA Graphics Driver".into(),
            publishers: vec!["NVIDIA".into()],
            install_location: None,
            total_bytes: 15_000_000,
            previous_bytes: Some(10_000_000),
            growth: GrowthDelta::Changed(5_000_000),
            per_drive_growth: BTreeMap::from([('C', GrowthDelta::Changed(5_000_000))]),
            no_touch: None,
            bases: vec![AttributionBasis::Token],
            items: vec![
                BreakdownItem {
                    path: r"C:\ProgramData\NVIDIA Corporation\Downloader".into(),
                    bytes: 10_000_000,
                    zone: Some(ZoneKind::Green),
                    qualifier: None,
                    basis: Some(AttributionBasis::Token),
                    basis_detail: None,
                    no_touch: None,
                    drive_letter: 'C',
                    cache_class: Some(CacheZoneClass::Green),
                    cache_reason: Some("leftovers".into()),
                },
                BreakdownItem {
                    path: r"C:\Program Files\NVIDIA Corporation\Driver".into(),
                    bytes: 5_000_000,
                    zone: Some(ZoneKind::Body),
                    qualifier: None,
                    basis: Some(AttributionBasis::InstallLocation),
                    basis_detail: None,
                    no_touch: None,
                    drive_letter: 'C',
                    cache_class: None,
                    cache_reason: None,
                },
            ],
            carved_out_apps: vec![],
            dependencies: vec![],
            display_icon: None,
            icon_rgba: None,
            category: AppCategory::Utilities,
            category_basis: String::new(),
        }],
        shared_caches: vec![BreakdownItem {
            path: r"C:\Users\Win\AppData\Local\SquirrelTemp".into(),
            bytes: 2_000_000,
            zone: Some(ZoneKind::Green),
            qualifier: None,
            basis: None,
            basis_detail: None,
            no_touch: None,
            drive_letter: 'C',
            cache_class: Some(CacheZoneClass::Green),
            cache_reason: Some("temp".into()),
        }],
        shared_caches_total_bytes: 2_000_000,
        your_files: vec![],
        your_files_total_bytes: 0,
        windows_system: vec![SystemDriveBreakdown {
            drive_letter: 'C',
            root_files: vec![],
            os_folders: vec![],
            remainder_bytes: 13_000_000,
            hardlink_overlap_bytes: 0,
            total_bytes: 13_000_000,
            scanned_non_system_bytes: 17_000_000,
            drive_used_bytes: 30_000_000,
            drive_free_bytes: 70_000_000,
            drive_total_bytes: 100_000_000,
        }],
        windows_system_total_bytes: 13_000_000,
        unattributed: vec![],
        unattributed_total_bytes: 0,
        reverse_dependencies: vec![],
        installed_registry_names: vec![],
        catalog_source: "embedded".into(),
        cache_zones_source: "embedded".into(),
        warnings: vec![],
        applied_containers: None,
        applied_zones: None,
        evidence_curated_conflicts: vec![],
    };

    assert!(apply_cleaned_location_measurement(
        &mut report,
        r"C:\ProgramData\NVIDIA Corporation\Downloader",
        0,
        Some(('C', 100_000_000, 80_000_000, 20_000_000)),
    ));
    assert_eq!(report.apps[0].total_bytes, 5_000_000);
    assert_eq!(report.apps[0].growth, GrowthDelta::Changed(-5_000_000));
    assert_eq!(
        report.apps[0].per_drive_growth.get(&'C'),
        Some(&GrowthDelta::Changed(-5_000_000))
    );
    assert!(apply_cleaned_location_measurement(
        &mut report,
        r"C:\Users\Win\AppData\Local\SquirrelTemp",
        0,
        Some(('C', 100_000_000, 82_000_000, 18_000_000)),
    ));
    assert_eq!(report.shared_caches_total_bytes, 0);

    let sys = &report.windows_system[0];
    let apps_c = report.total_apps_bytes_on_drive('C');
    let caches_c = report.total_shared_caches_on_drive('C');
    let total_accounted = apps_c + caches_c + sys.total_bytes + sys.drive_free_bytes - sys.hardlink_overlap_bytes;
    assert_eq!(total_accounted, sys.drive_total_bytes);
}

#[test]
fn cleanup_log_round_trip_preserves_skipped_paths_and_handles_legacy_json() {
    let tmp_dir = std::path::PathBuf::from("target").join(format!(
        "test_tmp/cleanup_log_skip_details_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let log_path = tmp_dir.join("cleanup_log.json");

    let twenty_samples: Vec<String> = (1..=20)
        .map(|i| format!(r"C:\Users\Win\AppData\Local\Temp\locked_{i:02}.tmp"))
        .collect();
    let partial_overflow = CleanupLogEntry {
        timestamp_unix: 1_795_900_000,
        timestamp_display: "2026-12-07 19:00:00".into(),
        owner: "Shared & system caches".into(),
        path: r"C:\Users\Win\AppData\Local\Temp".into(),
        class: CacheZoneClass::Green,
        bytes_before: 100_000,
        bytes_freed: 75_000,
        skipped_files: 25,
        skipped_paths: twenty_samples.clone(),
        outcome: CleanupOutcome::PartiallyCleaned,
    };
    assert_eq!(partial_overflow.unshown_skipped_count(), 5);

    let partial_exact = CleanupLogEntry {
        timestamp_unix: 1_795_900_010,
        timestamp_display: "2026-12-07 19:00:10".into(),
        owner: "Shared & system caches".into(),
        path: r"C:\Users\Win\AppData\Local\SquirrelTemp".into(),
        class: CacheZoneClass::Green,
        bytes_before: 2_000,
        bytes_freed: 1_000,
        skipped_files: 2,
        skipped_paths: vec![
            r"C:\Users\Win\AppData\Local\SquirrelTemp\a.lock".into(),
            r"C:\Users\Win\AppData\Local\SquirrelTemp\b.lock".into(),
        ],
        outcome: CleanupOutcome::PartiallyCleaned,
    };
    assert_eq!(partial_exact.unshown_skipped_count(), 0);

    let underflow_guard = CleanupLogEntry {
        skipped_files: 1,
        ..partial_exact.clone()
    };
    assert_eq!(underflow_guard.unshown_skipped_count(), 0);

    let mut log = CleanupLog::default();
    log.append(partial_overflow);
    log.append(partial_exact);
    log.save_atomic(&log_path).unwrap();

    let reloaded = CleanupLog::load_or_default(&log_path);
    assert_eq!(reloaded, log);
    assert_eq!(reloaded.entries[0].skipped_paths, twenty_samples);
    assert_eq!(reloaded.entries[0].unshown_skipped_count(), 5);
    assert_eq!(reloaded.entries[1].unshown_skipped_count(), 0);

    // Pre-round-038 cleanup_log.json (missing `skipped_paths`) deserializes cleanly.
    let legacy_json = r#"{
  "entries": [
    {
      "timestamp_unix": 1795800000,
      "timestamp_display": "2026-12-07 18:10:00",
      "owner": "Shared & system caches",
      "path": "C:\\Users\\Win\\AppData\\Local\\SquirrelTemp",
      "class": "green",
      "bytes_before": 32064,
      "bytes_freed": 30000,
      "skipped_files": 3,
      "outcome": { "status": "partially_cleaned" }
    }
  ]
}"#;
    let legacy_path = tmp_dir.join("legacy_cleanup_log.json");
    std::fs::write(&legacy_path, legacy_json).unwrap();
    let loaded_legacy = CleanupLog::load_or_default(&legacy_path);
    assert_eq!(loaded_legacy.entries.len(), 1);
    assert!(loaded_legacy.entries[0].skipped_paths.is_empty());
    assert_eq!(loaded_legacy.entries[0].skipped_files, 3);
    assert_eq!(loaded_legacy.entries[0].unshown_skipped_count(), 3);

    // Empty `skipped_paths` is omitted cleanly during serialization.
    let serialized_legacy = serde_json::to_string(&loaded_legacy).unwrap();
    assert!(!serialized_legacy.contains("skipped_paths"));

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn hand_authored_ai_and_unreal_patterns_classify_yellow() {
    let cat = CacheZoneCatalog::parse_and_validate(EMBEDDED_CACHE_ZONES)
        .expect("embedded cache_zones.toml must parse and validate");
    assert_eq!(cat.entries.len(), 147);

    for (path, expected_substr) in [
        (r"C:\Users\X\.cache\huggingface", "Hugging Face cache"),
        (
            r"D:\ML\Cache\.cache\huggingface\hub\models--org--repo",
            "Hugging Face cache",
        ),
        (r"C:\Users\X\.ollama\models", "Ollama downloaded models"),
        (
            r"E:\LLM\.ollama\models\blobs",
            "Ollama downloaded models",
        ),
        (
            r"C:\Users\X\AppData\Local\UnrealEngine\Common\DerivedDataCache",
            "Unreal Engine derived data cache",
        ),
    ] {
        let mut conflicts = Vec::new();
        let res = cat
            .classify_path_with_conflicts(path, &mut conflicts)
            .unwrap_or_else(|| panic!("expected '{path}' to classify YELLOW"));
        assert!(
            conflicts.is_empty(),
            "unexpected conflict for '{path}': {conflicts:?}"
        );
        assert_eq!(res.0, CacheZoneClass::Yellow, "expected Yellow for '{path}'");
        assert!(
            res.1.contains(expected_substr),
            "unexpected reason for '{path}': {}",
            res.1
        );
    }

    for non_match in [
        r"C:\Users\X\.ollama\config",
        r"C:\Users\X\.cache\huggingface-backup",
        r"C:\Users\X\AppData\Local\UnrealEngine\Common\Saved",
    ] {
        assert_eq!(
            cat.classify_path(non_match),
            None,
            "unexpected classification for '{non_match}'"
        );
    }
}

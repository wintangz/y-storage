use std::collections::BTreeMap;
use std::fs;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::process::Command;

use y_core::cache_zones::{CacheZoneCatalog, CleanupOutcome};
use y_core::model::{
    AppCategory, AttributedApp, AttributionBasis, BreakdownItem, CacheZoneClass, GrowthDelta,
    ZoneKind,
};
use y_platform_windows::cleaner::{
    CleanRefusalReason, CleanTarget, OwnerExeSet, clean_classified_location_with_catalog,
    match_running_owner_exe, owner_exe_set_for_app,
};
use y_platform_windows::scanner::measure_directory_bytes;

struct TempDirGuard(std::path::PathBuf);

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("target")
            .join("test_tmp")
            .join(format!("{prefix}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn guard_refuses_unclassified_drive_root_profile_root_and_short_paths() {
    let tmp = TempDirGuard::new("y_storage_guard_refusal");
    let unclassified = tmp.path().join("PersonalWork");
    fs::create_dir_all(&unclassified).unwrap();
    let keep_file = unclassified.join("notes.txt");
    fs::write(&keep_file, b"important").unwrap();

    let cat = CacheZoneCatalog::embedded();
    let prof_root = tmp.path().join("FakeProfile");
    fs::create_dir_all(&prof_root).unwrap();
    let profile_roots = vec![prof_root.to_string_lossy().to_string()];

    // (a) Unclassified path -> refused, contents untouched
    let res_unclass = clean_classified_location_with_catalog(
        &CleanTarget {
            path: unclassified.to_string_lossy().to_string(),
            class: CacheZoneClass::Green,
            reason: "should refuse".into(),
        },
        cat,
        &profile_roots,
    );
    assert_eq!(res_unclass.refused, Some(CleanRefusalReason::UnclassifiedPath));
    assert_eq!(res_unclass.bytes_removed, 0);
    assert!(keep_file.exists());

    // (b) Class mismatch -> refused
    let temp_target = tmp.path().join("AppData").join("Local").join("Temp");
    fs::create_dir_all(&temp_target).unwrap();
    let res_mismatch = clean_classified_location_with_catalog(
        &CleanTarget {
            path: temp_target.to_string_lossy().to_string(),
            class: CacheZoneClass::Yellow,
            reason: "wrong class".into(),
        },
        cat,
        &profile_roots,
    );
    assert_eq!(
        res_mismatch.refused,
        Some(CleanRefusalReason::ClassMismatch {
            requested: CacheZoneClass::Yellow,
            actual: CacheZoneClass::Green,
        })
    );

    // (b) Drive root -> refused even if custom catalog classifies pattern
    let root_cat = CacheZoneCatalog::parse_and_validate(
        r#"[[entries]]
pattern = 'Users'
class = "green"
reason = "test"
"#,
    )
    .unwrap();
    let res_drive_root = clean_classified_location_with_catalog(
        &CleanTarget {
            path: r"C:\".into(),
            class: CacheZoneClass::Green,
            reason: "drive root".into(),
        },
        cat,
        &profile_roots,
    );
    assert_eq!(res_drive_root.refused, Some(CleanRefusalReason::UnclassifiedPath));

    let res_drive_root_classified = clean_classified_location_with_catalog(
        &CleanTarget {
            path: r"C:\".into(),
            class: CacheZoneClass::Green,
            reason: "drive root".into(),
        },
        &CacheZoneCatalog::parse_and_validate(
            r#"[[entries]]
pattern = 'Temp'
class = "green"
reason = "test"
"#,
        )
        .unwrap(),
        &profile_roots,
    );
    assert_eq!(
        res_drive_root_classified.refused,
        Some(CleanRefusalReason::UnclassifiedPath)
    );

    // (b) Profile root -> refused even when a matching segment exists
    let prof_cat = CacheZoneCatalog::parse_and_validate(
        r#"[[entries]]
pattern = 'FakeProfile'
class = "green"
reason = "test"
"#,
    )
    .unwrap();
    let res_prof = clean_classified_location_with_catalog(
        &CleanTarget {
            path: prof_root.to_string_lossy().to_string(),
            class: CacheZoneClass::Green,
            reason: "test".into(),
        },
        &prof_cat,
        &profile_roots,
    );
    assert_eq!(res_prof.refused, Some(CleanRefusalReason::ProfileRoot));

    let res_users = clean_classified_location_with_catalog(
        &CleanTarget {
            path: r"C:\Users".into(),
            class: CacheZoneClass::Green,
            reason: "test".into(),
        },
        &root_cat,
        &profile_roots,
    );
    assert_eq!(res_users.refused, Some(CleanRefusalReason::ProfileRoot));
}

#[test]
fn clean_deletes_contents_while_target_folder_survives() {
    let tmp = TempDirGuard::new("y_storage_clean_contents");
    let target = tmp.path().join("AppData").join("Local").join("SquirrelTemp");
    let nested = target.join("sub_a").join("sub_b");
    fs::create_dir_all(&nested).unwrap();

    let f1 = target.join("SquirrelSetup.log");
    let f2 = nested.join("stage.bin");
    fs::write(&f1, vec![b'a'; 1234]).unwrap();
    fs::write(&f2, vec![b'b'; 5678]).unwrap();

    // Also make one file read-only to confirm read-only cache leftovers still delete cleanly.
    let mut perms = fs::metadata(&f2).unwrap().permissions();
    perms.set_readonly(true);
    fs::set_permissions(&f2, perms).unwrap();

    assert_eq!(
        measure_directory_bytes(&target.to_string_lossy()),
        1234 + 5678
    );

    let res = clean_classified_location_with_catalog(
        &CleanTarget {
            path: target.to_string_lossy().to_string(),
            class: CacheZoneClass::Green,
            reason: "Squirrel temp".into(),
        },
        CacheZoneCatalog::embedded(),
        &[],
    );
    assert_eq!(res.refused, None);
    assert_eq!(res.files_removed, 2);
    assert_eq!(res.dirs_removed, 2);
    assert_eq!(res.bytes_removed, 1234 + 5678);
    assert_eq!(res.skipped_files, 0);
    assert_eq!(res.to_outcome(), CleanupOutcome::Cleaned);

    // Target folder itself survives and is now empty (0 B).
    assert!(target.is_dir());
    assert_eq!(measure_directory_bytes(&target.to_string_lossy()), 0);
    assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
}

#[test]
fn clean_removes_junction_as_link_without_touching_target_contents() {
    let tmp = TempDirGuard::new("y_storage_clean_junction");
    let cache_dir = tmp.path().join("AppData").join("Local").join("Temp");
    let precious_dir = tmp.path().join("PreciousUserData");
    fs::create_dir_all(&cache_dir).unwrap();
    fs::create_dir_all(&precious_dir).unwrap();

    let precious_file = precious_dir.join("family_photos.dat");
    fs::write(&precious_file, b"DO_NOT_TOUCH").unwrap();
    let cache_file = cache_dir.join("junk.tmp");
    fs::write(&cache_file, b"12345").unwrap();

    let junction_path = cache_dir.join("LinkedFolder");
    let status = Command::new("cmd")
        .args([
            "/C",
            "mklink",
            "/J",
            &junction_path.to_string_lossy(),
            &precious_dir.to_string_lossy(),
        ])
        .status()
        .expect("run mklink /J");
    assert!(status.success(), "mklink /J failed");

    let res = clean_classified_location_with_catalog(
        &CleanTarget {
            path: cache_dir.to_string_lossy().to_string(),
            class: CacheZoneClass::Green,
            reason: "Temp".into(),
        },
        CacheZoneCatalog::embedded(),
        &[],
    );
    assert_eq!(res.refused, None);
    assert_eq!(res.files_removed, 1);
    assert_eq!(res.bytes_removed, 5);
    assert_eq!(res.links_removed, 1);
    assert_eq!(res.skipped_files, 0);

    // Junction link is gone, cache_dir survives, AND precious target + file are 100% intact.
    assert!(cache_dir.is_dir());
    assert!(!junction_path.exists());
    assert!(precious_file.exists());
    assert_eq!(fs::read(&precious_file).unwrap(), b"DO_NOT_TOUCH");

    // Also verify a junction passed AS the target root itself is refused.
    let top_junction = tmp.path().join("AppData").join("Local").join("CrashDumps");
    let status2 = Command::new("cmd")
        .args([
            "/C",
            "mklink",
            "/J",
            &top_junction.to_string_lossy(),
            &precious_dir.to_string_lossy(),
        ])
        .status()
        .expect("run mklink /J for root");
    assert!(status2.success());
    let res_root = clean_classified_location_with_catalog(
        &CleanTarget {
            path: top_junction.to_string_lossy().to_string(),
            class: CacheZoneClass::Green,
            reason: "CrashDumps".into(),
        },
        CacheZoneCatalog::embedded(),
        &[],
    );
    assert_eq!(res_root.refused, Some(CleanRefusalReason::TargetIsReparsePoint));
    assert!(precious_file.exists());
}

#[test]
fn clean_skips_and_counts_locked_file_without_blocking() {
    let tmp = TempDirGuard::new("y_storage_clean_locked");
    let cache_dir = tmp.path().join("AppData").join("Local").join("CrashDumps");
    fs::create_dir_all(&cache_dir).unwrap();

    let unlocked = cache_dir.join("old.dmp");
    let locked = cache_dir.join("in_use.dmp");
    fs::write(&unlocked, vec![1u8; 400]).unwrap();
    fs::write(&locked, vec![2u8; 900]).unwrap();

    // Hold exclusive share_mode(0) handle on `locked` so Windows DeleteFileW fails with sharing violation.
    let lock_handle = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(0)
        .open(&locked)
        .unwrap();

    let res = clean_classified_location_with_catalog(
        &CleanTarget {
            path: cache_dir.to_string_lossy().to_string(),
            class: CacheZoneClass::Green,
            reason: "CrashDumps".into(),
        },
        CacheZoneCatalog::embedded(),
        &[],
    );
    drop(lock_handle);

    assert_eq!(res.refused, None);
    assert_eq!(res.files_removed, 1);
    assert_eq!(res.bytes_removed, 400);
    assert_eq!(res.skipped_files, 1);
    assert_eq!(res.to_outcome(), CleanupOutcome::PartiallyCleaned);
    assert!(!unlocked.exists());
    assert!(locked.exists());
    assert_eq!(measure_directory_bytes(&cache_dir.to_string_lossy()), 900);
}

#[test]
fn running_owner_matcher_blocks_on_match_and_allows_non_match_and_empty_pool() {
    let discord = AttributedApp {
        id: "reg:discord".into(),
        display_name: "Discord".into(),
        publishers: vec!["Discord Inc.".into()],
        install_location: Some(r"C:\Users\Win\AppData\Local\Discord".into()),
        total_bytes: 1000,
        previous_bytes: None,
        growth: GrowthDelta::NoBaseline,
        per_drive_growth: BTreeMap::new(),
        no_touch: None,
        bases: vec![AttributionBasis::InstallLocation],
        items: vec![BreakdownItem {
            path: r"C:\Users\Win\AppData\Local\Discord".into(),
            bytes: 1000,
            zone: Some(ZoneKind::Body),
            qualifier: None,
            basis: Some(AttributionBasis::InstallLocation),
            basis_detail: None,
            no_touch: None,
            drive_letter: 'C',
            cache_class: None,
            cache_reason: None,
        }],
        carved_out_apps: vec![],
        dependencies: vec![],
        display_icon: Some(r"C:\Program Files\Common Files\Discord\DiscordHelper.exe,0".into()),
        icon_rgba: None,
        category: AppCategory::Communication,
        category_basis: String::new(),
    };
    let owner_set = owner_exe_set_for_app(&discord);

    // Exact exe match (case-insensitive) -> blocked
    let running_exact = vec![r"c:\program files\common files\discord\discordhelper.exe".to_string()];
    assert!(match_running_owner_exe(&running_exact, &owner_set).is_some());

    // Subpath inside install folder -> blocked
    let running_sub = vec![r"C:\Users\Win\AppData\Local\Discord\app-1.0.9270\Discord.exe".to_string()];
    assert!(match_running_owner_exe(&running_sub, &owner_set).is_some());

    // Sibling prefix (`DiscordExtra`) and unrelated process -> NOT blocked
    let running_other = vec![
        r"C:\Users\Win\AppData\Local\DiscordExtra\DiscordExtra.exe".to_string(),
        r"C:\Windows\System32\notepad.exe".to_string(),
    ];
    assert_eq!(match_running_owner_exe(&running_other, &owner_set), None);

    // System pool / unknown exe set -> NEVER blocked
    assert_eq!(
        match_running_owner_exe(&running_sub, &OwnerExeSet::default()),
        None
    );
}

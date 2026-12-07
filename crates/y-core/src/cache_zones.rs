use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::discovery::normalize_path_key;
use crate::model::{CacheZoneClass, GrowthDelta, ScanReport};

pub const EMBEDDED_CACHE_ZONES: &str = include_str!("../../../data/cache_zones.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CacheZoneEntry {
    pub pattern: String,
    pub class: CacheZoneClass,
    pub reason: String,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(skip)]
    segments: Vec<String>,
}

impl CacheZoneEntry {
    #[must_use]
    pub fn segments(&self) -> &[String] {
        &self.segments
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct CacheZoneCatalog {
    #[serde(default)]
    pub entries: Vec<CacheZoneEntry>,
}

/// Normalizes a filesystem path or suffix pattern into lowercase whole path segments.
/// Strips any leading `\\?\` / `\\.\` prefix and Windows drive designator (`C:`).
#[must_use]
pub fn normalize_path_segments(raw: &str) -> Vec<String> {
    let mut s = raw.trim();
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        s = rest;
    } else if let Some(rest) = s.strip_prefix(r"\\.\") {
        s = rest;
    }
    let mut segs: Vec<String> = s
        .split(['\\', '/'])
        .filter(|part| !part.is_empty())
        .map(|part| part.to_ascii_lowercase())
        .collect();
    if let Some(first) = segs.first() {
        let b = first.as_bytes();
        if b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
            segs.remove(0);
        }
    }
    segs
}

#[must_use]
fn matches_segments(path_segs: &[String], pat_segs: &[String]) -> bool {
    if pat_segs.is_empty() || path_segs.len() < pat_segs.len() {
        return false;
    }
    path_segs.windows(pat_segs.len()).any(|w| w == pat_segs)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheZoneMatch<'a> {
    pub class: CacheZoneClass,
    pub reason: &'a str,
    pub pattern: &'a str,
    pub matched_segment_count: usize,
}

impl CacheZoneCatalog {
    pub fn parse_and_validate(raw: &str) -> Result<Self, String> {
        let mut cat = toml::from_str::<Self>(raw)
            .map_err(|e| format!("invalid cache_zones TOML: {e}"))?;
        if cat.entries.is_empty() {
            return Err("cache_zones catalog defines no entries".into());
        }
        for (idx, entry) in cat.entries.iter_mut().enumerate() {
            let trimmed_pat = entry.pattern.trim();
            if trimmed_pat.is_empty() {
                return Err(format!("cache_zones entry[{idx}] has empty pattern"));
            }
            if trimmed_pat.contains(':') {
                return Err(format!(
                    "cache_zones entry[{idx}] pattern '{}' must be a drive-agnostic suffix (no ':')",
                    entry.pattern
                ));
            }
            if entry.reason.trim().is_empty() {
                return Err(format!(
                    "cache_zones entry[{idx}] pattern '{}' has empty reason",
                    entry.pattern
                ));
            }
            let segs = normalize_path_segments(trimmed_pat);
            if segs.is_empty() {
                return Err(format!(
                    "cache_zones entry[{idx}] pattern '{}' normalized to zero segments",
                    entry.pattern
                ));
            }
            entry.segments = segs;
        }
        Ok(cat)
    }

    #[must_use]
    pub fn embedded() -> &'static Self {
        static EMBEDDED: OnceLock<CacheZoneCatalog> = OnceLock::new();
        EMBEDDED.get_or_init(|| {
            Self::parse_and_validate(EMBEDDED_CACHE_ZONES)
                .expect("embedded data/cache_zones.toml must parse and validate")
        })
    }

    #[must_use]
    pub fn load_for_exe_dir(exe_dir: Option<&Path>) -> (Self, String) {
        if let Some(dir) = exe_dir {
            for cand in [
                dir.join("cache_zones.toml"),
                dir.join("data").join("cache_zones.toml"),
            ] {
                if cand.exists() {
                    match std::fs::read_to_string(&cand)
                        .map_err(|e| e.to_string())
                        .and_then(|raw| Self::parse_and_validate(&raw))
                    {
                        Ok(cat) => return (cat, cand.display().to_string()),
                        Err(err) => {
                            eprintln!(
                                "WARN [y-storage]: invalid cache_zones override '{}': {err}; using embedded.",
                                cand.display()
                            );
                        }
                    }
                }
            }
        }
        (Self::embedded().clone(), "embedded".to_string())
    }

    #[must_use]
    pub fn load_from_current_exe() -> (Self, String) {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        Self::load_for_exe_dir(exe_dir.as_deref())
    }

    /// Classifies a path against the catalog using whole-segment suffix/descendant matching.
    /// Longer (more segment-specific) patterns win; equal-specificity conflicts resolve to `None`
    /// and log a warning.
    #[must_use]
    pub fn classify_path(&self, path: &str) -> Option<(CacheZoneClass, &str)> {
        self.classify_path_detailed(path)
            .map(|m| (m.class, m.reason))
    }

    /// Detailed classification returning the winning `CacheZoneMatch` including the matched
    /// pattern and its segment count for guard enforcement.
    #[must_use]
    pub fn classify_path_detailed(&self, path: &str) -> Option<CacheZoneMatch<'_>> {
        let mut ignored = Vec::new();
        self.classify_path_internal(path, Some(&mut ignored), false)
    }

    /// Same as `classify_path`, but also records any equal-specificity conflict messages into `conflicts`.
    #[must_use]
    pub fn classify_path_with_conflicts(
        &self,
        path: &str,
        conflicts: &mut Vec<String>,
    ) -> Option<(CacheZoneClass, &str)> {
        self.classify_path_internal(path, Some(conflicts), true)
            .map(|m| (m.class, m.reason))
    }

    fn classify_path_internal(
        &self,
        path: &str,
        conflicts_out: Option<&mut Vec<String>>,
        record_conflicts: bool,
    ) -> Option<CacheZoneMatch<'_>> {
        let path_segs = normalize_path_segments(path);
        if path_segs.is_empty() {
            return None;
        }
        let matches: Vec<&CacheZoneEntry> = self
            .entries
            .iter()
            .filter(|e| matches_segments(&path_segs, &e.segments))
            .collect();
        if matches.is_empty() {
            return None;
        }
        let max_spec = matches.iter().map(|e| e.segments.len()).max()?;
        let top: Vec<&CacheZoneEntry> = matches
            .into_iter()
            .filter(|e| e.segments.len() == max_spec)
            .collect();
        if top.len() == 1 {
            return Some(CacheZoneMatch {
                class: top[0].class,
                reason: top[0].reason.as_str(),
                pattern: top[0].pattern.as_str(),
                matched_segment_count: max_spec,
            });
        }
        let pats: Vec<&str> = top.iter().map(|e| e.pattern.as_str()).collect();
        let msg = format!(
            "WARN [y-storage]: cache_zones equal-specificity conflict for '{path}' (specificity={max_spec}): patterns {pats:?}; leaving unclassified."
        );
        eprintln!("{msg}");
        if record_conflicts {
            if let Some(out) = conflicts_out {
                out.push(msg);
            }
        }
        None
    }
}

/// Attaches `cache_class` and `cache_reason` to every matching location in `report`
/// using the active `cache_zones.toml` catalog. Adds labels only — never alters bytes,
/// owners, or totals.
pub fn classify_report_cache_zones(report: &mut ScanReport) {
    let (catalog, source) = CacheZoneCatalog::load_from_current_exe();
    classify_report_cache_zones_with_catalog(report, &catalog, &source);
}

pub fn classify_report_cache_zones_with_catalog(
    report: &mut ScanReport,
    catalog: &CacheZoneCatalog,
    source: &str,
) {
    let classify_item = |path: &str| -> (Option<CacheZoneClass>, Option<String>) {
        match catalog.classify_path(path) {
            Some((cls, reason)) => (Some(cls), Some(reason.to_string())),
            None => (None, None),
        }
    };

    for app in &mut report.apps {
        for item in &mut app.items {
            let (cls, reason) = classify_item(&item.path);
            item.cache_class = cls;
            item.cache_reason = reason;
        }
    }
    for item in &mut report.shared_caches {
        let (cls, reason) = classify_item(&item.path);
        item.cache_class = cls;
        item.cache_reason = reason;
    }
    for item in &mut report.your_files {
        let (cls, reason) = classify_item(&item.path);
        item.cache_class = cls;
        item.cache_reason = reason;
    }
    for sys in &mut report.windows_system {
        for item in &mut sys.os_folders {
            let (cls, reason) = classify_item(&item.path);
            item.cache_class = cls;
            item.cache_reason = reason;
        }
        for item in &mut sys.root_files {
            let (cls, reason) = classify_item(&item.path);
            item.cache_class = cls;
            item.cache_reason = reason;
        }
    }
    for item in &mut report.unattributed {
        let (cls, reason) = classify_item(&item.path);
        item.cache_class = cls;
        item.cache_reason = reason;
    }
    report.cache_zones_source = source.to_string();
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanupRow {
    pub owner: String,
    pub app_id: Option<String>,
    pub path: String,
    pub bytes: u64,
    pub class: CacheZoneClass,
    pub reason: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CleanupSummary {
    pub green_rows: Vec<CleanupRow>,
    pub green_reclaimable_bytes: u64,
    pub yellow_rows: Vec<CleanupRow>,
    pub yellow_total_bytes: u64,
}

/// Aggregates every classified location across all report pools into separate GREEN
/// (reclaimable) and YELLOW (self-rebuilding, excluded from reclaimable) groups,
/// sorted by byte size descending inside each group.
#[must_use]
pub fn aggregate_cleanup(report: &ScanReport) -> CleanupSummary {
    let mut summary = CleanupSummary::default();

    let mut push_if_classified = |owner: &str,
                                  app_id: Option<&str>,
                                  path: &str,
                                  bytes: u64,
                                  class: Option<CacheZoneClass>,
                                  reason: Option<&str>| {
        let Some(cls) = class else {
            return;
        };
        let row = CleanupRow {
            owner: owner.to_string(),
            app_id: app_id.map(str::to_string),
            path: path.to_string(),
            bytes,
            class: cls,
            reason: reason.unwrap_or("").to_string(),
        };
        match cls {
            CacheZoneClass::Green => {
                summary.green_reclaimable_bytes =
                    summary.green_reclaimable_bytes.saturating_add(bytes);
                summary.green_rows.push(row);
            }
            CacheZoneClass::Yellow => {
                summary.yellow_total_bytes = summary.yellow_total_bytes.saturating_add(bytes);
                summary.yellow_rows.push(row);
            }
        }
    };

    for app in &report.apps {
        for item in &app.items {
            push_if_classified(
                &app.display_name,
                Some(&app.id),
                &item.path,
                item.bytes,
                item.cache_class,
                item.cache_reason.as_deref(),
            );
        }
    }
    for item in &report.shared_caches {
        push_if_classified(
            "Shared & system caches",
            None,
            &item.path,
            item.bytes,
            item.cache_class,
            item.cache_reason.as_deref(),
        );
    }
    for item in &report.your_files {
        push_if_classified(
            "Your files",
            None,
            &item.path,
            item.bytes,
            item.cache_class,
            item.cache_reason.as_deref(),
        );
    }
    for sys in &report.windows_system {
        for item in &sys.os_folders {
            push_if_classified(
                "Windows & system",
                None,
                &item.path,
                item.bytes,
                item.cache_class,
                item.cache_reason.as_deref(),
            );
        }
        for item in &sys.root_files {
            push_if_classified(
                "Windows & system",
                None,
                &item.path,
                item.bytes,
                item.cache_class,
                item.cache_reason.as_deref(),
            );
        }
    }
    for item in &report.unattributed {
        push_if_classified(
            "Unattributed",
            None,
            &item.path,
            item.bytes,
            item.cache_class,
            item.cache_reason.as_deref(),
        );
    }

    let sort_rows = |rows: &mut Vec<CleanupRow>| {
        rows.sort_by(|a, b| {
            b.bytes
                .cmp(&a.bytes)
                .then_with(|| a.path.to_ascii_lowercase().cmp(&b.path.to_ascii_lowercase()))
                .then_with(|| a.owner.to_ascii_lowercase().cmp(&b.owner.to_ascii_lowercase()))
        });
    };
    sort_rows(&mut summary.green_rows);
    sort_rows(&mut summary.yellow_rows);

    summary
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum CleanupOutcome {
    Cleaned,
    PartiallyCleaned,
    Refused { reason: String },
}

impl CleanupOutcome {
    #[must_use]
    pub const fn label(&self) -> &'static str {
        match self {
            Self::Cleaned => "Cleaned",
            Self::PartiallyCleaned => "Partially cleaned",
            Self::Refused { .. } => "Refused",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanupLogEntry {
    pub timestamp_unix: u64,
    pub timestamp_display: String,
    pub owner: String,
    pub path: String,
    pub class: CacheZoneClass,
    pub bytes_before: u64,
    pub bytes_freed: u64,
    pub skipped_files: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped_paths: Vec<String>,
    pub outcome: CleanupOutcome,
}

impl CleanupLogEntry {
    /// Number of skipped files not represented in `skipped_paths`
    /// (e.g. when skipped count exceeds the 20-sample cap, or for legacy log entries).
    #[must_use]
    pub fn unshown_skipped_count(&self) -> u64 {
        self.skipped_files
            .saturating_sub(self.skipped_paths.len() as u64)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanupLog {
    #[serde(default)]
    pub entries: Vec<CleanupLogEntry>,
}

impl CleanupLog {
    #[must_use]
    pub fn default_path() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("y-storage").join("cleanup_log.json")
    }

    #[must_use]
    pub fn load_or_default(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(raw) => serde_json::from_str::<Self>(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save_atomic(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let body = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, body).map_err(|e| e.to_string())?;
        if path.exists() {
            let _ = std::fs::remove_file(path);
        }
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())
    }

    pub fn append(&mut self, entry: CleanupLogEntry) {
        self.entries.push(entry);
    }
}

/// Merges a post-clean directory re-measurement into `report` in place, updating item size,
/// app/pool totals, per-drive figures, and Windows/system reconciliation without a full rescan.
/// Returns `true` if `path` matched at least one item in `report`.
pub fn apply_cleaned_location_measurement(
    report: &mut ScanReport,
    path: &str,
    new_bytes: u64,
    refreshed_drive_space: Option<(char, u64, u64, u64)>,
) -> bool {
    let target_key = normalize_path_key(path);
    if target_key.is_empty() {
        return false;
    }

    let mut matched = false;
    let mut delta_by_drive: std::collections::BTreeMap<char, i128> =
        std::collections::BTreeMap::new();

    for app in &mut report.apps {
        let mut app_changed = false;
        let old_by_drive: std::collections::BTreeMap<char, u64> = {
            let mut m = std::collections::BTreeMap::new();
            for it in &app.items {
                *m.entry(it.drive_letter.to_ascii_uppercase()).or_default() += it.bytes;
            }
            m
        };
        for item in &mut app.items {
            if normalize_path_key(&item.path) == target_key {
                let old_b = item.bytes;
                if old_b != new_bytes {
                    let dl = item.drive_letter.to_ascii_uppercase();
                    *delta_by_drive.entry(dl).or_default() += new_bytes as i128 - old_b as i128;
                    item.bytes = new_bytes;
                }
                app_changed = true;
                matched = true;
            }
        }
        if app_changed {
            app.total_bytes = app.items.iter().map(|it| it.bytes).sum();
            if let Some(prev) = app.previous_bytes {
                app.growth = GrowthDelta::Changed(app.total_bytes as i64 - prev as i64);
            }
            for (&dl, &old_drv_b) in &old_by_drive {
                let new_drv_b = app.bytes_on_drive(dl);
                if new_drv_b != old_drv_b {
                    if let Some(GrowthDelta::Changed(delta)) = app.per_drive_growth.get_mut(&dl) {
                        *delta += new_drv_b as i64 - old_drv_b as i64;
                    }
                }
            }
        }
    }

    let update_items =
        |items: &mut Vec<crate::model::BreakdownItem>,
         delta_by_drive: &mut std::collections::BTreeMap<char, i128>,
         matched: &mut bool| {
            for item in items.iter_mut() {
                if normalize_path_key(&item.path) == target_key {
                    let old_b = item.bytes;
                    if old_b != new_bytes {
                        let dl = item.drive_letter.to_ascii_uppercase();
                        *delta_by_drive.entry(dl).or_default() +=
                            new_bytes as i128 - old_b as i128;
                        item.bytes = new_bytes;
                    }
                    *matched = true;
                }
            }
        };

    update_items(&mut report.shared_caches, &mut delta_by_drive, &mut matched);
    report.shared_caches_total_bytes = report.shared_caches.iter().map(|i| i.bytes).sum();

    update_items(&mut report.your_files, &mut delta_by_drive, &mut matched);
    report.your_files_total_bytes = report.your_files.iter().map(|i| i.bytes).sum();

    for sys in &mut report.windows_system {
        update_items(&mut sys.os_folders, &mut delta_by_drive, &mut matched);
        update_items(&mut sys.root_files, &mut delta_by_drive, &mut matched);
    }

    for item in &mut report.unattributed {
        if normalize_path_key(&item.path) == target_key {
            let old_b = item.bytes;
            if old_b != new_bytes {
                let dl = item.drive_letter.to_ascii_uppercase();
                *delta_by_drive.entry(dl).or_default() += new_bytes as i128 - old_b as i128;
                item.bytes = new_bytes;
            }
            matched = true;
        }
    }
    report.unattributed_total_bytes = report.unattributed.iter().map(|i| i.bytes).sum();

    if !matched {
        return false;
    }

    // Recompute drive usage and Windows & system reconciliation on affected drives.
    if let Some((r_dl, total_b, free_b, used_b)) = refreshed_drive_space {
        let r_dl = r_dl.to_ascii_uppercase();
        if let Some(drv) = report
            .drives
            .iter_mut()
            .find(|d| d.letter.to_ascii_uppercase() == r_dl)
        {
            drv.total_bytes = total_b;
            drv.free_bytes = free_b;
            drv.used_bytes = used_b;
        }
        if let Some(sys) = report
            .windows_system
            .iter_mut()
            .find(|s| s.drive_letter.to_ascii_uppercase() == r_dl)
        {
            sys.drive_total_bytes = total_b;
            sys.drive_free_bytes = free_b;
            sys.drive_used_bytes = used_b;
        }
    } else {
        for (&dl, &delta) in &delta_by_drive {
            if delta == 0 {
                continue;
            }
            let apply_delta = |used: &mut u64, free: &mut u64, total: u64| {
                let next_used = (*used as i128 + delta).clamp(0, total as i128) as u64;
                *used = next_used;
                *free = total.saturating_sub(next_used);
            };
            if let Some(drv) = report
                .drives
                .iter_mut()
                .find(|d| d.letter.to_ascii_uppercase() == dl)
            {
                apply_delta(&mut drv.used_bytes, &mut drv.free_bytes, drv.total_bytes);
            }
            if let Some(sys) = report
                .windows_system
                .iter_mut()
                .find(|s| s.drive_letter.to_ascii_uppercase() == dl)
            {
                apply_delta(
                    &mut sys.drive_used_bytes,
                    &mut sys.drive_free_bytes,
                    sys.drive_total_bytes,
                );
            }
        }
    }

    let mut sys_total_all = 0u64;
    let apps_by_drive = |dl: char| -> u64 {
        report
            .apps
            .iter()
            .flat_map(|a| a.items.iter())
            .filter(|i| i.drive_letter.to_ascii_uppercase() == dl)
            .map(|i| i.bytes)
            .sum()
    };
    let caches_by_drive = |dl: char| -> u64 {
        report
            .shared_caches
            .iter()
            .filter(|i| i.drive_letter.to_ascii_uppercase() == dl)
            .map(|i| i.bytes)
            .sum()
    };
    let your_by_drive = |dl: char| -> u64 {
        report
            .your_files
            .iter()
            .filter(|i| i.drive_letter.to_ascii_uppercase() == dl)
            .map(|i| i.bytes)
            .sum()
    };
    let unattrib_by_drive = |dl: char| -> u64 {
        report
            .unattributed
            .iter()
            .filter(|i| i.drive_letter.to_ascii_uppercase() == dl)
            .map(|i| i.bytes)
            .sum()
    };

    for sys in &mut report.windows_system {
        let dl = sys.drive_letter.to_ascii_uppercase();
        let full_walk = report
            .drives
            .iter()
            .find(|d| d.letter.to_ascii_uppercase() == dl)
            .is_none_or(|d| d.full_walk_enabled);
        let root_sum: u64 = sys.root_files.iter().map(|i| i.bytes).sum();
        let os_sum: u64 = sys.os_folders.iter().map(|i| i.bytes).sum();
        let scanned_non_sys = apps_by_drive(dl)
            .saturating_add(caches_by_drive(dl))
            .saturating_add(your_by_drive(dl))
            .saturating_add(unattrib_by_drive(dl));
        sys.scanned_non_system_bytes = scanned_non_sys;
        let walked_sum = scanned_non_sys
            .saturating_add(root_sum)
            .saturating_add(os_sum);
        if full_walk {
            if walked_sum <= sys.drive_used_bytes {
                sys.remainder_bytes = sys.drive_used_bytes - walked_sum;
                sys.hardlink_overlap_bytes = 0;
            } else {
                sys.remainder_bytes = 0;
                sys.hardlink_overlap_bytes = walked_sum - sys.drive_used_bytes;
            }
        } else {
            sys.remainder_bytes = 0;
            sys.hardlink_overlap_bytes = 0;
        }
        sys.total_bytes = root_sum
            .saturating_add(os_sum)
            .saturating_add(sys.remainder_bytes);
        sys_total_all = sys_total_all.saturating_add(sys.total_bytes);
    }
    report.windows_system_total_bytes = sys_total_all;

    true
}

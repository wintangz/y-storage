use std::path::Path;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::model::{CacheZoneClass, ScanReport};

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
    }

    fn classify_path_internal(
        &self,
        path: &str,
        conflicts_out: Option<&mut Vec<String>>,
        record_conflicts: bool,
    ) -> Option<(CacheZoneClass, &str)> {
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
            return Some((top[0].class, top[0].reason.as_str()));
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

    let mut push_if_classified =
        |owner: &str, path: &str, bytes: u64, class: Option<CacheZoneClass>, reason: Option<&str>| {
            let Some(cls) = class else {
                return;
            };
            let row = CleanupRow {
                owner: owner.to_string(),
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
            &item.path,
            item.bytes,
            item.cache_class,
            item.cache_reason.as_deref(),
        );
    }
    for item in &report.your_files {
        push_if_classified(
            "Your files",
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
                &item.path,
                item.bytes,
                item.cache_class,
                item.cache_reason.as_deref(),
            );
        }
        for item in &sys.root_files {
            push_if_classified(
                "Windows & system",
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

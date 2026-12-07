use std::collections::{HashMap, HashSet};

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_DIR_NOT_EMPTY, ERROR_NO_MORE_ITEMS, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    DeleteFileW, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_REPARSE_POINT,
    FIND_FIRST_EX_LARGE_FETCH, FindClose, FindExInfoBasic, FindExSearchNameMatch, FindFirstFileExW,
    FindNextFileW, GetFileAttributesW, INVALID_FILE_ATTRIBUTES, RemoveDirectoryW,
    SetFileAttributesW, WIN32_FIND_DATAW,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use y_core::cache_zones::{
    CacheZoneCatalog, CleanupOutcome, aggregate_cleanup, normalize_path_segments,
};
use y_core::discovery::{is_subpath_of, normalize_path_key};
use y_core::model::{AttributedApp, CacheZoneClass, ScanReport, ZoneKind};

use crate::paths::{collect_profile_roots, to_wide_null};
use crate::scanner::{
    file_size_from_find_data, join_child_path, prepare_file_path_wide, prepare_search_pattern,
};

const MAX_SKIPPED_SAMPLES: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanTarget {
    pub path: String,
    pub class: CacheZoneClass,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CleanRefusalReason {
    UnclassifiedPath,
    ClassMismatch {
        requested: CacheZoneClass,
        actual: CacheZoneClass,
    },
    DriveRoot,
    ProfileRoot,
    TooFewSegments {
        path_segments: usize,
        pattern_segments: usize,
    },
    TargetMissingOrNotDirectory,
    TargetIsReparsePoint,
    OwnerRunning {
        owner: String,
        matched_exe: String,
    },
}

impl CleanRefusalReason {
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::UnclassifiedPath => {
                "Refused: path is not classified by data/cache_zones.toml".to_string()
            }
            Self::ClassMismatch { requested, actual } => format!(
                "Refused: path class changed from {} to {}",
                requested.label(),
                actual.label()
            ),
            Self::DriveRoot => "Refused: cannot clean a drive root".to_string(),
            Self::ProfileRoot => "Refused: cannot clean a user profile root".to_string(),
            Self::TooFewSegments {
                path_segments,
                pattern_segments,
            } => format!(
                "Refused: path has {path_segments} segments, fewer than matched pattern ({pattern_segments})"
            ),
            Self::TargetMissingOrNotDirectory => {
                "Refused: target folder does not exist or is not a directory".to_string()
            }
            Self::TargetIsReparsePoint => {
                "Refused: target folder itself is a junction or symlink".to_string()
            }
            Self::OwnerRunning { owner, .. } => {
                format!("{owner} is running — close it to clean")
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanExecutionResult {
    pub path: String,
    pub class: CacheZoneClass,
    pub bytes_removed: u64,
    pub files_removed: u64,
    pub dirs_removed: u64,
    pub links_removed: u64,
    pub skipped_files: u64,
    pub skipped_samples: Vec<String>,
    pub refused: Option<CleanRefusalReason>,
}

impl CleanExecutionResult {
    #[must_use]
    pub fn to_outcome(&self) -> CleanupOutcome {
        if let Some(ref reason) = self.refused {
            CleanupOutcome::Refused {
                reason: reason.message(),
            }
        } else if self.skipped_files > 0 {
            CleanupOutcome::PartiallyCleaned
        } else {
            CleanupOutcome::Cleaned
        }
    }
}

struct HandleGuard(HANDLE);

impl Drop for HandleGuard {
    fn drop(&mut self) {
        if self.0 != INVALID_HANDLE_VALUE && !self.0.is_null() {
            unsafe { CloseHandle(self.0) };
        }
    }
}

struct FindGuard(HANDLE);

impl Drop for FindGuard {
    fn drop(&mut self) {
        if self.0 != INVALID_HANDLE_VALUE && !self.0.is_null() {
            unsafe { FindClose(self.0) };
        }
    }
}

fn is_drive_root_path(raw: &str) -> bool {
    let mut s = raw.trim();
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        s = rest;
    } else if let Some(rest) = s.strip_prefix(r"\\.\") {
        s = rest;
    }
    let trimmed = s.trim_end_matches(['\\', '/']);
    let b = trimmed.as_bytes();
    trimmed.is_empty() || (b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':')
}

/// Permanently deletes the CONTENTS of a classified cache-zone directory (never the folder itself)
/// using the active `data/cache_zones.toml` catalog and system profile roots.
#[must_use]
pub fn clean_classified_location(target: &CleanTarget) -> CleanExecutionResult {
    let (catalog, _) = CacheZoneCatalog::load_from_current_exe();
    let profile_roots = collect_profile_roots();
    clean_classified_location_with_catalog(target, &catalog, &profile_roots)
}

/// Core pure-path guarded deleter: validates classifier match, root/profile/segment safety,
/// and reparse-point safety before permanently removing directory contents.
#[must_use]
pub fn clean_classified_location_with_catalog(
    target: &CleanTarget,
    catalog: &CacheZoneCatalog,
    profile_roots: &[String],
) -> CleanExecutionResult {
    let mut result = CleanExecutionResult {
        path: target.path.clone(),
        class: target.class,
        bytes_removed: 0,
        files_removed: 0,
        dirs_removed: 0,
        links_removed: 0,
        skipped_files: 0,
        skipped_samples: Vec::new(),
        refused: None,
    };

    // Guard (a): Re-run the cache-zone classifier on the exact path at call time.
    let Some(matched) = catalog.classify_path_detailed(&target.path) else {
        result.refused = Some(CleanRefusalReason::UnclassifiedPath);
        return result;
    };
    if matched.class != target.class {
        result.refused = Some(CleanRefusalReason::ClassMismatch {
            requested: target.class,
            actual: matched.class,
        });
        return result;
    }

    // Guard (b): Refuse drive roots, profile roots, and paths shorter than the matched pattern.
    let path_segs = normalize_path_segments(&target.path);
    if path_segs.is_empty() || is_drive_root_path(&target.path) {
        result.refused = Some(CleanRefusalReason::DriveRoot);
        return result;
    }
    let norm_key = normalize_path_key(&target.path);
    let matches_profile = profile_roots
        .iter()
        .any(|r| normalize_path_key(r) == norm_key);
    let looks_like_profile_root =
        path_segs.len() <= 2 && path_segs.first().is_some_and(|s| s == "users");
    if matches_profile || looks_like_profile_root {
        result.refused = Some(CleanRefusalReason::ProfileRoot);
        return result;
    }
    if path_segs.len() < matched.matched_segment_count {
        result.refused = Some(CleanRefusalReason::TooFewSegments {
            path_segments: path_segs.len(),
            pattern_segments: matched.matched_segment_count,
        });
        return result;
    }

    // Verify target exists as a real non-reparse directory.
    let target_w = prepare_file_path_wide(&target.path);
    let attrs = unsafe { GetFileAttributesW(target_w.as_ptr()) };
    if attrs == INVALID_FILE_ATTRIBUTES || (attrs & FILE_ATTRIBUTE_DIRECTORY) == 0 {
        result.refused = Some(CleanRefusalReason::TargetMissingOrNotDirectory);
        return result;
    }
    if (attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
        result.refused = Some(CleanRefusalReason::TargetIsReparsePoint);
        return result;
    }

    // Guard (c): Delete contents recursively (never traverse junctions/symlinks; keep target folder itself).
    delete_dir_contents(&target.path, &mut result);
    result
}

fn push_skipped(result: &mut CleanExecutionResult, path: String) {
    result.skipped_files = result.skipped_files.saturating_add(1);
    if result.skipped_samples.len() < MAX_SKIPPED_SAMPLES {
        result.skipped_samples.push(path);
    }
}

fn delete_dir_contents(dir: &str, result: &mut CleanExecutionResult) {
    let pattern = prepare_search_pattern(dir);
    let mut fd: WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
    let h = unsafe {
        FindFirstFileExW(
            pattern.as_ptr(),
            FindExInfoBasic,
            (&mut fd as *mut WIN32_FIND_DATAW).cast(),
            FindExSearchNameMatch,
            std::ptr::null(),
            FIND_FIRST_EX_LARGE_FETCH,
        )
    };
    if h == INVALID_HANDLE_VALUE {
        return;
    }
    let _guard = FindGuard(h);

    loop {
        let name_len = fd
            .cFileName
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(fd.cFileName.len());
        let name = String::from_utf16_lossy(&fd.cFileName[..name_len]);
        if name != "." && name != ".." {
            let full = join_child_path(dir, &name);
            let attrs = fd.dwFileAttributes;
            let full_w = prepare_file_path_wide(&full);

            if (attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
                // Never traverse reparse points/junctions/symlinks — delete the link itself only.
                let ok = if (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0 {
                    unsafe { RemoveDirectoryW(full_w.as_ptr()) }
                } else {
                    unsafe { DeleteFileW(full_w.as_ptr()) }
                };
                if ok != 0 {
                    result.links_removed = result.links_removed.saturating_add(1);
                } else {
                    push_skipped(result, full);
                }
            } else if (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0 {
                delete_dir_contents(&full, result);
                if (attrs & FILE_ATTRIBUTE_READONLY) != 0 {
                    unsafe { SetFileAttributesW(full_w.as_ptr(), attrs & !FILE_ATTRIBUTE_READONLY) };
                }
                if unsafe { RemoveDirectoryW(full_w.as_ptr()) } != 0 {
                    result.dirs_removed = result.dirs_removed.saturating_add(1);
                } else {
                    let err = unsafe { windows_sys::Win32::Foundation::GetLastError() };
                    if err != ERROR_DIR_NOT_EMPTY {
                        push_skipped(result, full);
                    }
                }
            } else {
                let sz = file_size_from_find_data(&full, &fd);
                if (attrs & FILE_ATTRIBUTE_READONLY) != 0 {
                    unsafe { SetFileAttributesW(full_w.as_ptr(), attrs & !FILE_ATTRIBUTE_READONLY) };
                }
                if unsafe { DeleteFileW(full_w.as_ptr()) } != 0 {
                    result.files_removed = result.files_removed.saturating_add(1);
                    result.bytes_removed = result.bytes_removed.saturating_add(sz);
                } else {
                    push_skipped(result, full);
                }
            }
        }

        if unsafe { FindNextFileW(h, &mut fd) } == 0 {
            let err = unsafe { windows_sys::Win32::Foundation::GetLastError() };
            if err == ERROR_NO_MORE_ITEMS {
                break;
            }
            break;
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OwnerExeSet {
    pub exe_paths: Vec<String>,
    pub install_folders: Vec<String>,
}

impl OwnerExeSet {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.exe_paths.is_empty() && self.install_folders.is_empty()
    }
}

fn is_generic_owner_folder(norm_key: &str) -> bool {
    let segs = normalize_path_segments(norm_key);
    if segs.is_empty() {
        return true;
    }
    if segs.len() == 1
        && matches!(
            segs[0].as_str(),
            "program files" | "program files (x86)" | "programdata" | "windows" | "users"
        )
    {
        return true;
    }
    if segs.len() == 2 && segs[0] == "users" {
        return true;
    }
    if segs.len() == 3 && segs[0] == "users" && segs[2] == "appdata" {
        return true;
    }
    if segs.len() == 4
        && segs[0] == "users"
        && segs[2] == "appdata"
        && matches!(segs[3].as_str(), "local" | "roaming" | "locallow" | "packages")
    {
        return true;
    }
    false
}

fn clean_display_icon_exe(raw: &str) -> Option<String> {
    let mut s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(stripped) = s.strip_prefix('"') {
        s = stripped.split('"').next().unwrap_or("");
    } else if let Some((head, tail)) = s.rsplit_once(',') {
        if tail.trim().chars().all(|c| c.is_ascii_digit() || c == '-') {
            s = head.trim();
        }
    }
    let key = normalize_path_key(s);
    if key.ends_with(".exe") {
        Some(key)
    } else {
        None
    }
}

/// Derives the known executable paths and specific install folders for an attributed app
/// from evidence already collected by `y-storage`.
#[must_use]
pub fn owner_exe_set_for_app(app: &AttributedApp) -> OwnerExeSet {
    let mut set = OwnerExeSet::default();
    let mut push_exe = |p: String| {
        if !p.is_empty() && !set.exe_paths.contains(&p) {
            set.exe_paths.push(p);
        }
    };
    let mut push_folder = |raw: &str| {
        let k = normalize_path_key(raw);
        if !k.is_empty() && !is_generic_owner_folder(&k) && !set.install_folders.contains(&k) {
            set.install_folders.push(k);
        }
    };

    if let Some(ref icon) = app.display_icon {
        if let Some(exe) = clean_display_icon_exe(icon) {
            push_exe(exe);
        }
    }
    if let Some(ref loc) = app.install_location {
        push_folder(loc);
    }
    for item in &app.items {
        if item.zone == Some(ZoneKind::Body) {
            push_folder(&item.path);
        }
    }
    set
}

/// Pure matcher: returns the first running executable path matching `owner`'s known exe paths
/// or specific install folders (whole-segment subpath boundary).
#[must_use]
pub fn match_running_owner_exe<'a>(
    running_process_exes: &'a [String],
    owner: &OwnerExeSet,
) -> Option<&'a str> {
    if owner.is_empty() {
        return None;
    }
    for proc_exe in running_process_exes {
        let exe_key = normalize_path_key(proc_exe);
        if exe_key.is_empty() {
            continue;
        }
        if owner.exe_paths.iter().any(|p| p == &exe_key) {
            return Some(proc_exe.as_str());
        }
        if owner
            .install_folders
            .iter()
            .any(|folder| is_subpath_of(&exe_key, folder))
        {
            return Some(proc_exe.as_str());
        }
    }
    None
}

/// Enumerates full executable image paths for all accessible running processes via Toolhelp32.
#[must_use]
pub fn enumerate_running_process_exes() -> Vec<String> {
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap == INVALID_HANDLE_VALUE || snap.is_null() {
        return Vec::new();
    }
    let _snap_guard = HandleGuard(snap);

    let mut pe: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    if unsafe { Process32FirstW(snap, &mut pe) } == 0 {
        return Vec::new();
    }

    let mut out = Vec::new();
    let mut seen = HashSet::new();
    loop {
        if pe.th32ProcessID != 0 {
            let hproc =
                unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pe.th32ProcessID) };
            if !hproc.is_null() {
                let _proc_guard = HandleGuard(hproc);
                let mut buf = vec![0u16; 1024];
                let mut len = buf.len() as u32;
                if unsafe { QueryFullProcessImageNameW(hproc, 0, buf.as_mut_ptr(), &mut len) } != 0
                    && len > 0
                {
                    let exe = String::from_utf16_lossy(&buf[..len as usize]);
                    let key = normalize_path_key(&exe);
                    if !key.is_empty() && seen.insert(key) {
                        out.push(exe);
                    }
                }
            }
        }
        if unsafe { Process32NextW(snap, &mut pe) } == 0 {
            break;
        }
    }
    let _ = to_wide_null; // keep paths helper module symmetry
    out
}

/// Computes normalized-path -> block-reason map for all classified Cleanup locations whose owning
/// app has a currently running executable. System pools (`app_id: None`) are never blocked.
#[must_use]
pub fn compute_blocked_cleanup_paths(
    report: &ScanReport,
    running_process_exes: &[String],
) -> HashMap<String, String> {
    let mut apps_by_id: HashMap<&str, &AttributedApp> = HashMap::with_capacity(report.apps.len());
    for app in &report.apps {
        apps_by_id.insert(app.id.as_str(), app);
    }

    let summary = aggregate_cleanup(report);
    let mut blocked = HashMap::new();
    for row in summary.green_rows.iter().chain(summary.yellow_rows.iter()) {
        let Some(ref app_id) = row.app_id else {
            continue;
        };
        let Some(&app) = apps_by_id.get(app_id.as_str()) else {
            continue;
        };
        let exe_set = owner_exe_set_for_app(app);
        if match_running_owner_exe(running_process_exes, &exe_set).is_some() {
            blocked.insert(
                normalize_path_key(&row.path),
                format!("{} is running — close it to clean", row.owner),
            );
        }
    }
    blocked
}

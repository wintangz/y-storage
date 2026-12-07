# Verification 037 — `cleanup-delete`

**Scope:** Guarded contents-only deletion for `GREEN`/`YELLOW`-classified locations (`crates/y-platform-windows/src/{cleaner.rs,paths.rs,scanner.rs,lib.rs}`), detailed classification match + persistent cleanup log + in-place report merge (`crates/y-core/src/cache_zones.rs`), Cleanup page action controls, running-owner block, itemised confirmation modal, background clean worker, CLI proof path, and Cleanup history (`apps/y-storage/src/{ui.rs,win32_host.rs,main.rs}`). Zero screenshots captured per round instructions.

---

## 1. Component Scope Table (`wt-ui-library` §0 / §4B / §6)

| # | Screen / Place | Component Instance | Variant & Form | Palette Tokens | Notes |
|---|---|---|---|---|---|
| 1 | Cleanup header | `Clean selected (K)` button | Semantic §4B `DangerOutline` | Rest `panel`/`status_red`/`status_red`; Hover `pill_red_fill`; Disabled `panel`/`border`/`muted` | Opens itemised `PendingConfirmation::CleanLocations` modal; never deletes directly |
| 2 | Cleanup header | `Refresh` button | Neutral `SecondaryOutline` | Rest `panel`/`border`/`text`; Hover `widget_hover`/`accent_line` | Re-runs Toolhelp32 process enumeration (`UiAction::RefreshRunningProcesses`) |
| 3 | Cleanup row | Selection checkbox | Active theme monochrome `16x16` crisp checkbox | Checked `accent_fill`/`on_accent`; Disabled `panel`/`border`/`muted` | Disabled when owner is running, busy, or `bytes == 0` |
| 4 | Cleanup row | Per-row `Clean` button | Semantic §4B `DangerOutline` | Rest `panel`/`status_red`/`status_red`; Hover `pill_red_fill`; Disabled `panel`/`border`/`muted` | Disabled with `"<owner> is running — close it to clean"` tooltip + inline amber notice when blocked |
| 5 | Cleanup row (YELLOW) & modal | Regrow warning line | Semantic §4B warning text | `pal.status_amber` (`! Self-rebuilding ...`) | Shown on every YELLOW row and every YELLOW entry inside the confirmation modal |
| 6 | Confirmation modal | Itemised `PendingConfirmation::CleanLocations` | Neutral `draw_crisp_frame` + `DangerOutline` confirm (`"Delete contents"`) + `SecondaryOutline` `"Cancel"` | Reclaimable line `pal.status_green` (GREEN only); YELLOW line `pal.status_amber` (excluded) | Scrolled list showing class chip, owner, size, full path, and YELLOW regrow warning |
| 7 | Cleanup history | `Cleanup history` card & outcome chips | Neutral `pal.panel` / `pal.panel_alt` + §4B `paint_status_chip` | `✓ Cleaned` (`status_green`), `! Partially cleaned` (`status_amber`), `✕ Refused` (`status_red`) | Persisted atomically to `%LOCALAPPDATA%\y-storage\cleanup_log.json`, newest-first |

---

## 2. Safety Guards & Running-Owner Architecture

- **Guarded Deleter (`crates/y-platform-windows/src/cleaner.rs`)**:
  1. **Guard (a) — Call-time reclassification**: Re-runs `CacheZoneCatalog::classify_path_detailed(&target.path)` at call time; refuses `UnclassifiedPath` if unclassified or `ClassMismatch` if class drifted.
  2. **Guard (b) — Root/profile/segment safety**: Refuses drive roots (`DriveRoot`), profile roots / `Users` roots (`ProfileRoot`), and any path with fewer segments than `matched.matched_segment_count` (`TooFewSegments`).
  3. **Target root check**: Verifies target exists as a real non-reparse directory (`TargetMissingOrNotDirectory` / `TargetIsReparsePoint`).
  4. **Guard (c) — Contents-only + reparse-point safety**: Recursively deletes contents while keeping the target directory itself alive. Reparse points/junctions/symlinks are **never** traversed — `RemoveDirectoryW`/`DeleteFileW` acts solely on the link itself. Locked or access-denied files are skipped once and counted (`skipped_files`, `PartiallyCleaned`), never retried in a loop or force-killed.
- **Running-Owner Block**:
  - `enumerate_running_process_exes()` uses `CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)` + `QueryFullProcessImageNameW`.
  - Pure `match_running_owner_exe(running_process_exes, &owner_exe_set)` matches against `display_icon` `.exe` paths and non-generic `install_location` / `Body` paths on whole-segment boundaries.
  - System pools (`Shared & system caches`, `Unattributed`, `Your files`, `Windows & system`) have `app_id = None` and are never blocked (they use the skip-locked-and-report path).

---

## 3. Workspace Test Suite (`cargo test --workspace`, 0 warnings)

- **`y-core`**: **82 / 82 passed**, **0 failed** (`80` prior + `2` new in `crates/y-core/tests/cache_zones_tests.rs`):
  - `detailed_classifier_reports_exact_segment_count_and_log_roundtrips_atomically`: verifies `classify_path_detailed` segment counts and atomic save/load round-trip of `CleanupLog` (`Cleaned` and `Refused`).
  - `in_place_clean_merge_updates_app_pool_and_reconciliation_to_zero_diff`: verifies `apply_cleaned_location_measurement` updates item size, app `total_bytes` + `growth` / `per_drive_growth`, `shared_caches_total_bytes`, drive used/free, and `windows_system` remainder with `0 B` reconciliation diff.
- **`y-platform-windows`**: **16 / 16 passed**, **0 failed** (`11` prior + `5` new in `crates/y-platform-windows/tests/cleaner_tests.rs`):
  - `guard_refuses_unclassified_drive_root_profile_root_and_short_paths`: verifies `UnclassifiedPath`, `ClassMismatch`, `DriveRoot`, and `ProfileRoot` refusals with files untouched.
  - `clean_deletes_contents_while_target_folder_survives`: verifies recursive contents deletion (including read-only files), exact `bytes_removed`, and surviving empty directory (`0 B`).
  - `clean_removes_junction_as_link_without_touching_target_contents`: creates real NTFS junctions (`mklink /J`) inside target and as target root; confirms inner junction link is removed (`links_removed == 1`) with precious external target intact, and root junction is refused (`TargetIsReparsePoint`).
  - `clean_skips_and_counts_locked_file_without_blocking`: holds exclusive `share_mode(0)` handle on one file while deleting unlocked sibling; confirms `files_removed == 1`, `skipped_files == 1`, `PartiallyCleaned`, and locked file intact.
  - `running_owner_matcher_blocks_on_match_and_allows_non_match_and_empty_pool`: pure fixture tests for exact exe, install-folder subpath, case-insensitivity, sibling-prefix non-match, unrelated process, and empty system-pool `OwnerExeSet`.
- **`y-storage`**: **63 / 63 passed**, **0 failed**:
  - `ui::tests::cleanup_view_renders_green_reclaimable_and_yellow_groups_without_action_controls` (Dark & Light): verifies `Clean` (`DangerOutline`) / disabled blocked `Clean` + `"Discord is running — close it to clean"`, `Clean selected`, `Refresh`, YELLOW regrow warning, Cleanup history (`Cleaned`, `Refused`), and itemised `PendingConfirmation::CleanLocations` modal (`Estimated reclaimable (GREEN only): 1.00 GB`, `Self-rebuilding (YELLOW, excluded from reclaimable): 8.00 GB`, `9.00 GB` absent, `Delete contents` in `status_red`).

---

## 4. Live Proof — `C:\Users\Win\AppData\Local\SquirrelTemp`

Executed through the production code path (`Y:\Apps\y-storage\y-storage.exe --clean-classified-location "C:\Users\Win\AppData\Local\SquirrelTemp"`):
- **Before**: directory existed, `2` files (`Squirrel-Install.log`, `SquirrelSetup.log`), **`32,064 B`**
- **After**: directory `C:\Users\Win\AppData\Local\SquirrelTemp` survived intact, `0` items, **`0 B`** (`bytes_freed = 32,064 B`, `skipped_files = 0`)
- **In-place cached report merge**: `%LOCALAPPDATA%\y-storage\last_scan.json` updated `SquirrelTemp` to `0 B` in place.
- **Persisted Cleanup Log** (`C:\Users\Win\AppData\Local\y-storage\cleanup_log.json`):
```json
{
  "entries": [
    {
      "timestamp_unix": 1796635850,
      "timestamp_display": "2026-12-07 18:30:50",
      "owner": "Shared & system caches",
      "path": "C:\\Users\\Win\\AppData\\Local\\SquirrelTemp",
      "class": "green",
      "bytes_before": 32064,
      "bytes_freed": 32064,
      "skipped_files": 0,
      "outcome": {
        "status": "cleaned"
      }
    }
  ]
}
```

---

## 5. Post-Clean Live-Scan Battery (`--ephemeral --all-drives`)

- **Scan**: `302` apps, `57,060 ms`
- **Standing Invariants**:
  - `EA SPORTS™ FIFA 23`: **`107,199,710,486 B`** (exact)
  - `Store: MSTeams`: **`279,428,566 B`** (exact)
- **Per-Drive Reconciliation (after live clean)**:
  - `C:`: `84,782,577,523 + 14,848,199,114 + 3,220,107,106 + 1,564,536,195 + 49,720,189,406 - 0 + 94,097,141,760 = 248,232,751,104` (**diff `0 B`**)
  - `D:`: `436,213,401,007 + 355,170 + 153,012,936,304 + 2,444,740,702 + 93,270,633 - 54,255,516,232 + 462,659,297,280 = 1,000,168,484,864` (**diff `0 B`**)
  - `Y:`: `22,713,413,467 + 0 + 0 + 40,423,394,932 + 6,329,526 - 2,289,975,941 + 195,205,947,392 = 256,059,109,376` (**diff `0 B`**)
  - `Z:`: `219,036,430,998 + 0 + 0 + 12,089,493 + 1,458,652,373 - 0 + 41,635,774,464 = 262,142,947,328` (**diff `0 B`**)

---

## 6. Release Build & Deployment

- **`cargo build --release --bin y-storage`**: **0 warnings** (`1m 06s`).
- **Deployed Binary**: `Y:\Apps\y-storage\y-storage.exe`
  - **SHA-256**: `4D30382837FC65C4187B9C8FA6599581774281022E1F72D35BF4FA6AB051DA44`
- **GUI Smoke Test**: `Y:\Apps\y-storage\y-storage.exe --smoke-gui-ms 500` -> `ExitCode = 0` (`AMD Radeon(TM) Graphics (Dx12, IntegratedGpu)`).

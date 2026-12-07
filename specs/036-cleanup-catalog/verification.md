# Verification 036 — `cleanup-catalog`

**Scope:** Authored cache-zone catalog (`data/cache_zones.toml`), read-only whole-segment classification & aggregation in `crates/y-core` (`model.rs`, `cache_zones.rs`, `attribution.rs`), cached-report upgrade in `apps/y-storage/src/{main.rs,win32_host.rs}`, and read-only `ActiveView::Cleanup` page in `apps/y-storage/src/{main.rs,ui.rs}`. **Zero deletion anywhere** (no delete buttons, no row action controls, no filesystem writes/removals). No screenshots captured per round instructions.

---

## 1. Component Scope Table (`wt-ui-library` §0 / §4B / §6)

| # | Screen / Place | Component Instance | Variant & Form | Palette Tokens | Notes |
|---|---|---|---|---|---|
| 1 | Masthead toolbar | `Cleanup` / `Back to Apps` view-switch button | Neutral `SecondaryOutline` | Rest `panel`/`border`/`text`; Hover `widget_hover`/`accent_line`; Pressed `accent_soft_fill` | Matches `Settings` / `Back to Apps` switcher; `Rescan` remains the sole `PrimaryFilled` |
| 2 | Cleanup page header | Summary pills (`Reclaimable` / `Self-rebuilding`) | Semantic §4B `paint_status_chip` (icon + label) | GREEN: `pill_green_fill` + `status_green` + `✓`; YELLOW: `pill_amber_fill` + `status_amber` + `!` | Separate pills; YELLOW bytes never enter Reclaimable |
| 3 | Cleanup page groups | `Worth deleting · Reclaimable` (first) & `Self-rebuilding · Not counted in reclaimable` (below) | Neutral `draw_crisp_frame` cards + §4B status chips | `pal.panel` / `pal.border` / `pal.panel_alt` rows | Pure neutral backgrounds (`R == G == B`), sorted descending by byte size inside each group |
| 4 | Cleanup location rows | Owner, full path, size, `GREEN` / `YELLOW` status chip, verbatim catalog reason | Read-only neutral row (`Sense::hover()`) + §4B status chip | `pal.panel_alt`, `pal.text`, `pal.muted`, `status_green` / `status_amber` | Zero row action controls (no Delete, Remove, Clean, or Locate buttons) |

---

## 2. Classification Engine & Catalog Rules

- **Catalog (`data/cache_zones.toml`)**: Embedded via `include_str!("../../../data/cache_zones.toml")` in `crates/y-core/src/cache_zones.rs` with optional exe-dir overrides (`cache_zones.toml` or `data/cache_zones.toml`); invalid override logs `WARN [y-storage]` and falls back to `"embedded"`.
- **Whole-Segment Matching**: `normalize_path_segments` strips `\\?\` / `\\.\` and drive prefixes (`C:`), splits on `\` or `/`, and lowercases. `matches_segments` checks `path_segs.windows(pat_segs.len()).any(|w| w == pat_segs)` so matches always start on whole-segment boundaries and reach path end or a deeper segment (raw substring matching is impossible).
- **Precedence & Conflicts**: Longer (more segment-specific) patterns win; equal-specificity ties resolve to `None` (no class) and log a warning. Unmatched locations receive `cache_class: None, cache_reason: None`.
- **Byte-Invariance**: `classify_report_cache_zones` attaches `cache_class` and `cache_reason` only across all report pools (`apps`, `shared_caches`, `your_files`, `windows_system`, `unattributed`); it never modifies any `bytes`, `total_bytes`, owner, or list membership.

---

## 3. Workspace Test Suite (`cargo test --workspace`, 0 warnings)

- **`y-core`**: **80 / 80 passed**, **0 failed** (`74` prior + `6` new in `crates/y-core/tests/cache_zones_tests.rs`):
  - `embedded_catalog_parses_validates_and_has_no_internal_conflicts`: validates `data/cache_zones.toml` and verifies every seeded entry classifies cleanly with zero conflicts.
  - `invalid_overrides_fail_validation_and_fall_back_to_embedded`: verifies drive-letter/empty/invalid TOML rejection and `load_for_exe_dir` fallback + valid override loading.
  - `suffix_matching_respects_whole_segment_boundaries_and_rejects_raw_substrings`: verifies exact, case-insensitive, forward-slash, relocated-root, and deeper-child matches while rejecting substring near-misses (`MyNVIDIA\DXCache`, `NVIDIA\DXCacheBackup`, `Temporary`, `Microsoft\Templates`, `npm-cache-old`, `SuperD3DSCache`, `CrashDumpsArchive`, `TempBackup\Work`) and broader parent dirs (`AppData\Roaming\discord`, `AppData\Local\Spotify`, `AppData\Local\NuGet`, `AppData\Local\pip`).
  - `longer_pattern_wins_over_shorter_pattern_regardless_of_order`: proves `AppData\Local\Temp` (3 segments) beats `Local\Temp` (2) and `Temp` (1).
  - `equal_specificity_conflicts_resolve_to_no_class_and_log`: proves equal-segment-count ties resolve to `None` and emit a conflict log.
  - `report_classification_leaves_bytes_untouched_and_yellow_never_enters_reclaimable`: proves zero byte mutation across all pools, unmatched items remain `None`, GREEN reclaimable excludes YELLOW, and descending byte order holds.
- **`y-platform-windows`**: **11 / 11 passed**, **0 failed**.
- **`y-storage`**: **63 / 63 passed**, **0 failed** (`62` prior + `1` new in `apps/y-storage/src/ui.rs`):
  - `all_views_render_without_panicking`: extended to include `ActiveView::Cleanup`.
  - `cleanup_view_renders_green_reclaimable_and_yellow_groups_without_action_controls`: verifies in both `Dark` and `Light` modes that Main masthead shows `Cleanup` as `SecondaryOutline`, Cleanup view renders GREEN (`Worth deleting · Reclaimable`) above YELLOW (`Self-rebuilding · Not counted in reclaimable`), `Reclaimable · 3.00 GB (2)` excludes `8.00 GB` YELLOW (`11.00 GB` never appears), rows sort descending by size with owner, full path, `GREEN`/`YELLOW` status chips, verbatim reasons, and zero action controls (`Delete`, `Remove`, `Clean`, `Locate`).

---

## 4. Live-Scan Battery (`--ephemeral --all-drives`, pre-round vs post-round)

- **Post-round scan**: `302` apps, `43,409 ms`, `cache_zones_source = "embedded"`.
- **Standing Invariants**:
  - `EA SPORTS™ FIFA 23`: pre `107,199,710,486 B` vs post `107,199,710,486 B` (**diff `0 B`**)
  - `Store: MSTeams`: pre `279,428,566 B` vs post `279,428,566 B` (**diff `0 B`**)
- **Per-Drive Reconciliation** (exact `Apps + Caches + Your files + Unattributed + Win/sys - Hardlinks + Free - DriveTotal`):
  - `C:`: `84,747,700,037 + 14,847,238,593 + 3,219,506,023 + 1,564,169,466 + 49,709,514,393 - 0 + 94,144,622,592 = 248,232,751,104` (**diff `0 B`**)
  - `D:`: `436,213,401,007 + 355,170 + 153,012,936,304 + 2,444,740,702 + 93,270,633 - 54,255,516,232 + 462,659,297,280 = 1,000,168,484,864` (**diff `0 B`**)
  - `Y:`: `22,713,162,587 + 0 + 0 + 39,184,213,786 + 6,329,526 - 2,292,766,507 + 196,448,169,984 = 256,059,109,376` (**diff `0 B`**)
  - `Z:`: `219,036,430,998 + 0 + 0 + 12,089,493 + 1,458,652,373 - 0 + 41,635,774,464 = 262,142,947,328` (**diff `0 B`**)
- **Pre vs Post App Totals**: `291 / 302` apps matched to the exact byte (`0 B` diff). The `11` apps with deltas reflect live runtime writes on the active machine during the ~2 minutes between the two scans (`Microsoft Edge` `-7,787,636 B`, `NVIDIA App 11.0.9.585` `-1 B`, `Microsoft Visual Studio Code (User)` `+344,064 B`, `.gemini` `+2,500,336 B`, `.gradle` `+203,827 B`, and 6 Store packages `+136 B` to `+747 B`).

---

## 5. Live Classification Table (Owner's Machine)

- **GREEN (Reclaimable Total)**: **`3,553,202,230 B` (`3.31 GB`)** across `5` locations
- **YELLOW (Self-Rebuilding Total — NEVER counted in reclaimable)**: **`12,485,737,837 B` (`11.63 GB`)** across `7` locations
- Zero false positives; every non-cache folder (install bodies, user documents, `Package Cache\{GUID}`, whole `AppData\Roaming\discord` / `AppData\Local\Spotify` roots) remains unclassified.

| Class | Owner | Path | Size (Bytes) | Reason |
|---|---|---|---:|---|
| GREEN | Shared & system caches | `C:\Users\Win\AppData\Local\Temp` | 1,800,790,330 | Windows user Temp folder: leftover installer and application temporary files; freed space stays freed. |
| GREEN | NVIDIA Graphics Driver 621.01 | `C:\ProgramData\NVIDIA Corporation\Downloader` | 1,353,670,640 | NVIDIA driver download leftovers: old installer packages kept after driver updates; freed space stays freed. |
| GREEN | Shared & system caches | `C:\Users\Win\AppData\Local\CrashDumps` | 336,281,191 | Application crash dump files: diagnostic dumps from past crashes that are not needed for normal operation; freed space stays freed. |
| GREEN | Shared & system caches | `C:\Users\Win\AppData\Local\Microsoft\Windows\Explorer` | 62,428,005 | Windows Explorer thumbnail and icon cache: stale caches accumulate over time, and Explorer regenerates only items you view next. |
| GREEN | Shared & system caches | `C:\Users\Win\AppData\Local\SquirrelTemp` | 32,064 | Squirrel installer Temp folder: leftover Electron application update staging files; freed space stays freed. |
| YELLOW | Shared & system caches | `C:\Users\Win\AppData\Local\NVIDIA\DXCache` | 10,441,838,592 | NVIDIA DirectX shader cache: games recompile shaders on launch, causing temporary stutter and regrowing to a similar size. |
| YELLOW | Shared & system caches | `C:\Users\Win\AppData\Local\D3DSCache` | 1,874,481,064 | Windows Direct3D shader cache: rebuilt by DirectX apps and games on next launch with temporary shader-compile stalls. |
| YELLOW | Unattributed | `C:\ProgramData\Microsoft\Search` | 106,008,712 | Windows Search index database: Windows Search re-indexes in the background, consuming CPU and disk I/O before returning to a similar size. |
| YELLOW | Shared & system caches | `C:\Users\Win\AppData\Local\NVIDIA\GLCache` | 53,892,738 | NVIDIA OpenGL shader cache: rebuilt automatically by OpenGL apps and games with temporary shader-compile stutter. |
| YELLOW | Shared & system caches | `C:\Users\Win\AppData\Local\AMD\DxCache` | 8,781,824 | AMD DirectX shader cache: games recompile shaders on launch, causing temporary stutter while rebuilding. |
| YELLOW | Shared & system caches | `C:\Users\Win\AppData\Local\AMD\DxcCache` | 730,924 | AMD DXC shader cache: rebuilt by DirectX 12 titles on launch with temporary shader-compile stutter. |
| YELLOW | Shared & system caches | `C:\Users\Win\AppData\Local\AMD\VkCache` | 3,983 | AMD Vulkan pipeline cache: rebuilt on Vulkan app and game launch with temporary pipeline-compile stutter. |

---

## 6. Release Build & Deployment

- **`cargo build --release --bin y-storage`**: **0 warnings** (`1m 42s`).
- **Deployed Binary**: `Y:\Apps\y-storage\y-storage.exe`
  - **SHA-256**: `D5F806EE1DBF955B8A52A82300341ADC3F5ED8E1AB806F725ABD243B28CDBB9D`
- **GUI Smoke Test**: `Y:\Apps\y-storage\y-storage.exe --smoke-gui-ms 500` -> `ExitCode = 0` (`AMD Radeon(TM) Graphics (Dx12, IntegratedGpu)`).

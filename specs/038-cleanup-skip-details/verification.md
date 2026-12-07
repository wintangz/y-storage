# Verification 038 — `cleanup-skip-details`

**Scope:** Persist `CleanExecutionResult.skipped_samples` (up to `MAX_SKIPPED_SAMPLES = 20`) into `CleanupLogEntry` with backward-compatible deserialization (`crates/y-core/src/cache_zones.rs`, `apps/y-storage/src/win32_host.rs`) and add expandable skipped-path details + `"and N more"` overflow / legacy fallback display to Cleanup history (`apps/y-storage/src/ui.rs`). `crates/y-platform-windows/src/cleaner.rs` was **not** modified. Zero screenshots captured per round instructions.

**TRIPWIRE Triggered:** Because `CleanupLogEntry` lives in `crates/y-core/src/cache_zones.rs`, this round touched `crates/y-core`, triggering the full TRIPWIRE battery (complete workspace test suite + full live-scan battery with FIFA 23, Store: MSTeams, and 0 B drive reconciliation invariants).

---

## 1. Component Scope Table (`wt-ui-library` §0 / §4B / §6)

| # | Screen / Place | Component Instance | Variant & Form | Palette Tokens | Notes |
|---|---|---|---|---|---|
| 1 | Cleanup history row | Expandable skipped-paths toggle row (`skipped_files > 0`) | Neutral clickable split row with crisp vector `draw_chevron` | Expanded: `pal.accent_line` chevron + `pal.text` label; Collapsed: `pal.muted` chevron & label | Label reads `"Show skipped paths (N)"` / `"Hide skipped paths (N)"`; no gradients or non-monochrome colors |
| 2 | Cleanup history row (expanded) | Nested skipped-paths container | Neutral bordered container (`RADIUS_PILL`) | `pal.panel` fill + `1.0_f32` `pal.border` stroke; monospace paths `pal.text`; meta `pal.muted` | Lists up to 20 recorded paths, `"and N more"` when `unshown_skipped_count() > 0`, or legacy fallback note when `skipped_files > 0` and `skipped_paths` is empty |

---

## 2. Schema, Plumbing, & Backward Compatibility

- **`crates/y-core/src/cache_zones.rs`**:
  - Added `#[serde(default, skip_serializing_if = "Vec::is_empty")] pub skipped_paths: Vec<String>` to `CleanupLogEntry`.
  - Added `CleanupLogEntry::unshown_skipped_count(&self) -> u64` (`self.skipped_files.saturating_sub(self.skipped_paths.len() as u64)`).
- **`apps/y-storage/src/win32_host.rs`**:
  - Plumbed `exec_res.skipped_samples` into `CleanupLogEntry.skipped_paths` in `run_clean_batch_io` when `exec_res.refused.is_none()` (and `Vec::new()` for owner-running or deleter refusals).
- **`apps/y-storage/src/ui.rs`**:
  - Added `pub expanded_cleanup_history: HashSet<usize>` to `StorageUiState`.
  - Updated `draw_cleanup_history` so entries with `entry.skipped_files > 0` toggle independently by log index, rendering `skipped_paths` in monospace, `"and {more} more"` when `skipped_files > skipped_paths.len()`, and `"Skipped file paths were not recorded for this earlier cleanup."` when a pre-round-038 partial-clean log entry has `skipped_files > 0` and no `skipped_paths`.
  - There is no separate post-clean result banner or dialog outside Cleanup history (post-clean flows update the in-place report and append to Cleanup history).

---

## 3. Workspace Test Suite — TRIPWIRE (`cargo test --workspace`, 0 warnings)

Total workspace suite: **163 / 163 passed**, **0 failed**, **0 warnings**.

- **`y-core`**: **83 / 83 passed**, **0 failed** (`82` prior + `1` new in `crates/y-core/tests/cache_zones_tests.rs`):
  - `cleanup_log_round_trip_preserves_skipped_paths_and_handles_legacy_json`:
    - Verifies atomic `CleanupLog` round-trip preserves 20 `skipped_paths` alongside `skipped_files = 25` (`unshown_skipped_count() == 5`).
    - Verifies `unshown_skipped_count() == 0` for exact sample matches (`2` vs `2`) and `saturating_sub` safety (`1` vs `2`).
    - Verifies a pre-round-038 JSON entry (omitting `skipped_paths`, `skipped_files = 3`, `partially_cleaned`) deserializes with `skipped_paths.is_empty()` and omits `"skipped_paths"` on serialization.
- **`y-platform-windows`**: **16 / 16 passed**, **0 failed** (`cleaner.rs` untouched).
- **`y-storage`**: **64 / 64 passed**, **0 failed** (`63` prior + `1` new in `apps/y-storage/src/ui.rs`):
  - `ui::tests::cleanup_history_skipped_paths_expand_overflow_and_legacy_modes` (tested in both `ThemeMode::Dark` and `ThemeMode::Light`):
    - Verifies collapsed state hides paths while rendering `"Show skipped paths (25)"`, `"Show skipped paths (2)"`, and `"Show skipped paths (3)"`.
    - Verifies click interaction expands an entry (`expanded_cleanup_history`).
    - Verifies expanded overflow entry displays sample paths + `"and 5 more"`; exact sample entry omits `"and 0 more"`; pre-round-038 legacy JSON entry shows `"Skipped file paths were not recorded for this earlier cleanup."` instead of `"and 3 more"`.

---

## 4. Live Proof — Real Partial Clean on Owner's Machine

Inside `C:\Users\Win\AppData\Local\SquirrelTemp` (GREEN-classified, empty prior to proof):
1. Created temporary files `proof_unlocked.tmp` (`128 B`) and `proof_locked.tmp` (`256 B`).
2. Held an exclusive read/write handle (`FileShare::None`) open on `proof_locked.tmp`.
3. Executed `Y:\Apps\y-storage\y-storage.exe --clean-classified-location "C:\Users\Win\AppData\Local\SquirrelTemp"`:
   - `ExitCode = 0`
   - While locked: `proof_unlocked.tmp` was permanently deleted (`exists = False`), `proof_locked.tmp` survived (`exists = True`).
4. Released the handle and deleted temporary `proof_locked.tmp` (`SquirrelTemp` returned cleanly to `0` items).

**Persisted Cleanup Log (`C:\Users\Win\AppData\Local\y-storage\cleanup_log.json`)** — preserved both pre-round-038 entries cleanly (including the owner's `Temp` `partially_cleaned` entry without `skipped_paths`) and recorded the exact skipped path on the new entry:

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
    },
    {
      "timestamp_unix": 1796636793,
      "timestamp_display": "2026-12-07 18:46:33",
      "owner": "Shared & system caches",
      "path": "C:\\Users\\Win\\AppData\\Local\\Temp",
      "class": "green",
      "bytes_before": 1800844337,
      "bytes_freed": 1491310467,
      "skipped_files": 61,
      "outcome": {
        "status": "partially_cleaned"
      }
    },
    {
      "timestamp_unix": 1796637491,
      "timestamp_display": "2026-12-07 18:58:11",
      "owner": "Shared & system caches",
      "path": "C:\\Users\\Win\\AppData\\Local\\SquirrelTemp",
      "class": "green",
      "bytes_before": 384,
      "bytes_freed": 128,
      "skipped_files": 1,
      "skipped_paths": [
        "C:\\Users\\Win\\AppData\\Local\\SquirrelTemp\\proof_locked.tmp"
      ],
      "outcome": {
        "status": "partially_cleaned"
      }
    }
  ]
}
```

---

## 5. Post-Clean Live-Scan Battery — TRIPWIRE (`--ephemeral --all-drives`)

- **Scan**: `302` apps, `54,025 ms`
- **Standing Invariants**:
  - `EA SPORTS™ FIFA 23`: **`107,199,710,486 B`** (exact)
  - `Store: MSTeams`: **`279,428,566 B`** (exact)
- **Per-Drive Reconciliation** (`Apps + Caches + YourFiles + Unattributed + WinSys - HardlinkOverlap + Free - DriveTotal`):
  - `C:`: `84,797,071,158 + 13,357,122,192 + 3,221,636,036 + 1,571,344,190 + 49,745,099,576 - 0 + 95,540,477,952 = 248,232,751,104` (**diff `0 B`**)
  - `D:`: `436,213,401,007 + 355,170 + 153,012,936,304 + 2,444,740,702 + 93,270,633 - 54,255,516,232 + 462,659,297,280 = 1,000,168,484,864` (**diff `0 B`**)
  - `Y:`: `22,713,424,731 + 0 + 0 + 40,499,320,938 + 6,329,526 - 2,295,982,203 + 195,136,016,384 = 256,059,109,376` (**diff `0 B`**)
  - `Z:`: `219,036,430,998 + 0 + 0 + 12,089,493 + 1,458,652,373 - 0 + 41,635,774,464 = 262,142,947,328` (**diff `0 B`**)

---

## 6. Release Build & Deployment

- **`cargo build --release --bin y-storage`**: **0 warnings** (`1m 31s`).
- **Deployed Binary**: `Y:\Apps\y-storage\y-storage.exe`
  - **SHA-256**: `828048AC9F2D109818AD56754DD3943607C89B7CDC7BCE0C42B0B4888A44B53B`
- **GUI Smoke Test**: `Y:\Apps\y-storage\y-storage.exe --smoke-gui-ms 500` -> `ExitCode = 0` (`AMD Radeon(TM) Graphics (Dx12, IntegratedGpu)`).

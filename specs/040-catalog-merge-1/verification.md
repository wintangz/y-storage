# Verification 040 — `catalog-merge-1`

**Scope:** Additions-only merge of **108** vetted entries mined from Winapp2/BleachBit plus **3** hand-authored entries into `data/cache_zones.toml` (`36 -> 144 -> 147` total entries, `0` deletions), fixture & catalog-load conflict tests (`crates/y-core/tests/cache_zones_tests.rs`), and removal of the leftover `--clean-classified-location` CLI flag and `execute_confirmed_clean_batch` helper (`apps/y-storage/src/{main.rs,win32_host.rs}`; GUI deletion flow untouched). No screenshots captured per round instructions.

---

## 1. Catalog Additions & CLI Cleanup

- **`data/cache_zones.toml` (additions-only)**:
  - Verified `git diff --numstat -- data/cache_zones.toml`: `674 insertions, 0 deletions` (none of the prior `36` entries were edited, reordered, or removed).
  - Appended `108` mined entries (`note = "Mined from Winapp2/BleachBit public cleaner datasets; vetted merge 2026-12-07"`) -> `144` entries.
  - Appended `3` hand-authored entries (`note = "Hand-authored 2026-12-07"`): `.cache\huggingface` (`yellow`), `.ollama\models` (`yellow`), `unrealengine\common\deriveddatacache` (`yellow`) -> **`147` entries total**.
- **CLI Flag Removal (`--clean-classified-location`)**:
  - Removed `--clean-classified-location`, `clean_classified_path`, its dispatch block in `apps/y-storage/src/main.rs`, and `execute_confirmed_clean_batch` in `apps/y-storage/src/win32_host.rs` (GUI `run_clean_batch_io`, `apply_batch_clean_to_controller`, and `trigger_background_clean` remain untouched).
  - Grep proof (`Get-ChildItem -Path crates,apps -Recurse -Filter *.rs | Select-String -Pattern "clean-classified-location|clean_classified_path|execute_confirmed_clean_batch"`): **`0` matches**.

---

## 2. Full Workspace Test Suite (`cargo test --workspace`, 0 warnings)

Total workspace suite: **165 / 165 passed**, **0 failed**, **0 warnings**.

- **`y-core`**: **84 / 84 passed**, **0 failed** (`83` prior + `1` new in `crates/y-core/tests/cache_zones_tests.rs`):
  - `embedded_catalog_parses_validates_and_has_no_internal_conflicts`: asserts `cat.entries.len() == 147` and verifies all `147` entries classify cleanly with zero equal-specificity conflicts.
  - `hand_authored_ai_and_unreal_patterns_classify_yellow`: verifies canonical full paths (`C:\Users\X\.cache\huggingface`, nested hub child, `C:\Users\X\.ollama\models`, relocated `D:\AI\.ollama\models`, `C:\Users\X\AppData\Local\UnrealEngine\Common\DerivedDataCache`) classify `YELLOW` with zero conflicts, and sibling non-matches (`.ollama\config`, `.cache\huggingface-backup`, `UnrealEngine\Common\Saved`) return `None`.
- **`y-platform-windows`**: **16 / 16 passed**, **0 failed**.
- **`y-storage`**: **65 / 65 passed**, **0 failed**.

---

## 3. Live-Scan Battery (`--ephemeral --all-drives`)

- **Scan**: `302` apps, `55,757 ms`, `cache_zones_source = "embedded"`.
- **Standing Invariants**:
  - `EA SPORTS™ FIFA 23`: **`107,199,710,486 B`** (exact)
  - `Store: MSTeams`: **`279,428,566 B`** (exact)
- **Per-Drive Reconciliation** (`Apps + Caches + YourFiles + Unattributed + WinSys - HardlinkOverlap + Free - DriveTotal`):
  - `C:`: `85,328,384,992 + 13,982,924,026 + 3,223,631,693 + 1,577,888,416 + 49,764,666,681 - 0 + 94,355,255,296 = 248,232,751,104` (**diff `0 B`**)
  - `D:`: `436,213,401,007 + 355,170 + 153,012,936,304 + 2,444,740,702 + 93,270,633 - 54,255,516,232 + 462,659,297,280 = 1,000,168,484,864` (**diff `0 B`**)
  - `Y:`: `22,713,430,363 + 0 + 0 + 40,527,742,659 + 6,329,526 - 2,292,772,052 + 195,104,378,880 = 256,059,109,376` (**diff `0 B`**)
  - `Z:`: `219,036,430,998 + 0 + 0 + 12,089,493 + 1,458,652,373 - 0 + 41,635,774,464 = 262,142,947,328` (**diff `0 B`**)

---

## 4. Live Classification Delta (vs `specs/036-cleanup-catalog/verification.md`)

- **No class losses or changes**: All `11` non-empty locations from `specs/036` present on disk kept their exact class (`4` `GREEN`: `AppData\Local\Temp`, `NVIDIA Corporation\Downloader`, `Local\CrashDumps`, `Microsoft\Windows\Explorer`; `7` `YELLOW`: `NVIDIA\DXCache`, `D3DSCache`, `Microsoft\Search`, `NVIDIA\GLCache`, `AMD\DxCache`, `AMD\DxcCache`, `AMD\VkCache`). (`C:\Users\Win\AppData\Local\SquirrelTemp` was emptied to `0 B` during Round 037 live cleanup verification so it has no non-zero folder item in the scan report, and continues to match `green` in the catalog.) Cross-check against the prior Round 038 scan (`36`-entry catalog) also confirmed **0 lost or changed classifications** across every previously classified path.
- **Updated Totals**: **GREEN (Reclaimable)** = **`2,727,776,947 B`** (`6` locations); **YELLOW (Self-rebuilding, excluded from reclaimable)** = **`13,281,291,266 B`** (`11` locations).
- **Locations Gaining a Class (`6` newly classified items)**:

| Class | Owner | Pool | Path | Size (Bytes) |
|---|---|---|---|---:|
| YELLOW | Steam | App (`Steam`) | `C:\Users\Win\AppData\Local\Steam\htmlcache` | 772,997,044 |
| GREEN | Steam | App (`Steam`) | `Z:\Games\Steam\logs` | 40,674,510 |
| YELLOW | Steam | App (`Steam`) | `Z:\Games\Steam\depotcache` | 14,460,832 |
| GREEN | Steam | App (`Steam`) | `Z:\Games\Steam\dumps` | 1,260,122 |
| YELLOW | Shared & system caches | `shared_caches` | `C:\Users\Win\AppData\Local\Microsoft\Windows\Caches` | 774,088 |
| YELLOW | Shared & system caches | `shared_caches` | `D:\Games\Steam\steamapps\shadercache` | 355,170 |

---

## 5. Release Build & Deployment

- **`cargo build --release --bin y-storage`**: **0 warnings** (`1m 13s`).
- **Deployed Binary**: `Y:\Apps\y-storage\y-storage.exe`
  - **SHA-256**: `9A6B846D05DF383B03E2360EA028324F92A76168C37D583DDF57975C97920EDF`
- **GUI Smoke Test**: `Y:\Apps\y-storage\y-storage.exe --smoke-gui-ms 500` -> `ExitCode = 0` (`AMD Radeon(TM) Graphics (Dx12, IntegratedGpu)`).

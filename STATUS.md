# y-storage Status

- **Branch / Latest Code Commit**: `main` (`cleanup-delete`: guarded contents-only deleter, Toolhelp32 running-owner block, `Clean`/`Clean selected` actions, itemised confirmation modal with YELLOW regrow warning & GREEN-only reclaimable total, in-place re-measurement/merge, and persistent `cleanup_log.json` + Cleanup history UI)
- **Verification Report**: `specs/037-cleanup-delete/verification.md` (+ `specs/036-cleanup-catalog/verification.md`)
- **Deployed Binary**: `Y:\Apps\y-storage\y-storage.exe` (SHA-256 `4D30382837FC65C4187B9C8FA6599581774281022E1F72D35BF4FA6AB051DA44`)
- **GPU Adapter**: `AMD Radeon(TM) Graphics` (`Dx12`, `IntegratedGpu`; `NvOptimusEnablement = 0` + `AmdPowerXpressRequestHighPerformance = 0` exported)

## Tests
- **`y-storage` (`cargo test -p y-storage`, 0 warnings)**: **63 / 63 passed**, **0 failed** (`cleanup_view_renders_...` extended for Clean actions, running-owner block, itemised confirmation modal, and Cleanup history)
- **`y-platform-windows` (`cargo test -p y-platform-windows`, 0 warnings)**: **16 / 16 passed**, **0 failed** (`11` prior + `5` new in `crates/y-platform-windows/tests/cleaner_tests.rs`)
- **`y-core` (`cargo test -p y-core`, 0 warnings)**: **82 / 82 passed**, **0 failed** (`80` prior + `2` new in `crates/y-core/tests/cache_zones_tests.rs`)

## Perf (`--bench-perf`, 1275x900, 120 DPI, GPU `AMD Radeon(TM) Graphics` DX12, unchanged since `5f64537`)
- **Idle 5s**: `0.0%` single-core CPU (`0` `WM_PAINT`)
- **Scroll collapsed / expanded**: `1.27 ms` / `1.31 ms` (`0.46 ms` / `0.48 ms` GPU paint+present; down from `6.06 ms` / `6.10 ms`)
- **Resize drag**: `0.64 ms` GPU draw+present (`22.51 ms` total incl. DXGI swapchain `ResizeBuffers` on every synthetic resize tick)

## Live Proof & Post-Clean Rescan (`--ephemeral --all-drives`, `cleanup-delete`)
- **Live Clean (`SquirrelTemp`)**: `C:\Users\Win\AppData\Local\SquirrelTemp` `32,064 B` -> `0 B` (`bytes_freed = 32,064 B`, folder survived, `cleanup_log.json` + `last_scan.json` updated)
- **Standing Invariants (`302` apps, `57,060 ms`)**: `EA SPORTS™ FIFA 23` (`107,199,710,486 B`) / `Store: MSTeams` (`279,428,566 B`); `diff = 0 B` on all drives (`C:`, `D:`, `Y:`, `Z:`) after live clean

## Next Queued Rounds
- None queued.

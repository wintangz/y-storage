# y-storage Status

- **Branch / Latest Code Commit**: `main` (`cleanup-catalog`: authored `data/cache_zones.toml` catalog, whole-segment suffix classification in `y-core`, and read-only `ActiveView::Cleanup` page aggregating GREEN reclaimable vs YELLOW self-rebuilding locations with zero deletion)
- **Verification Report**: `specs/036-cleanup-catalog/verification.md`
- **Deployed Binary**: `Y:\Apps\y-storage\y-storage.exe` (SHA-256 `D5F806EE1DBF955B8A52A82300341ADC3F5ED8E1AB806F725ABD243B28CDBB9D`)
- **GPU Adapter**: `AMD Radeon(TM) Graphics` (`Dx12`, `IntegratedGpu`; `NvOptimusEnablement = 0` + `AmdPowerXpressRequestHighPerformance = 0` exported)

## Tests
- **`y-storage` (`cargo test -p y-storage`, 0 warnings)**: **63 / 63 passed**, **0 failed** (`62` prior + `1` new `cleanup_view_renders_green_reclaimable_and_yellow_groups_without_action_controls`, plus `ActiveView::Cleanup` in `all_views_render_without_panicking`)
- **`y-platform-windows` (`cargo test -p y-platform-windows`, 0 warnings)**: **11 / 11 passed**, **0 failed**
- **`y-core` (`cargo test -p y-core`, 0 warnings)**: **80 / 80 passed**, **0 failed** (`74` prior + `6` new in `crates/y-core/tests/cache_zones_tests.rs`)

## Perf (`--bench-perf`, 1275x900, 120 DPI, GPU `AMD Radeon(TM) Graphics` DX12, unchanged since `5f64537`)
- **Idle 5s**: `0.0%` single-core CPU (`0` `WM_PAINT`)
- **Scroll collapsed / expanded**: `1.27 ms` / `1.31 ms` (`0.46 ms` / `0.48 ms` GPU paint+present; down from `6.06 ms` / `6.10 ms`)
- **Resize drag**: `0.64 ms` GPU draw+present (`22.51 ms` total incl. DXGI swapchain `ResizeBuffers` on every synthetic resize tick)

## Live Rescan (`--ephemeral --all-drives`, `cleanup-catalog`)
- **Standing Invariants (`302` apps, `43,409 ms`)**: `EA SPORTS™ FIFA 23` (`107,199,710,486 B`) / `Store: MSTeams` (`279,428,566 B`); `diff = 0 B` on all drives (`C:`, `D:`, `Y:`, `Z:`)
- **Cleanup Classification (`embedded`)**: `5` GREEN (`3,553,202,230 B` / `3.31 GB` reclaimable) + `7` YELLOW (`12,485,737,837 B` / `11.63 GB` self-rebuilding, excluded from reclaimable)

## Next Queued Rounds
- None queued.

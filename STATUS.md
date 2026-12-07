# y-storage Status

- **Branch / Latest Code Commit**: `main` (`primary-fill-settings`: `ButtonVariant::PrimaryFilled` on Rescan actions, Rulebook reset renamed to `"Reset rulebook"`, neutral `"Windows defaults"` chips with accent lock glyph only)
- **Verification Report**: `specs/035-primary-fill-settings/verification.md` (+ `specs/034-gpu-renderer/verification.md`)
- **Deployed Binary**: `Y:\Apps\y-storage\y-storage.exe` (SHA-256 `09A965F97DE4841B0FD2BAEBFE412AD1B29A97D2961C7D6B70E9C12F0A916222`)
- **GPU Adapter**: `AMD Radeon(TM) Graphics` (`Dx12`, `IntegratedGpu`; `NvOptimusEnablement = 0` + `AmdPowerXpressRequestHighPerformance = 0` exported)

## Tests
- **`y-storage` (`cargo test -p y-storage`, 0 warnings)**: **62 / 62 passed**, **0 failed** (`61` prior + `1` new `masthead_and_pod_rescan_buttons_render_primary_filled_with_on_accent_ink`, plus extended `PrimaryFilled` contrast/state, Rulebook reset rename, and neutral Windows-defaults chip assertions)
- **`y-platform-windows`** (untouched since `31d82cb`): **11 / 11 passed**
- **`y-core`** (untouched since `e2ed91f`): **74 / 74 passed**

## Perf (`--bench-perf`, 1275x900, 120 DPI, GPU `AMD Radeon(TM) Graphics` DX12, unchanged since `5f64537`)
- **Idle 5s**: `0.0%` single-core CPU (`0` `WM_PAINT`)
- **Scroll collapsed / expanded**: `1.27 ms` / `1.31 ms` (`0.46 ms` / `0.48 ms` GPU paint+present; down from `6.06 ms` / `6.10 ms`)
- **Resize drag**: `0.64 ms` GPU draw+present (`22.51 ms` total incl. DXGI swapchain `ResizeBuffers` on every synthetic resize tick)

## Live Rescan (`--ephemeral --all-drives`, unchanged since `31d82cb`)
- **Family Rollup (`app-family-rollup`)**: `296` apps -> `229` top-level entries (`23` families); `sum_entries == sum_apps` (`592,447,800,423 B`, `byte_diff = 0 B`)
- **Standing Invariants (`296` apps, `25,511 ms`)**: `EA SPORTS™ FIFA 23` (`107,199,710,486 B`) / `Store: MSTeams` (`279,428,566 B`); `diff = 0 B` on all drives (`C:`, `D:`, `Y:`, `Z:`)

## Next Queued Rounds
- None queued.

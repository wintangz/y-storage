# y-storage Status

- **Branch / Latest Code Commit**: `main` (`gpu-renderer`: replaced `SoftwarePainter` with `egui-wgpu` `0.29` DX12 integrated-GPU renderer)
- **Verification Report**: `specs/034-gpu-renderer/verification.md`
- **Deployed Binary**: `Y:\Apps\y-storage\y-storage.exe` (SHA-256 `C564DCB47E28EF880A77A90F90955DDB27A39469113B1A0F4F9C3A3B07A95AE1`)
- **GPU Adapter**: `AMD Radeon(TM) Graphics` (`Dx12`, `IntegratedGpu`; `NvOptimusEnablement = 0` + `AmdPowerXpressRequestHighPerformance = 0` exported)

## Tests
- **`cargo test --workspace` (0 warnings)**: **146 / 146 passed**, **0 failed**
- **`y-storage`**: **61 / 61 passed** (`3` `ui.rs` pixel tests rewritten to mesh assertions, `3` `sw_painter.rs` tests removed, `2` `gpu_renderer.rs` DX12 colour-space + DPI tests added)
- **`y-platform-windows`** (untouched since `31d82cb`): **11 / 11 passed**
- **`y-core`** (untouched since `e2ed91f`): **74 / 74 passed**

## Perf (`--bench-perf`, 1275x900, 120 DPI, GPU `AMD Radeon(TM) Graphics` DX12)
- **Idle 5s**: `0.0%` single-core CPU (`0` `WM_PAINT`)
- **Scroll collapsed / expanded**: `1.27 ms` / `1.31 ms` (`0.46 ms` / `0.48 ms` GPU paint+present; down from `6.06 ms` / `6.10 ms`)
- **Resize drag**: `0.64 ms` GPU draw+present (`22.51 ms` total incl. DXGI swapchain `ResizeBuffers` on every synthetic resize tick)

## Live Rescan (`--ephemeral --all-drives`, unchanged since `31d82cb`)
- **Family Rollup (`app-family-rollup`)**: `296` apps -> `229` top-level entries (`23` families); `sum_entries == sum_apps` (`592,447,800,423 B`, `byte_diff = 0 B`)
- **Standing Invariants (`296` apps, `25,511 ms`)**: `EA SPORTS™ FIFA 23` (`107,199,710,486 B`) / `Store: MSTeams` (`279,428,566 B`); `diff = 0 B` on all drives (`C:`, `D:`, `Y:`, `Z:`)

## Next Queued Rounds
- None queued.
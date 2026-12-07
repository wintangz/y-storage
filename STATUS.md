# y-storage Status

- **Branch / Latest Code Commit**: `main` (`scroll-white-band-fix`: removed `paint_bottom_fade_overlay` white-band overpaint above ledger pagination footer + clamped `ScrollArea` `body_clip` vertically against `clip_rect_margin` bleed, with GPU pixel regression coverage in `gpu_renderer.rs`)
- **Verification Report**: `specs/039-scroll-white-band-fix/verification.md` (+ `specs/038-cleanup-skip-details/verification.md`, `specs/037-cleanup-delete/verification.md`, `specs/036-cleanup-catalog/verification.md`)
- **Deployed Binary**: `Y:\Apps\y-storage\y-storage.exe` (SHA-256 `5037FEBF885EAD60D6C8697101779D68AE6F7AEBFDFC67783B623DF27E8CE39F`)
- **GPU Adapter**: `AMD Radeon(TM) Graphics` (`Dx12`, `IntegratedGpu`; `NvOptimusEnablement = 0` + `AmdPowerXpressRequestHighPerformance = 0` exported)

## Tests
- **`y-storage` (`cargo test -p y-storage`, 0 warnings)**: **65 / 65 passed**, **0 failed** (`64` prior + `gpu_renderer::tests::ledger_scroll_has_no_white_band_overlay_and_clips_strictly_at_footer`)
- **`y-platform-windows` (unchanged since `a0db97a`)**: **16 / 16 passed**, **0 failed**
- **`y-core` (unchanged since `2f7f1bb`)**: **83 / 83 passed**, **0 failed**

## Perf (`--bench-perf`, 1275x900, 120 DPI, GPU `AMD Radeon(TM) Graphics` DX12, `scroll-white-band-fix`)
- **Idle 5s**: `0.0%` single-core CPU (`0` `WM_PAINT`)
- **Scroll collapsed 5s (`3381` frames)**: mean `1.430 ms`, p50 `1.378 ms`, worst `3.755 ms` (`9869` triangles/frame; before: mean `1.195 ms`, worst `5.717 ms`)
- **Scroll expanded 5s (`2996` frames)**: mean `1.614 ms`, p50 `1.497 ms`, worst `6.051 ms` (`9869` triangles/frame; before: mean `1.199 ms`, worst `4.158 ms`)
- **Resize drag 5s (`217` frames)**: mean `22.555 ms`, worst `27.678 ms` (`0.66 ms` GPU encode+present; incl. DXGI swapchain `ResizeBuffers`)

## Live Proof & Scan Invariants (unchanged since `2f7f1bb` — `crates/y-core` and `crates/y-platform-windows` untouched in 039)
- **Live Partial Clean (`SquirrelTemp`)**: `proof_unlocked.tmp` (`128 B`) deleted, exclusively locked `proof_locked.tmp` (`256 B`) skipped (`status: "partially_cleaned"`, `skipped_files: 1`, `skipped_paths: ["C:\\Users\\Win\\AppData\\Local\\SquirrelTemp\\proof_locked.tmp"]`)
- **Standing Invariants (`302` apps, `54,025 ms`)**: `EA SPORTS™ FIFA 23` (`107,199,710,486 B`) / `Store: MSTeams` (`279,428,566 B`); `diff = 0 B` on all drives (`C:`, `D:`, `Y:`, `Z:`)

## Next Queued Rounds
- None queued.

# y-storage Status

- **Branch / Latest Code Commit**: `main` (`cleanup-skip-details`: persist `skipped_paths` up to 20 samples in `CleanupLogEntry` with backward-compatible serde defaults, plumb `CleanExecutionResult.skipped_samples` in `win32_host.rs`, and add expandable skipped-path details + `"and N more"` / legacy fallback in Cleanup history)
- **Verification Report**: `specs/038-cleanup-skip-details/verification.md` (+ `specs/037-cleanup-delete/verification.md`, `specs/036-cleanup-catalog/verification.md`)
- **Deployed Binary**: `Y:\Apps\y-storage\y-storage.exe` (SHA-256 `828048AC9F2D109818AD56754DD3943607C89B7CDC7BCE0C42B0B4888A44B53B`)
- **GPU Adapter**: `AMD Radeon(TM) Graphics` (`Dx12`, `IntegratedGpu`; `NvOptimusEnablement = 0` + `AmdPowerXpressRequestHighPerformance = 0` exported)

## Tests (TRIPWIRE full workspace suite — 163 / 163 passed, 0 warnings)
- **`y-storage` (`cargo test -p y-storage`, 0 warnings)**: **64 / 64 passed**, **0 failed** (`63` prior + `cleanup_history_skipped_paths_expand_overflow_and_legacy_modes` covering Dark/Light toggle expand, `"and 5 more"` overflow, exact match, and legacy JSON fallback)
- **`y-platform-windows` (`cargo test -p y-platform-windows`, 0 warnings)**: **16 / 16 passed**, **0 failed** (`cleaner.rs` untouched)
- **`y-core` (`cargo test -p y-core`, 0 warnings)**: **83 / 83 passed**, **0 failed** (`82` prior + `cleanup_log_round_trip_preserves_skipped_paths_and_handles_legacy_json`)

## Perf (`--bench-perf`, 1275x900, 120 DPI, GPU `AMD Radeon(TM) Graphics` DX12, unchanged since `5f64537`)
- **Idle 5s**: `0.0%` single-core CPU (`0` `WM_PAINT`)
- **Scroll collapsed / expanded**: `1.27 ms` / `1.31 ms` (`0.46 ms` / `0.48 ms` GPU paint+present; down from `6.06 ms` / `6.10 ms`)
- **Resize drag**: `0.64 ms` GPU draw+present (`22.51 ms` total incl. DXGI swapchain `ResizeBuffers` on every synthetic resize tick)

## Live Proof & Post-Clean Rescan (`--ephemeral --all-drives`, `cleanup-skip-details`)
- **Live Partial Clean (`SquirrelTemp`)**: `proof_unlocked.tmp` (`128 B`) deleted, exclusively locked `proof_locked.tmp` (`256 B`) skipped; persisted `%LOCALAPPDATA%\y-storage\cleanup_log.json` preserves pre-round-038 entries cleanly and records `status: "partially_cleaned"`, `skipped_files: 1`, `skipped_paths: ["C:\\Users\\Win\\AppData\\Local\\SquirrelTemp\\proof_locked.tmp"]` (temp file cleaned up after releasing handle)
- **Standing Invariants (`302` apps, `54,025 ms`)**: `EA SPORTS™ FIFA 23` (`107,199,710,486 B`) / `Store: MSTeams` (`279,428,566 B`); `diff = 0 B` on all drives (`C:`, `D:`, `Y:`, `Z:`)

## Next Queued Rounds
- None queued.

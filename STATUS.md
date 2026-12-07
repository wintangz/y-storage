# y-storage Status

- **Branch / Latest Code Commit**: `main` (`catalog-merge-1`: additions-only merge of 108 vetted Winapp2/BleachBit entries + 3 hand-authored entries into `data/cache_zones.toml` (`36 -> 147`), fixture & zero-conflict tests in `y-core`, and removal of leftover `--clean-classified-location` CLI flag/helper)
- **Verification Report**: `specs/040-catalog-merge-1/verification.md` (+ `specs/039-scroll-white-band-fix/verification.md`, `specs/038-cleanup-skip-details/verification.md`, `specs/037-cleanup-delete/verification.md`, `specs/036-cleanup-catalog/verification.md`)
- **Deployed Binary**: `Y:\Apps\y-storage\y-storage.exe` (SHA-256 `9A6B846D05DF383B03E2360EA028324F92A76168C37D583DDF57975C97920EDF`)
- **GPU Adapter**: `AMD Radeon(TM) Graphics` (`Dx12`, `IntegratedGpu`; `NvOptimusEnablement = 0` + `AmdPowerXpressRequestHighPerformance = 0` exported)

## Tests (`cargo test --workspace`, 165 / 165 passed, 0 warnings)
- **`y-core` (`cargo test -p y-core`, 0 warnings)**: **84 / 84 passed**, **0 failed** (`83` prior + `hand_authored_ai_and_unreal_patterns_classify_yellow`; `embedded_catalog_parses_validates_and_has_no_internal_conflicts` asserts `147` entries and zero conflicts)
- **`y-platform-windows` (`cargo test -p y-platform-windows`, 0 warnings)**: **16 / 16 passed**, **0 failed**
- **`y-storage` (`cargo test -p y-storage`, 0 warnings)**: **65 / 65 passed**, **0 failed** (`64` prior + `gpu_renderer::tests::ledger_scroll_has_no_white_band_overlay_and_clips_strictly_at_footer`)

## Perf (`--bench-perf`, 1275x900, 120 DPI, GPU `AMD Radeon(TM) Graphics` DX12, `scroll-white-band-fix`)
- **Idle 5s**: `0.0%` single-core CPU (`0` `WM_PAINT`)
- **Scroll collapsed 5s (`3381` frames)**: mean `1.430 ms`, p50 `1.378 ms`, worst `3.755 ms` (`9869` triangles/frame; before: mean `1.195 ms`, worst `5.717 ms`)
- **Scroll expanded 5s (`2996` frames)**: mean `1.614 ms`, p50 `1.497 ms`, worst `6.051 ms` (`9869` triangles/frame; before: mean `1.199 ms`, worst `4.158 ms`)
- **Resize drag 5s (`217` frames)**: mean `22.555 ms`, worst `27.678 ms` (`0.66 ms` GPU encode+present; incl. DXGI swapchain `ResizeBuffers`)

## Live Scan & Classification Delta (`--ephemeral --all-drives`, `catalog-merge-1`)
- **Standing Invariants (`302` apps, `55,757 ms`)**: `EA SPORTS™ FIFA 23` (`107,199,710,486 B`) / `Store: MSTeams` (`279,428,566 B`); `diff = 0 B` on all drives (`C:`, `D:`, `Y:`, `Z:`)
- **Classification Delta (vs `specs/036`)**: **0** lost or changed classes; **6** locations newly classified (`C:\Users\Win\AppData\Local\Steam\htmlcache`, `Z:\Games\Steam\logs`, `Z:\Games\Steam\depotcache`, `Z:\Games\Steam\dumps`, `C:\Users\Win\AppData\Local\Microsoft\Windows\Caches`, `D:\Games\Steam\steamapps\shadercache`). Totals: `GREEN` `2,727,776,947 B` (`6` rows), `YELLOW` `13,281,291,266 B` (`11` rows).

## Next Queued Rounds
- None queued.

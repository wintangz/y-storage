# y-storage Status

- **Branch / Latest Code Commit**: `main` / tag `v1.0` (`first-release`: refreshed `README.md` + `1020x720` dark/light ledger screenshots, verified zero network/telemetry dependencies, built & deployed `v1.0` release binary, pushed `v1.0` tag, prepared `specs/041-first-release/release-notes-v1.0.md` for GitHub Web UI release creation)
- **Target GitHub Release URL**: `https://github.com/wintangz/y-storage/releases/tag/v1.0` (`v1.0` tag pushed; web UI publish + binary upload required because `gh` CLI is not installed)
- **Verification Report**: `specs/041-first-release/verification.md` (+ `specs/040-catalog-merge-1/verification.md`, `specs/039-scroll-white-band-fix/verification.md`, `specs/038-cleanup-skip-details/verification.md`, `specs/037-cleanup-delete/verification.md`, `specs/036-cleanup-catalog/verification.md`)
- **Deployed / Release Binary**: `Y:\Apps\y-storage\y-storage.exe` & `target\release\y-storage.exe` (`11,659,776 B`, SHA-256 `B58BE93A64642FA2A61981B0BE9740B43A9260D4947FAD2FBBA9E4269E66A421`)
- **GPU Adapter**: `AMD Radeon(TM) Graphics` (`Dx12`, `IntegratedGpu`; `NvOptimusEnablement = 0` + `AmdPowerXpressRequestHighPerformance = 0` exported)

## Tests (`cargo test -p y-storage` post-README: 65 / 65 passed, 0 warnings; full workspace suite: 165 / 165 passed)
- **`y-core` (unchanged since `3c4a03d`)**: **84 / 84 passed**, **0 failed** (`147` cache zones, zero conflicts)
- **`y-platform-windows` (unchanged since `3c4a03d`)**: **16 / 16 passed**, **0 failed**
- **`y-storage` (`cargo test -p y-storage`, 0 warnings)**: **65 / 65 passed**, **0 failed**

## Perf (`--bench-perf`, 1275x900, 120 DPI, GPU `AMD Radeon(TM) Graphics` DX12, `scroll-white-band-fix`)
- **Idle 5s**: `0.0%` single-core CPU (`0` `WM_PAINT`)
- **Scroll collapsed 5s (`3381` frames)**: mean `1.430 ms`, p50 `1.378 ms`, worst `3.755 ms` (`9869` triangles/frame)
- **Scroll expanded 5s (`2996` frames)**: mean `1.614 ms`, p50 `1.497 ms`, worst `6.051 ms` (`9869` triangles/frame)
- **Resize drag 5s (`217` frames)**: mean `22.555 ms`, worst `27.678 ms` (`0.66 ms` GPU encode+present)

## Live Scan & Classification Delta (`--ephemeral --all-drives`, `catalog-merge-1`)
- **Standing Invariants (`302` apps, `55,757 ms`)**: `EA SPORTS™ FIFA 23` (`107,199,710,486 B`) / `Store: MSTeams` (`279,428,566 B`); `diff = 0 B` on all drives (`C:`, `D:`, `Y:`, `Z:`)
- **Totals**: `GREEN` `2,727,776,947 B` (`6` rows), `YELLOW` `13,281,291,266 B` (`11` rows)

## Next Queued Rounds
- Owner web UI step: publish GitHub Release `v1.0` (`https://github.com/wintangz/y-storage/releases/new?tag=v1.0`) attaching `target\release\y-storage.exe` and `specs/041-first-release/release-notes-v1.0.md`.

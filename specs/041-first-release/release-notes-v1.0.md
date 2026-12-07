## y-storage v1.0 — first public release

**See what your apps really occupy — and safely take some of it back.**

Windows shows you an app's install folder and calls it the size. The rest — AppData, ProgramData, package caches, toolchain homes in your profile — is invisible. y-storage measures all of it and reconciles every byte on the drive to an owner: an app, Windows & system, Your files, or openly Unattributed. Every attribution shows its basis; nothing is force-matched or silently dropped.

### Highlights
- **One true total per app**, expandable into every location it occupies, with per-app growth deltas between scans.
- **Cleanup page**: 147 authored cache zones classified GREEN (safe and worth deleting — the only bytes counted as reclaimable) or YELLOW (safe, but the owner rebuilds it — shader caches, browser caches, package caches — shown with its regrow warning and never counted as reclaimable).
- **Guarded deletion**: contents-only (folders themselves are kept), blocked while the owning app is running, confirmed per batch with an itemised list, and written to a persistent cleanup history that shows exactly which files were skipped when a clean is partial.
- **No-touch by design**: drivers, services, anti-cheat, runtimes and registry areas are display-only, forever.
- **GPU-rendered, politely**: egui + wgpu (DirectX 12) pinned to the integrated GPU — it will not wake your discrete GPU. Monochrome theme engine with colour presets and a custom base colour.

### Install
Download `y-storage.exe` below and run it. Portable — no installer. Windows 10/11, 64-bit.

The executable is not code-signed, so Windows SmartScreen may say "Windows protected your PC". Choose **More info -> Run anyway**. SHA-256 of the attached file: `B58BE93A64642FA2A61981B0BE9740B43A9260D4947FAD2FBBA9E4269E66A421`

### Privacy
No network calls, no telemetry. Scanning is on-demand only, and the app never walks your Windows folder.

MIT licensed.

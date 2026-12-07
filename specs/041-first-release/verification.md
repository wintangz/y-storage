# Verification 041 — `first-release` (`v1.0`)

**Scope:** Refresh `README.md` (fix stale v1 read-only / CPU-painter claims, add Cleanup page bullet, add Download & Install section, capture fresh `1020x720` Dark + Light screenshots at the existing `specs/002-y-storage-v1/` paths), audit dependencies & source for zero network/telemetry calls, build release `target/release/y-storage.exe`, tag `v1.0`, push `main` + `v1.0`, and prepare release notes & asset for GitHub Release creation.

---

## 1. README & Release Screenshots

- **`README.md` updates**:
  - Updated intro copy from "Strictly read-only" to read-only scanning/attribution plus guarded cache cleanup.
  - Replaced stale `"Strictly read-only v1: Zero delete/move/junction actions... pure-CPU egui + GDI DIB SoftwarePainter"` claim with guarded Cleanup deletion + `egui` + `wgpu` (DirectX 12) pinned to the integrated GPU.
  - Added the **Cleanup page** Features bullet (`147` authored `GREEN`/`YELLOW` cache zones, contents-only deletion, running-owner block, itemised confirmation modal, persistent cleanup history with skipped-path details).
  - Added **Download & Install** section pointing to GitHub Releases (`y-storage.exe`, portable, Windows 10/11 64-bit, unsigned SmartScreen `More info -> Run anyway` note).
- **Fresh Release Screenshots** (captured via `--render-screenshot --view main --theme {dark,light} --theme-preset blue --dpi 96 --all-drives-enabled` using the Round 040 4-drive scan):
  - `specs/002-y-storage-v1/screenshot-main-dark.png`: **`1020 x 720`**, `2,938,608 B` (`ExitCode = 0`)
  - `specs/002-y-storage-v1/screenshot-main-light.png`: **`1020 x 720`**, `2,938,608 B` (`ExitCode = 0`)

---

## 2. Pre-Publish Privacy Audit (No Network / No Telemetry)

- **Dependency Tree (`cargo tree --workspace`)**:
  - `y-core`: `serde`, `serde_json`, `toml`
  - `y-platform-windows`: `serde`, `serde_json`, `windows-sys` (Win32 filesystem, registry, GDI, Process/Toolhelp, Shell, WindowsAndMessaging only — zero networking features such as `WinHttp`/`WinInet`/`Winsock`)
  - `y-storage`: `egui`, `egui-wgpu`, `wgpu`, `pollster`, `raw-window-handle`, `serde`, `serde_json`, `windows-sys`
  - `cargo tree -i tokio` outputs nothing (no async runtime or HTTP stack compiled in).
- **Source Grep (`crates/` and `apps/`)**:
  - Zero occurrences of `reqwest`, `ureq`, `hyper`, `TcpStream`, `UdpSocket`, `WinHttp`, or `InternetOpen`.
  - The sole `https://` string is `https://www.google.com/search?q=` inside `open_external_search_url` (`apps/y-storage/src/win32_host.rs:2590`), which only invokes `ShellExecuteW("open", url)` when the user explicitly clicks **Search** on an unattributed folder.
  - Verified: **`y-storage.exe` makes zero network calls and sends zero telemetry.**

---

## 3. Tests, Release Build, & Smoke Verification

- **Tests (`cargo test -p y-storage` after README/screenshot commit `33ca223`, 0 warnings)**: **65 / 65 passed**, **0 failed** (`y-core`: `84 / 84` and `y-platform-windows`: `16 / 16` unchanged since `3c4a03d`).
- **Release Binary (`cargo build --release --bin y-storage`, 0 warnings)**:
  - Path: `target\release\y-storage.exe` (`11,659,776 B`, `11.12 MiB` / `11.66 MB`)
  - **SHA-256**: `B58BE93A64642FA2A61981B0BE9740B43A9260D4947FAD2FBBA9E4269E66A421`
  - Deployed copy at `Y:\Apps\y-storage\y-storage.exe`: matching SHA-256 `B58BE93A64642FA2A61981B0BE9740B43A9260D4947FAD2FBBA9E4269E66A421`.
  - **GUI Smoke Test**: `Y:\Apps\y-storage\y-storage.exe --smoke-gui-ms 500` -> `ExitCode = 0` (`AMD Radeon(TM) Graphics (Dx12, IntegratedGpu)`).

---

## 4. Tag & GitHub Release Status (`v1.0`)

- **GitHub CLI (`gh`)**: Not installed (`Get-Command gh` absent; `C:\Program Files\GitHub CLI\gh.exe` absent). Per round instructions, `gh` was **not** installed.
- **Git Tag**: Annotated tag `v1.0` created at final `HEAD` and pushed to `origin` (`refs/tags/v1.0`).
- **Prepared Release Notes**: `specs/041-first-release/release-notes-v1.0.md` (verbatim release notes with SHA-256 `B58BE93A64642FA2A61981B0BE9740B43A9260D4947FAD2FBBA9E4269E66A421` inserted).
- **Manual Final Step (GitHub Web UI)**: Because `gh` CLI is not installed, publish the GitHub Release in the web UI at:
  - Create Release URL: `https://github.com/wintangz/y-storage/releases/new?tag=v1.0`
  - Expected Release URL once published: `https://github.com/wintangz/y-storage/releases/tag/v1.0`
  - Attach `target\release\y-storage.exe` (`11,659,776 B`, SHA-256 `B58BE93A64642FA2A61981B0BE9740B43A9260D4947FAD2FBBA9E4269E66A421`) and paste `specs/041-first-release/release-notes-v1.0.md`.

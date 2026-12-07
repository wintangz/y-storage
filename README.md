# y-storage

A fast Windows desktop utility with read-only scanning/attribution and guarded cache cleanup that discovers the **true total storage footprint** of every installed application across install directories, `AppData\Local`, `AppData\Roaming`, `AppData\LocalLow`, `ProgramData`, `Package Cache`, Store `Packages`/`WindowsApps`, and user-profile toolchain homes (`.cargo`, `.rustup`, `.vscode`, `.ollama`).

| Dark Mode | Light Mode |
| :---: | :---: |
| ![y-storage dark mode](specs/002-y-storage-v1/screenshot-main-dark.png) | ![y-storage light mode](specs/002-y-storage-v1/screenshot-main-light.png) |

## Features (`app-discovery`, `drive-scanner`, `attribution-zones`, `scan-history`, `storage-ui`)

- **One total per app, expandable breakdown**: Combines scattered folders per app and expands into each location with its zone tag (`BODY`, `GREEN`, `RED`, `RED · Roaming config`, `ProgramData · Machine-shared`), attribution basis (`install location`, `exact name match`, `token match`, `publisher match`, `package name`), and `NO-TOUCH` protection badges (`Driver`, `Service`, `Anti-Cheat`, `Runtime`, `Registry`).
- **Every GB has an owner**: Reconciles enabled drives down to the exact byte across **Apps**, **Windows & system** (direct `pagefile.sys`/`hiberfil.sys`/`swapfile.sys` + remainder estimate), **Your files** (personal shell folders — unzoned, unattributed, read-only), and **Unattributed**.
- **Low-I/O on-demand scanning**: Never walks `Windows` or `WinSxS`; skips junctions/symlinks; scans on demand at `THREAD_MODE_BACKGROUND_BEGIN`; caches folder sizes and scan history locally (`%LOCALAPPDATA%\y-storage\`) to surface per-app growth deltas (`+X MB`, `-X MB`, `NEW`, `0 B`).
- **Cleanup page**: 147 authored `GREEN`/`YELLOW` cache zones, contents-only deletion (folders themselves stay), running-owner block, itemised confirmation modal, and persistent cleanup history including skipped-path details.
- **Read-only scanning, guarded cleanup, GPU-rendered**: Scanning and attribution are read-only — the only write action in the app is the guarded Cleanup deletion of classified cache locations. Single standalone portable executable (`y-storage.exe`) rendered with `egui` + `wgpu` (DirectX 12) pinned to the integrated GPU.

## Download & Install

Download `y-storage.exe` from the [GitHub Releases](https://github.com/wintangz/y-storage/releases) page and run it — portable, no installer (Windows 10/11, 64-bit).

The executable is not code-signed, so Windows SmartScreen may show `"Windows protected your PC"` — choose **More info -> Run anyway**.

## Build from Source

```powershell
cargo test --workspace
cargo build --release --workspace
```

The standalone executable is written to `target\release\y-storage.exe`.

## License

`y-storage` is licensed under the [MIT License](LICENSE). Third-party Rust crate licenses are listed in [THIRD-PARTY-LICENSES.md](THIRD-PARTY-LICENSES.md).

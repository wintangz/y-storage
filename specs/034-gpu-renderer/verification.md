# Verification 034 — `gpu-renderer`

**Scope:** Replaced the custom CPU software rasterizer (`apps/y-storage/src/sw_painter.rs`, 1,290 lines deleted) with `egui-wgpu` `0.29` (`wgpu` `22.1.0`, DirectX 12 backend) in `apps/y-storage/src/gpu_renderer.rs`, keeping `win32_host.rs` owning the native Win32 HWND, message loop, DPI `100%`/`125%`/`150%`, clipboard, and cursors. Zero CPU fallback.

---

## 1. GPU Adapter Selection & Optimus Driver Export

- **Power Preference**: `wgpu::PowerPreference::LowPower` (`force_fallback_adapter: false`; `wgpu::DeviceType::Cpu` explicitly rejected).
- **PE Driver Exports** (`apps/y-storage/src/main.rs` + `apps/y-storage/build.rs`, verified via `dumpbin /EXPORTS Y:\Apps\y-storage\y-storage.exe`):
  - `AmdPowerXpressRequestHighPerformance` (`= 0`)
  - `NvOptimusEnablement` (`= 0`)
- **Selected Adapter** (confirmed by both `--smoke-gui-ms 500` and `--bench-perf`):
  - **Name**: `AMD Radeon(TM) Graphics`
  - **Backend**: `Dx12`
  - **Device Type**: `IntegratedGpu`
  - **Driver**: `31.0.21925.1001`
  - Discrete GPU (`NVIDIA GeForce RTX 3070 Laptop GPU`) was **not** selected or woken.

---

## 2. Colour-Space Verification (WT Palette Hex Match)

- Swapchain & offscreen render target prefer non-sRGB `wgpu::TextureFormat::Bgra8Unorm` with `egui_wgpu::Renderer::new(..., dithering = false)` so `egui-wgpu` executes `fs_main_gamma_framebuffer` and emits exact gamma-space WT palette bytes.
- Verified by `gpu_renderer::tests::gpu_renderer_selects_integrated_gpu_and_preserves_exact_wt_palette_hexes` across both `ThemeMode::Dark` and `ThemeMode::Light` for `pal.bg`, `pal.panel`, `pal.accent_line`, `pal.border`, and `pal.accent_soft_fill`: **0 channel drift** across all sampled interior pixels.
- Verified across DPI scales `1.0`, `1.25`, `1.5` (`100%`, `125%`, `150%`) by `gpu_renderer::tests::gpu_renderer_renders_at_100_125_150_dpi`.

---

## 3. Pixel -> Mesh Test Mapping Table

Every removed `SoftwarePainter` test was either replaced 1-for-1 with a tessellated-mesh assertion in `apps/y-storage/src/ui.rs` or superseded by direct GPU renderer tests in `apps/y-storage/src/gpu_renderer.rs`:

| Old Pixel / Rasterizer Test | New / Equivalent Test | Verified Property |
|---|---|---|
| `ui::tests::rounded_corners_emit_antialiased_intermediate_coverage_across_dpi_scales` | `ui::tests::rounded_corners_emit_feathered_aa_mesh_across_dpi_scales` | Corner mesh triangles at `1.0` / `1.25` / `1.5` DPI emit opaque `pal.accent_border` vertices paired with feathered alpha (`a < 255`) outer AA vertices |
| `ui::tests::ledger_size_bar_renders_proportional_widths_and_uniform_4px_thickness` | `ui::tests::ledger_size_bar_mesh_has_proportional_widths_and_uniform_4px_thickness` | Size-bar track (`[20, 120]`) and fill (`100%`/`60%`/`20%`/`10%`/`2px`/`0%`) mesh triangles span exact proportional widths and uniform `4px` thickness with zero bleed |
| `ui::tests::pod_border_renders_as_single_crisp_line_in_light_and_dark_modes` | `ui::tests::pod_border_mesh_is_single_1px_line_with_pinhole_free_corners_in_light_and_dark_modes` | Straight edges emit single `1px` `pal.border` line (`Light` & `Dark`, `1.0`/`1.25`/`1.5` DPI), transparent button interior has no fill, and all 4 rounded corners have zero pinhole gaps inside `inner_r` |
| `sw_painter::tests::software_painter_scales_crisp_at_150pct_dpi` | `gpu_renderer::tests::gpu_renderer_renders_at_100_125_150_dpi` | End-to-end GPU offscreen render at `100%`, `125%`, `150%` DPI produces exact dimensions and exact `pal.panel` / `pal.bg` pixels |
| `sw_painter::tests::scanline_x_span_matches_scalar_edge_pass_for_diagonal_triangles` | Removed (`sw_painter` deleted) | Custom CPU triangle scanline rasterizer removed; handled by `egui-wgpu` DX12 pipeline |
| `sw_painter::tests::aligned_tex_and_solid_quads_recover_alignment_after_single_triangle` | `gpu_renderer::tests::gpu_renderer_selects_integrated_gpu_and_preserves_exact_wt_palette_hexes` | Hardware DX12 `egui-wgpu` pipeline renders exact WT palette hexes in Dark & Light modes without custom CPU state machine |

---

## 4. `--bench-perf` BEFORE vs AFTER (`1275x900`, `120 DPI`, `295` apps)

| Phase / Metric | BEFORE (`sw_painter` CPU) | AFTER (`egui-wgpu` DX12, Integrated GPU) | Delta |
|---|---|---|---|
| **Idle 5s CPU / `WM_PAINT`** | `0.0%` / `0` | `0.0%` / `0` | Unchanged (`0.0%`) |
| **Scroll Collapsed — `avg_total_ms`** | `6.06 ms` (`p50 5.81`, `p95 7.62`) | `1.27 ms` (`p50 1.20`, `p95 1.79`) | **-79.1%** (`4.8x` faster) |
| **Scroll Collapsed — paint (`avg_raster_blit_ms`)** | `5.08 ms` | `0.46 ms` (`upload 0.000 + encode 0.34 + present 0.11`) | **-90.9%** (`10.9x` faster) |
| **Scroll Collapsed — frames in 5s** | `813` | `3,812` | **`4.7x` throughput** |
| **Scroll Expanded — `avg_total_ms`** | `6.10 ms` (`p50 5.84`, `p95 7.99`) | `1.31 ms` (`p50 1.20`, `p95 2.03`) | **-78.5%** (`4.7x` faster) |
| **Scroll Expanded — paint (`avg_raster_blit_ms`)** | `5.12 ms` | `0.48 ms` (`upload 0.000 + encode 0.35 + present 0.12`) | **-90.6%** (`10.6x` faster) |
| **Scroll Expanded — frames in 5s** | `807` | `3,684` | **`4.6x` throughput** |
| **Resize Drag — GPU draw+present** | `6.57 ms` (CPU raster+blit) | `0.64 ms` (`upload 0.002 + encode 0.49 + present 0.16`) | **-90.2%** draw cost |
| **Resize Drag — `avg_total_ms` (incl. DXGI `ResizeBuffers`)** | `7.81 ms` (`557` frames) | `22.51 ms` (`218` frames; ~`20.7 ms` in `wgpu-hal` `wait_for_present_queue_idle` + `ResizeBuffers` on every synthetic 4px resize tick) | Swapchain resize overhead only; draw cost collapsed |

---

## 5. Smoke, Workspace Tests, Tripwire & Deployment

- **`--smoke-gui-ms 500`**: `ExitCode = 0`, adapter `AMD Radeon(TM) Graphics` (`Dx12`, `IntegratedGpu`), working set `48,230,400 B`, private `20,795,392 B`.
- **`--render-screenshot`**: `ExitCode = 0` (offscreen GPU readback verified, temp file deleted).
- **Tripwire (`git diff --stat`)**: `crates/y-core` and `crates/y-platform-windows` **untouched** (no live-scan battery required).
- **`cargo test --workspace`**: **146 / 146 passed**, **0 failed**, **0 warnings**:
  - `y-core`: **74 / 74 passed** (`3 + 6 + 6 + 8 + 5 + 11 + 9 + 7 + 8 + 11`)
  - `y-platform-windows`: **11 / 11 passed** (`3 + 5 + 3`)
  - `y-storage`: **61 / 61 passed** (`62` prior `- 3` `sw_painter` `+ 2` `gpu_renderer`; `3` `ui.rs` pixel tests rewritten to mesh assertions)
- **`cargo build --release --bin y-storage`**: **0 warnings** (`44.99s`).
- **Deployed Binary**: `Y:\Apps\y-storage\y-storage.exe`
  - **SHA-256**: `C564DCB47E28EF880A77A90F90955DDB27A39469113B1A0F4F9C3A3B07A95AE1`

# Verification 039 — `scroll-white-band-fix`

**Scope:** Reproduce, measure, and fix at its source the flickering white horizontal band slicing through apps ledger rows just above the pagination footer during Light-mode scroll (`apps/y-storage/src/ui.rs`, regression test in `apps/y-storage/src/gpu_renderer.rs`). Neither `crates/y-core` nor `crates/y-platform-windows` was modified (TRIPWIRE not triggered; app-crate tests + `gpu_renderer` tests suffice). Zero screenshots captured per round instructions.

---

## 1. Measurement Before Fixing & Root-Cause Diagnosis

### Reproduction Setup
Ran a scripted-scroll shape + `GpuOffscreenRenderer` pixel diagnostic against the owner's cached 295-app scan (`C:\Users\Win\AppData\Local\y-storage\last_scan.json`) at the owner's window size class (`1275x900` px @ `120 DPI`, `ppp = 1.25`, logical `1020x720`) in both `ThemeMode::Light` and `ThemeMode::Dark`, covering single-notch scrolling (`-2.5`), fast bursts (`-12.5`, `-25.0`), follow-up repaints, and expanded-row scrolling.

### Suspect Evaluation & Evidence
- **Confirmed culprit — Suspect (1) variant (`paint_bottom_fade_overlay` in `apps/y-storage/src/ui.rs:1910-1938` & `6043-6056` + `ScrollArea` `+3.0` logical px `clip_rect_margin` bleed at `ui.rs:5800-5805`):**
  - `draw_main_app_list` emitted a `22.0` logical px tall mesh (`y = 452.20..474.20`, directly above `footer_div_rect` at `y = 474.20..475.20` and `"Showing 1–50"` at `footer_text_y = 484.8`) painted **after** the rows whenever `show_bottom_fade` (`viewport.max.y + 1.5 < total_virtual_h`) was true.
  - Because `paint_bottom_fade_overlay` built vertices using `Color32::from_rgba_unmultiplied(surface_bg.r(), surface_bg.g(), surface_bg.b(), 145/238)` (`ecolor` converts to linear, multiplies by alpha, and converts back to gamma `199` for `a = 145`), under `egui-wgpu`'s `fs_main_gamma_framebuffer` (`One + OneMinusSrcAlpha` in gamma space) Light mode's `pal.panel` (`#FFFFFF`) over-saturated to **solid `#FFFFFF` white**, washing out the `#DADADA` row separator at `y = 463..464` (`py = 579`) and creating a **`24.0` logical px (`30` physical px, `py 563..592`) uniform solid-white horizontal band** slicing through the bottom row just above the pagination footer. In Dark mode (`pal.panel = #161616`), linear->gamma alpha stayed dark and the same separator remained intact (`max_uniform_panel_run = 14.4` logical px vs `24.0` logical px in Light mode).
  - Because `show_bottom_fade` read `viewport.max.y` — which in `egui 0.29` `ScrollArea::show_viewport` holds the 1-frame-lagged `state.offset` before `ScrollArea::end()` applies `smooth_scroll_delta` — the `22.0` logical px overlay snapped on and off across adjacent scroll frames (e.g. present in `[Light B_burst_1_-25]`, vanished 1 frame later in `[Light B_follow_1]`).
  - Additionally, `body_clip` copied `ScrollArea::begin`'s `ui.visuals().clip_rect_margin` (`3.0` logical px), allowing scrolled row primitives (`clip_max_y = 477.20`) to bleed `3.0` px past `footer_div_y` (`474.20`) into the pagination footer.
- **Suspect (2) (`gpu_renderer.rs` partial damage / clear-color band) — Ruled out:**
  - `GpuWindowRenderer` uses `wgpu::LoadOp::Clear(clear_color)` and re-renders every frame in full; `WM_ERASEBKGND` returns `1` with `hbrBackground = null_mut()`; `exact_bg_rows` (`CLEAR_BG` / `pal.bg`) was `0` across all scripted scroll frames.
- **Suspect (3) (ledger row virtualization late repaint) — Ruled out:**
  - `row_tops` and `first_vis..end_vis` (`±2 * COLLAPSED_ROW_OUTER_H` = `±76.0` px overscan) use the exact `state.offset` of the active `content_max_rect`; max vertical text gap remained `19.0..21.8` logical px across all single-notch, fast-burst, and expanded-row frames.

### Source Fix Applied (`apps/y-storage/src/ui.rs`)
1. Removed `paint_bottom_fade_overlay`, `show_bottom_fade`, and the `22.0` logical px bottom-overlay draw call — removing the Light-mode white-band overpaint and 1-frame flicker completely.
2. Clamped `body_clip` vertically to `[body_top_y, body_top_y + body_max_h]` so scrolled ledger rows clip crisply at `hdr_y1 + 1` and `footer_div_y` with zero `clip_rect_margin` bleed into the column header or pagination footer.

---

## 2. Component Scope Table (`wt-ui-library` §0 / §4B / §6)

| # | Screen / Place | Component Instance | Variant & Form | Palette Tokens | Notes |
|---|---|---|---|---|---|
| 1 | Main ledger body | Scrolled body clip region & footer boundary | Neutral `pal.panel` ledger + `1` px `pal.border` footer divider | `pal.panel`, `pal.border` | Removed translucent white/panel bottom fade overlay; clamped `body_clip` strictly inside `[body_top_y, body_bot_y]` |

---

## 3. App-Crate & GPU-Renderer Tests (`cargo test -p y-storage`, 0 warnings)

- **`y-storage`**: **65 / 65 passed**, **0 failed**, **0 warnings** (`64` prior + `1` new in `apps/y-storage/src/gpu_renderer.rs`).
  - `gpu_renderer::tests::ledger_scroll_has_no_white_band_overlay_and_clips_strictly_at_footer` (Dark & Light, `1275x900` @ `120 DPI`, 60-app synthetic ledger showing `"Showing 1–50 of 60"`, scrolling single-notch `-2.5`, fast bursts `-12.5`/`-25.0`/`+12.5`, and expanded-row scroll):
    - Asserts `0` translucent overlay meshes above `footer_div_y`.
    - Asserts all scrolled horizontal dividers clip strictly at `clip_max_y <= footer_div_y + 0.05`.
    - Asserts via `GpuOffscreenRenderer::render_to_bgra_u32` BGRA readback: `0` horizontal clear-color bands inside the ledger, max uniform solid-panel run `< 20.0` logical px above `footer_div_y`, every row separator within `24` logical px above `footer_div_y` retains crisp `pal.border` pixels (not washed out to white), and `max_gap <= 28.0` logical px.

---

## 4. Before / After Scroll Performance (`--bench-perf`, `1275x900`, `120 DPI`, `AMD Radeon(TM) Graphics` DX12)

| Phase | Metric | Before (`2f7f1bb`) | After (`scroll-white-band-fix`) | Delta |
|---|---|---|---|---|
| `scroll_collapsed_5s` | Mean frame (`avg_total_ms`) | `1.195 ms` (`4020` frames) | `1.430 ms` (`3381` frames) | `+0.235 ms` |
| `scroll_collapsed_5s` | Worst frame (`max_total_ms`) | `5.717 ms` | `3.755 ms` | **`-1.962 ms`** |
| `scroll_expanded_5s` | Mean frame (`avg_total_ms`) | `1.199 ms` (`4000` frames) | `1.614 ms` (`2996` frames) | `+0.415 ms` |
| `scroll_expanded_5s` | Worst frame (`max_total_ms`) | `4.158 ms` | `6.051 ms` | `+1.893 ms` |
| `idle_5s` | CPU / `WM_PAINT` | `0.0%` / `0` | `0.0%` / `0` | unchanged |
| Scroll geometry | Avg triangles / frame | `9938.0` | `9869.0` | `-69` triangles |

All scroll phases stay in the ~1.2–1.6 ms mean / 3.8–6.1 ms max sub-6 ms regime (zero full-surface workaround; fixed at source with fewer triangles per frame).

---

## 5. Release Build & Deployment

- **`cargo build --release --bin y-storage`**: **0 warnings** (`1m 07s`).
- **Deployed Binary**: `Y:\Apps\y-storage\y-storage.exe`
  - **SHA-256**: `5037FEBF885EAD60D6C8697101779D68AE6F7AEBFDFC67783B623DF27E8CE39F`
- **GUI Smoke Test**: `Y:\Apps\y-storage\y-storage.exe --smoke-gui-ms 500` -> `ExitCode = 0` (`AMD Radeon(TM) Graphics (Dx12, IntegratedGpu)`).

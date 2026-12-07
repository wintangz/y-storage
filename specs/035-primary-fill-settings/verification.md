# Verification 035 — `primary-fill-settings`

**Scope:** UI-only delta in `apps/y-storage/src/{theme.rs,ui.rs}` — **zero** edits to `crates/y-core` or `crates/y-platform-windows` (no screenshots captured per round instructions).

---

## 1. Component Scope Table (`wt-ui-library` §0 / §6)

| # | Screen / Place | Component Instance | Variant & Form | Palette Tokens | Notes |
|---|---|---|---|---|---|
| 1 | Masthead toolbar | `Rescan` / `Rescan needed` button | Active theme monochrome · `PrimaryFilled` (solid filled) | Rest `accent_fill` + `on_accent`; Hover `accent_fill_hover` + `on_accent`; Pressed `accent_fill_active` + `on_accent`; Disabled `widget` / `border` / `muted` | Replaces `PrimaryOutline` on masthead Rescan only; `Settings` stays `SecondaryOutline` |
| 2 | Drive summary pods | Per-drive `Rescan` button | Active theme monochrome · `PrimaryFilled` (solid filled) | Same `PrimaryFilled` ladder as #1 | Compact `6px` horizontal padding preserved |
| 3 | Shared confirmation modal | Non-destructive confirm button (`RescanAll` / `RescanDrive`) | Active theme monochrome · `PrimaryFilled` (solid filled) | Same `PrimaryFilled` ladder via shared `draw_z_button` | `draw_confirmation_modal` renders confirm via `draw_z_button`; non-destructive confirms matched to `PrimaryFilled`, destructive confirms remain `DangerOutline` |
| 4 | Settings -> Rulebook header | Rulebook reset button + dialog | Neutral `SecondaryOutline` (rest) / `DangerOutline` (modal confirm) | Label `"Reset rulebook"`; modal `"Reset rulebook?"` / `"Reset rulebook"` | Renamed from `"Reset defaults"` to remove confusion with global `"Reset to defaults"` |
| 5 | Settings tab row | Global reset button | Neutral `SecondaryOutline` | Label `"Reset to defaults"` (byte-identical) | Untouched across all 3 Settings tabs |
| 6 | Settings -> Rulebook -> `Windows defaults` | Built-in locked path chips (`Windows`, `Program Files`, `Program Files (x86)`, `ProgramData`, `Users`) | Neutral surface + neutral solid `1px` border + theme lock glyph | `fill = pal.panel_alt`, `border = pal.border`, `lock_color = pal.accent_line`, `text = pal.text` | Non-clickable (`Sense::hover`), zero `Remove` affordances, hover tooltip shows full resolved path, order unchanged |

---

## 2. `PrimaryFilled` Contrast & Theme Engine Verification

- `ThemeLadder::generate` normalises the `deep` rung (`>= 5.3:1` against Light `#FFFFFF`/`#F8F8F8`, with curated Blue `#0073B2` and Pink `#C2187E`), generating:
  - `accent_fill` (`ladder.deep`)
  - `accent_fill_hover` (Dark: `lighter_within_contrast(ladder.deep, ladder.accent_dark, #FFFFFF, 0.16, 4.55)`; Light: `lerp_color(ladder.deep, #0A0A0A, 0.14)`)
  - `accent_fill_active` (Dark: `lerp_color(ladder.deep, #0A0A0A, 0.20)`; Light: `lerp_color(ladder.deep, #0A0A0A, 0.26)`)
  - `on_accent` (`#FFFFFF`)
- Verified across all 7 presets (`Blue`, `Pink`, `Purple`, `Green`, `Orange`, `Yellow`, `Red`) and 9 extreme custom RGB inputs in both `Dark` and `Light` modes (`theme::tests::custom_extremes_normalise_for_wcag_contrast_in_both_modes`): every rest/hover/active state clears `contrast_ratio >= 4.5:1` with `on_accent`, and hover/active states are distinct from rest within the same hue family.

---

## 3. Acceptance Tests, Tripwire & Deployment

- **`cargo test -p y-storage` (0 warnings)**: **62 / 62 passed**, **0 failed**:
  - `ui::tests::button_hierarchy_reserves_accent_for_primary_active_and_hover`: asserts `ButtonVariant::PrimaryFilled` rest/hover/pressed/disabled colour mapping and `contrast_ratio >= 4.5:1` across presets and modes.
  - `ui::tests::masthead_and_pod_rescan_buttons_render_primary_filled_with_on_accent_ink`: renders Main view in `Dark` & `Light` and asserts masthead + drive pod `"Rescan"` buttons render `pal.accent_fill` + `pal.on_accent` while `"Settings"` remains `SecondaryOutline` (`pal.text`, no `pal.accent_fill`).
  - `ui::tests::confirmation_modal_gates_remove_rescan_and_global_reset`: asserts `"Reset rulebook"` on Rulebook section, absence of `"Reset defaults"`, byte-identical `"Reset to defaults"` across all 3 tabs, and updated `PendingConfirmation::ResetRulebookDefaults` title/body/confirm label.
  - `ui::tests::settings_rulebook_windows_defaults_group_renders_without_remove_affordances`: asserts in `Dark` & `Light` that Windows-defaults chip frames (`Shape::Mesh`) use pure neutral `pal.panel_alt` + `pal.border` (zero `accent_soft_fill` / `accent_border` / `accent_line`), lock glyphs (`Shape::Rect`) use `pal.accent_line`, and zero `"Remove"` buttons appear.
- **Tripwire (`git diff --stat`)**: Only `apps/y-storage/src/theme.rs` and `apps/y-storage/src/ui.rs` modified (`crates/y-core` and `crates/y-platform-windows` untouched).
- **`cargo build --release --bin y-storage`**: **0 warnings** (`57.89s`).
- **Deployed Binary**: `Y:\Apps\y-storage\y-storage.exe`
  - **SHA-256**: `09A965F97DE4841B0FD2BAEBFE412AD1B29A97D2961C7D6B70E9C12F0A916222`
- **GUI Smoke Test**: `Y:\Apps\y-storage\y-storage.exe --smoke-gui-ms 500` -> `ExitCode = 0`.

# Volt Redesign Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the settings window with the animated "Volt" app and replace the fixed-slot crosshair model with layers, so Rusticle ships 100–150 recolourable presets (glow, scope rings, arrows, chevrons…) without breaking anyone's config.

**Architecture:** `core` gets a layer-based `Profile`, a renderer for the new shapes plus glow, a frozen copy of the v1 model and renderer (for migration and as a pixel-equality oracle), a preset library, and pure "look"/"picker" rules. `app` gets a rebuilt egui settings app (theme → widgets → pages) that only draws and feeds `core`; the overlay only changes where it reads `profile.image`.

**Tech Stack:** Rust 2024, tiny-skia 0.12, serde + toml, postcard/miniz_oxide/base64 (share codes), eframe/egui 0.38 (glow backend), windows 0.101. No new crates.

**Spec:** `docs/superpowers/specs/2026-12-18-volt-redesign-design.md`

## Global Constraints

- PLAN.md §3 safety rules are untouchable (no game handle/memory, no injection or graphics hooks, no input sending/blocking, no screen reads, no game files).
- `unsafe` only in `crates/app/src/overlay/*`, each block with `// SAFETY:`; no `unwrap()`/`expect()` on runtime paths; `anyhow` in app, `thiserror` in core.
- Crates: only PLAN.md §5. Nothing new.
- Overlay: < 10 MB private memory, 0 ms CPU over 10 s idle, no render loop. Exe < 5 MB (today 4.87 MB).
- Volt tokens: bg `#0B0B0E`, panel `#111114`, tile `#17171C`, hover `#1F1F26`, line `#2A2A33`, text `#F2F2F5`, muted `#9C9CA8`, accent `#C8FF3D`, on-accent `#1A2400`.
- Fonts: Lilita One (OFL, subset, embedded) for headings/buttons/chips; Segoe UI from `C:\Windows\Fonts\segoeui.ttf` for body, egui default as fallback. Never read Fortnite files.
- Motion: tile hover lift 3 px + accent border/glow + art ×1.1 in ~180 ms; side panel slides in 220 ms; pages cross-fade 150 ms; switches slide with overshoot. All snap to the end state when Windows "Animation effects" is off.
- Config version 2; v1 files are migrated, and backed up first to `config.v1.bak.toml`. Share codes `RUS2-`; `RUS1-` still import.
- Every stage ends with `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo clippy --target x86_64-pc-windows-msvc --workspace --all-targets -- -D warnings` (from Linux) and `cargo test --workspace`, real output shown, PLAN.md boxes ticked, a manual checklist, and **a stop for the user's OK** (CLAUDE.md).

## Review Focus

1. **A real v1 config with odd values** (the user's own `config.toml`: hidden `__hidden__` slot, aim profile, 15 profiles, a disabled image with empty path) must migrate and render pixel-identical. → Task 2 test `migrates_users_real_config`.
2. **A crosshair with no visible layers** (all layers removed in the Designer) must render an empty 4×4 bitmap, not error, and the overlay must just show nothing. → Task 3 test `empty_profile_renders_blank`.
3. **Glow at the size limits** (8 layers, glow radius max, scale 4.0) must stay ≤ 2048 px, and the glow must add < 30 ms in release (the test measures glow on minus glow off). → Task 3 test `worst_case_glow_is_bounded`.
4. **Cancel after the app is closed mid-preview** must restore the previous crosshair, also when closing via the window's X. → Task 5 test `picker_close_restores` + Task 9 checklist.
5. **Deleting a Saved crosshair that a weapon slot or the aim dot uses** must be refused with the list of uses (today's `profile_uses`), not leave a dangling name. → Task 6 test `delete_saved_in_use_is_refused`.

---

## Stage A — core model, migration, share codes (spec step 1)

### Task 1: Freeze the v1 model and renderer as `legacy`

**Files:**
- Create: `crates/core/src/legacy/mod.rs`, `crates/core/src/legacy/model.rs`, `crates/core/src/legacy/render_v1.rs`
- Modify: `crates/core/src/lib.rs`

**Interfaces:**
- Produces: `legacy::model::{ProfileV1, CrossV1, DotV1, CircleV1, SquareV1, ImageV1, ConfigV1}` — byte-for-byte copies of today's `config::{Profile, Cross, Dot, Circle, Square, Image, Config}` (same serde attributes and defaults, `version` included); `legacy::render_v1::render_v1(p: &ProfileV1, scale: f32, image: Option<&RgbaImage>) -> Result<Rendered, RenderError>` — today's `render::render` moved verbatim (compiled only under `#[cfg(test)]`; it is the oracle).

- [x] **Step 1:** Copy the v1 structs and the current renderer into `legacy` unchanged (rename types with the `V1` suffix only). Mark `render_v1` `#[cfg(test)]`.
- [x] **Step 2: Test** `legacy::tests::v1_oracle_matches_current_renderer` — for all 12 presets in today's `presets::all()` at scales 1.0, 1.25, 2.0: `render_v1(&to_v1(p)) == render::render(p)` (bitmaps equal). This proves the copy before anything changes.
- [x] **Step 3:** Run `cargo test -p rusticle-core legacy` → PASS.
- [x] **Step 4:** Commit `core: freeze v1 profile model and renderer as legacy (migration oracle)`.

### Task 2: Layer model, config v2 and v1 migration

**Files:**
- Create: `crates/core/src/layers.rs`, `crates/core/src/legacy/migrate.rs`
- Modify: `crates/core/src/config.rs` (Profile, CONFIG_VERSION = 2, validation, `from_toml`), `crates/core/src/edit.rs`, `crates/core/src/switcher.rs` (only if it touches shape fields)
- Test: in-module tests; fixture `crates/core/tests/fixtures/user_v1.toml` (copy of the user's real config from the PC, 2026-12-18)

**Interfaces:**
- Produces (`layers.rs`):
  - `pub struct Layer { pub shape: Shape, pub color: Color, pub opacity: f32, pub outline: Outline, pub glow: Glow, pub rotation: Rotation }`
  - `pub enum Shape { Cross(CrossShape), Dot { radius: u32 }, Ring(RingShape), Square { size: u32, thickness: u32 }, Brackets { size: u32, length: u32, thickness: u32 }, Chevrons { distance: u32, size: u32, thickness: u32 }, Arrows { distance: u32, length: u32, width: u32 }, Image { path: String, scale: f32 } }` — serde `#[serde(tag = "kind", rename_all = "snake_case")]`, written as a `[profiles.layers.shape]` sub-table.
  - `pub struct CrossShape { pub length: u32, pub thickness: u32, pub gap: u32, pub arms: Arms, pub tip: Tip }`, `pub enum Tip { Flat, ArrowIn, ArrowOut }`
  - `pub struct RingShape { pub radius: u32, pub thickness: u32, pub segments: u8, pub segment_gap: u32 }` (segments 0 = full ring)
  - `pub struct Glow { pub enabled: bool, pub radius: u32, pub strength: f32 }` (default off, radius 4, strength 0.8)
  - `pub enum Rotation { None, Diagonal }` (Diagonal = 45°)
  - `pub const MAX_LAYERS: usize = 8;`
- Produces (`config.rs`): `Profile { name, offset, antialias, saved: bool, layers: Vec<Layer> }`; `Profile::image_layer(&self) -> Option<(&str, f32)>`; `pub const CONFIG_VERSION: u32 = 2`; `Config::from_toml(text) -> Result<Config, ConfigError>` still rejects invalid input; new `Config::load_any(text: &str) -> Result<LoadedConfig, ConfigError>` with `pub struct LoadedConfig { pub config: Config, pub migrated_from: Option<u32> }`.
- Produces (`legacy/migrate.rs`): `pub fn profile_from_v1(p: &ProfileV1) -> Profile` (layer order: image, square, circle, cross, dot — only enabled slots; v1 profiles get `saved = true`), `pub fn config_from_v1(c: ConfigV1) -> Config`.

- [x] **Step 1: Tests (fail first)**
  - `layers::tests::toml_round_trip_every_shape` — a profile with one layer of each `Shape` variant survives `to_toml` → `from_toml` unchanged.
  - `config::tests::v2_rejects_more_than_8_layers`, `…rejects_ring_segments_over_12`, `…rejects_glow_radius_over_24`.
  - `migrate::tests::migrates_users_real_config` — `Config::load_any(fixture)` gives `migrated_from == Some(1)`, 15 profiles, the same `default_profile`, bindings (incl. `__hidden__`), aim action and hotkeys, and each profile's layers are the v1 enabled slots in order image, square, circle, cross, dot.
  - `config::tests::load_any_v2_is_not_migrated` and `…version_3_is_rejected`.
- [x] **Step 2:** `cargo test -p rusticle-core` → the new tests FAIL (types missing).
- [x] **Step 3:** Implement the types and `load_any` (peek `version` with a tiny `#[derive(Deserialize)] struct Version { version: u32 }`; 1 → `ConfigV1` → `config_from_v1`; 2 → `Config`). Validation limits: layers ≤ 8, ring segments ≤ 12, glow radius ≤ 24, plus today's per-shape ranges. `render::render` keeps compiling by drawing only Dot/Cross/Ring/Square/Image layers the v1 way until Task 3 (no new shapes yet).
- [x] **Step 4:** `cargo test -p rusticle-core` → PASS. Commit `core: layer-based Profile, config v2, v1 migration`.

### Task 3: Renderer for layers, new shapes and glow

**Files:**
- Modify: `crates/core/src/render.rs` (rewrite on layers), Create: `crates/core/src/render/glow.rs` if `render.rs` exceeds ~600 lines (then `render/mod.rs`)
- Modify: `crates/core/examples/preset_gallery.rs`

**Interfaces:**
- Consumes: Task 2 types.
- Produces: unchanged `render::render(profile: &Profile, scale: f32, image: Option<&RgbaImage>) -> Result<Rendered, RenderError>`; `RenderError` gains nothing.
- Draw order (keeps v1 pixels): image layers → glows (blurred fill of each glowing layer, layer colour, ×strength) → all outlines in layer order → all fills in layer order. The odd-thickness half-pixel shift applies when the **first** cross layer's scaled thickness is odd (v1 rule).
- Glow: alpha mask of the layer's fill → 3-pass box blur with radius `round(glow.radius × scale)` → tinted; bitmap half-size grows by that radius.

- [x] **Step 1: Tests (fail first)**
  - `render::tests::empty_profile_renders_blank` — no layers → `Ok`, 4×4, all zero.
  - `…ring_segments_leave_gaps` — 4-segment ring: pixel at angle 0° on the radius is transparent, at 45° opaque (segments centred on diagonals).
  - `…diagonal_rotation_moves_arms` — Diagonal cross: pixel at (+r,0) clear, at (+r·0.707,+r·0.707) opaque.
  - `…arrow_tip_points_inward`, `…brackets_sit_in_corners`, `…chevrons_point_in`, `…arrows_are_filled_triangles` — one probe pixel inside and one outside each.
  - `…glow_off_adds_nothing` (same bitmap as without the `glow` field), `…glow_tints_outside_shape` (pixel 2 px outside a dot has alpha > 0 and the dot's hue).
  - `…worst_case_glow_is_bounded` — 8 glowing rings, radius 24, scale 4.0: `Ok`, side ≤ 2048; timing < 30 ms under `#[cfg_attr(debug_assertions, ignore)]`.
  - `migrate::tests::every_old_preset_renders_identically` — for each of today's 12 presets at 1.0/1.25/2.0: `render_v1(v1) == render(profile_from_v1(v1))`.
  - `migrate::tests::users_real_config_renders_identically` — every profile of the fixture: `render_v1 == render` at 1.0 and 1.5.
- [x] **Step 2:** Implement. Run `cargo test -p rusticle-core` → all PASS; `cargo test --release -p rusticle-core -- --ignored worst_case` → PASS.
- [x] **Step 3:** Commit `core: render layers, new shapes and glow`.

### Task 4: Share codes v2

**Files:** Modify `crates/core/src/sharecode.rs`

**Interfaces:**
- Produces: `encode(&Profile) -> Encoded` now emits `RUS2-` (wire v2 = a frozen copy of the layer model, image layers stripped and `image_omitted` set); `decode(code) -> Result<Profile, ShareCodeError>` accepts `RUS2-` and `RUS1-` (RUS1 → `ProfileV1` → `profile_from_v1`, `saved = false`). Same size limits as today.

- [x] **Step 1: Tests** — `round_trip_v2_every_shape`; `old_rus1_codes_still_import` (use 3 codes produced by today's `encode` on presets, pasted as string literals before changing the encoder); `image_layer_is_dropped_and_flagged`; existing `damaged`/`too_long`/zip-bomb tests keep passing.
- [x] **Step 2:** Implement; `cargo test -p rusticle-core sharecode` → PASS.
- [x] **Step 3:** Commit `core: share codes v2 (RUS2), RUS1 still imports`.

**Stage A checkpoint:** run the four Global Constraints commands; the old settings UI and overlay must still compile — adapt `crates/app` minimally (`profile.image` → `profile.image_layer()`; designer/simple pages may be stubbed to the layer list since they are replaced in Stage C). Manual check on the PC: start the overlay with the real config → `config.v1.bak.toml` appears, crosshair looks the same, weapon slots still switch. **Stop for the user's OK.**

## Stage B — presets and look rules (spec step 3)

### Task 5: Preset library, look rules and picker

**Files:**
- Modify: `crates/core/src/presets.rs` (rewrite)
- Create: `crates/core/src/look.rs`, `crates/core/src/picker.rs`
- Delete: `crates/core/src/simple.rs` after moving `Target` + `impl Config` slot methods into `crates/core/src/slots.rs` unchanged.

**Interfaces:**
- `presets`: `pub enum Category { Dot, Cross, Circle, TShape, Arrow, Glow }` (with `label()`), `pub struct Preset { pub id: &'static str, pub name: &'static str, pub category: Category, pub profile: Profile }`, `pub fn all() -> &'static [Preset]` (built once via `std::sync::OnceLock`), `pub fn by_id(id) -> Option<&'static Preset>`, `pub fn search(query: &str, category: Option<Category>) -> Vec<&'static Preset>` (case-insensitive on name and category label), `pub fn default_config() -> Config` (profiles: "My Crosshair" = `cross_dot` preset, plus `slots::AIM_PROFILE`; Fortnite rule disabled; no other profiles).
- `look`: `pub enum Size { Small, Medium, Big }` (factors 0.6 / 1.0 / 1.6), `pub const PALETTE: [(&str, Color); 8]` (today's values), `pub struct Look { pub preset: &'static str, pub color: Option<Color>, pub size: Size, pub glow: bool, pub outline: bool }`, `pub fn build(look: &Look) -> Option<Profile>` (`color: None` keeps the preset's own colours; `glow: false` disables every layer's glow, `true` enables it with the layer's own radius or the default), `pub fn detect(p: &Profile, hint: Option<&Look>) -> Option<Look>`.
- `picker`: `pub struct Picker { original: Profile, target: slots::Target }` with `Picker::start(config: &Config, target: Target) -> Picker`, `preview(&self, config: &mut Config, look: &Look)`, `commit(self, config: &mut Config)`, `cancel(self, config: &mut Config)` (restores `original` and the target's pointer).
- Preset recipe rules: ≥ 100 presets, each `Category` ≥ 10, ids `snake_case` unique, names unique, must include `locked_chevron` ("Locked Chevron": red `Arrows` + cyan `Chevrons`) and today's 12 looks under their old ids.

- [x] **Step 1: Tests (fail first)** — `presets::tests::{at_least_100, every_category_has_10, ids_and_names_unique, locked_chevron_exists, old_ids_still_exist, every_preset_renders_at_1_and_2, every_preset_fits_256px_at_1x, search_is_case_insensitive}`; `look::tests::{build_then_detect_round_trips_every_preset_and_size, color_none_keeps_multicolour, glow_toggle_off_clears_all_glow, sizes_never_reach_zero}`; `picker::tests::{preview_changes_active_profile, cancel_restores_exact_original, picker_close_restores (= cancel), commit_keeps_preview, slot_target_points_binding}`; `slots::tests` = today's `simple` slot tests, moved.
- [x] **Step 2:** Implement; regenerate `docs/presets/` with `cargo run -p rusticle-core --example preset_gallery -- docs/presets` (gallery shows one image per category grid).
- [x] **Step 3:** `cargo test -p rusticle-core` → PASS. Commit `core: 100+ layer presets, look rules, picker`.

### Task 6: Saved crosshairs

**Files:** Modify `crates/core/src/edit.rs`

**Interfaces:** `Config::save_current(&mut self, look_name: &str) -> usize` (adds a copy of the active profile with `saved = true`, unique name via `unique_profile_name`), `Config::saved(&self) -> impl Iterator<Item = &Profile>`, `Config::delete_saved(&mut self, index: usize) -> Result<(), EditError>` (uses today's `profile_uses`).

- [x] **Step 1: Tests** — `saving_twice_gets_unique_names`, `saved_lists_only_saved`, `delete_saved_in_use_is_refused` (error lists "Slot 1"), `active_profile_is_never_deleted`.
- [x] **Step 2:** Implement; tests PASS; commit `core: saved crosshairs`.

**Stage B checkpoint:** four commands; gallery images reviewed by the user. **Stop for the user's OK.**

## Stage C — the Volt app (spec steps 4–6)

Old files removed at the end of Task 9: `settings/{simple,designer,profiles,general,games,preview}.rs`. Kept and restyled: `settings/checker.rs` (Fullscreen Checker UI), `settings/keybind.rs` (key capture), `settings/debug_shots.rs` (page list updated).

### Task 7: Theme, fonts, motion and reduced-motion flag

**Files:**
- Rewrite: `crates/app/src/settings/theme.rs`
- Create: `crates/app/src/settings/motion.rs`, `crates/app/assets/fonts/LilitaOne-Subset.ttf`, `crates/app/assets/fonts/OFL.txt`, `THIRD-PARTY-NOTICES.txt`, `crates/app/src/overlay/sysparams.rs`
- Modify: `packaging/build.ps1` and `packaging/wix/main.wxs` (ship `THIRD-PARTY-NOTICES.txt`), `crates/app/src/overlay/mod.rs` (`pub mod sysparams`)

**Interfaces:**
- `theme`: `pub mod color { pub const BG, PANEL, TILE, HOVER, LINE, TEXT, MUTED, ACCENT, ON_ACCENT: Color32 }` (Global Constraints values); `pub fn install(ctx: &egui::Context)` (fonts + visuals); `pub fn heading(size: f32) -> FontId` (Lilita One); `pub fn body(size: f32) -> FontId`.
- `motion`: `pub struct Motion { pub enabled: bool }`; `Motion::t(&self, ctx, id: egui::Id, on: bool, secs: f32) -> f32` (wraps `ctx.animate_bool_with_time`, returns 1.0/0.0 at once when disabled); `pub fn ease_out(t: f32) -> f32`; `pub fn overshoot(t: f32) -> f32`.
- `overlay::sysparams::animations_enabled() -> bool` — `SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION)`, `true` on error.
- Font subset made once with `pyftsubset LilitaOne-Regular.ttf --unicodes=U+0020-007E,U+00A0-00FF,U+2013-2014,U+2018-201D,U+2022,U+2026,U+2665 --output-file=…` from the Google Fonts repo copy; record the command and source URL in `THIRD-PARTY-NOTICES.txt`.

- [x] **Step 1: Tests** — `motion::tests::{disabled_snaps_to_end, ease_out_bounds, overshoot_ends_at_1}`; `theme::tests::muted_text_contrast_at_least_4_5_on_panel` (WCAG formula on the constants); `theme::tests::lilita_subset_is_truetype_and_small` (file starts with `00 01 00 00` and is < 60 KB).
- [x] **Step 2:** Implement; tests PASS (Linux); Windows clippy clean.
- [x] **Step 3:** Commit `app: Volt theme, Lilita One subset, motion helpers`.

### Task 8: Widgets and app shell

**Files:**
- Create: `crates/app/src/settings/widgets/{mod,icons,switch,chip,button,tile,side_panel,color_row,sidebar}.rs`, `crates/app/src/settings/thumbs.rs`
- Rewrite: `crates/app/src/settings/mod.rs` (App, `Page` enum, top bar, sidebar, page cross-fade, save-on-change as today)

**Interfaces:**
- `Page` = `Crosshairs | Designer | Position | WeaponSlots | Keybinds | Settings` (`Crosshairs` is the start page; `debug_shots` iterates `Page::ALL`).
- Sidebar bottom card: "Fortnite rule on/off" from `Config::slots_enabled()` and the game names from `config.game_rules` (no process lookups from the settings window).
- `widgets::switch(ui, motion, on: &mut bool, id) -> Response`; `chip(ui, motion, label, selected) -> Response`; `button::primary(ui, label) -> Response`, `button::secondary(…)`; `tile(ui, motion, thumb: &TextureHandle, name, selected, saved: &mut bool) -> TileResponse { clicked, heart_toggled }`; `side_panel::show(ctx, motion, open: bool, add: impl FnOnce(&mut Ui))`; `color_row(ui, current: Option<Color>) -> Option<Option<Color>>`; `icons::{crosshair, designer, move_, slots, keyboard, gear, heart, search}(painter, rect, color)`.
- `thumbs::Thumbs` — lazily renders each preset/profile with `core::render` at 2× tile size into a `TextureHandle`, cached by `(id, Look)`; evicts on config change.

- [x] **Step 1:** Build shell + widgets. No unit tests beyond Task 7 (UI is covered by the checklist), but `debug_shots` must write one BMP per `Page` (`RUSTICLE_SHOT_DIR`).
- [x] **Step 2:** On the PC: debug build, run with an empty `APPDATA` and `RUSTICLE_SHOT_DIR`, view the BMPs; compare with the Volt mockup. Commit `app: Volt shell and widgets`.

### Task 9: Pages

**Files:** Create `crates/app/src/settings/pages/{mod,crosshairs,weapon_slots,designer,position,keybinds,settings}.rs`; delete the old page files listed above.

**Interfaces:** each page: `pub fn show(ui: &mut Ui, app: &mut AppState)`; `AppState` (in `settings/mod.rs`) holds `config: Config`, `dirty: bool`, `picker: Option<Picker>`, `thumbs: Thumbs`, `motion: Motion`, `search: String`, `category: Option<Category>`, `show_saved: bool`.

- [x] **Step 1:** Crosshairs page: search + chips (Saved first) + virtualised grid (`ScrollArea::show_rows`) + side panel (preview, colours, S/M/L, Glow, Outline, Use, Cancel). Clicking a tile → `Picker::start`/`preview`; Use → `commit`; Cancel and `on_exit` → `cancel`.
- [x] **Step 2:** Weapon slots page (switch, 7 target tiles opening the same picker for that `Target`, aim-dot switch + its crosshair), side-panel "Custom" colour opens `egui::color_picker::color_edit_button_srgba`; Saved tiles show a delete button on hover (calls `delete_saved`, shows the refusal text). Designer (layer list: add/remove/reorder ≤ 8, per-layer shape fields, colour, opacity, outline, glow, rotation; PNG import as today; share code export/import), Position & Size (offset, monitor, DPI toggle), Keybinds (existing capture widget), Settings (start with Windows, hide from capture, game rules, Fullscreen Checker).
- [x] **Step 3:** Four commands; delete old files; commit `app: Volt pages`.

**Stage C checkpoint (manual, on the PC):** fresh install look; every hover/slide/fade animates and stops when "Animation effects" is off; tile click previews on screen; Cancel and closing with X restore; ♥ saves; Saved delete refused when a slot uses it; weapon slot picking; Designer edits show live; settings window idle CPU ~0 after animations finish. **Stop for the user's OK.**

## Stage D — overlay review, measurements, docs (spec step 7)

### Task 10: Overlay review and migration on load

**Files:** Modify `crates/app/src/config_file.rs` (`load_or_create` uses `Config::load_any`; when `migrated_from == Some(1)`: copy the file to `config.v1.bak.toml` (never overwrite an existing backup), then `save_atomic` the v2 config; new variant `Loaded::Migrated(Config)`), `crates/app/src/overlay/mod.rs` (image via `image_layer()`), `crates/app/src/overlay/tray.rs` (tray icon from `presets::by_id("cross_static")`).

- [x] **Step 1: Test** (app, Linux-runnable) `config_file::tests::v1_file_is_backed_up_then_upgraded` (temp dir: v1 file → after load, `config.v1.bak.toml` equals the old text, `config.toml` has `version = 2`); `…existing_backup_is_not_overwritten`.
- [x] **Step 2:** Review `overlay/*` against PLAN.md §3/§7 and `.claude/skills/{win32-overlay,input-hooks}`; fix only real findings, each in its own commit.
- [x] **Step 3:** Commit `app: migrate v1 config with backup; overlay reads image layers`.

### Task 11: Measure, document, hand over

**Files:** `README.md` (crosshair gallery, settings screenshot `docs/settings.png` via `tools/shot_to_png.py` with the new preview box), `PLAN.md` (UI decision, §4.1 shapes, new Phase 11 with these stages ticked, §5 unchanged), `HANDOFF.md`, `crates/app/src/settings/debug_shots.rs`.

- [x] **Step 1:** On the PC (release): exe size (< 5 MB, else stop and ask: drop presets to ~100 or move the target), overlay private memory and 10 s idle CPU with a glowing preset active, startup time, settings window idle CPU.
- [x] **Step 2:** Update docs with the measured numbers; four commands; commit `docs: Volt redesign`.

**Final checkpoint:** user OK, then fast-forward `main` only when the user says so.

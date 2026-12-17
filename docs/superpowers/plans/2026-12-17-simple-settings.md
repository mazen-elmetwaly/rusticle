# Simple Settings Screen + Logo Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A one-screen settings page a 10-year-old can use (pick, colour, size, two switches), the old tabs behind "More settings", and a real app logo.

**Architecture:** All rules (looks, sizes, slot targets, switches) are pure functions in a new `core::simple` module, tested first. `app/src/settings/simple.rs` only draws them with egui. The logo is a committed asset; `build.rs` embeds it with the Windows SDK's `rc.exe`.

**Tech Stack:** Rust, egui/eframe 0.38 (existing), tiny-skia renderer (existing), `png` (existing, core). No new crates.

**Spec:** `docs/superpowers/specs/2026-12-17-simple-settings-design.md`

## Global Constraints
- No new crates (CLAUDE.md: PLAN.md §5 list only).
- `unsafe` only in `crates/app/src/overlay/*`; no `unwrap()`/`expect()` in runtime paths.
- Decision logic in `core` (no Win32); `app` only draws and feeds events.
- English UI. No sliders or numbers on the simple page.
- Old config files must still load (`version = 1`, new field has a serde default).
- Binary stays < 5 MB.

## Review Focus
- Existing config whose `default_profile` is a shared built-in ("Classic Dot"): picking a look must not change that built-in profile. Test: `main_look_does_not_touch_builtin`.
- Slots 4 and 5 both bound to "Classic Dot": editing slot 4 must leave slot 5 alone. Test: `editing_slot_four_leaves_slot_five`.
- Fortnite rule missing or keys rebound/removed: turning slots on must still work. Test: `slots_on_without_rule_adds_it`, `slot_target_adds_missing_binding`.
- Profile edited in "More settings" (no exact look): nothing highlighted, colour click still recolours. Test: `custom_profile_has_no_look`, `recolor_keeps_shape`.
- Aim switch on while "Micro Dot (ADS)" was deleted: must not produce an invalid config. Test: `aim_on_restores_micro_dot`.

---

### Task 1: `core::simple` looks (preset × colour × size)

**Files:** Create `crates/core/src/simple.rs` (+ `pub mod simple;` in `lib.rs`).

**Produces:**
- `pub enum Size { Small, Medium, Big }` with `Size::ALL`, `label()`; factors Small 0.6, Medium 1.0, Big 1.6.
- `pub const PALETTE: [(&str, Color); 8]` = Green #00FF00, Cyan #00FFFF, Pink #FF00FF, Yellow #FFFF00, Red #FF2020, Orange #FF8000, Purple #B026FF, White #FFFFFF.
- `pub struct Look { pub preset: &'static str, pub color: Color, pub size: Size }`
- `pub fn build(look: &Look) -> Option<Profile>`: preset shapes, every shape colour = `look.color`, every length/gap/radius/size/thickness scaled with `round`, thickness/radius/length/size min 1, gap min 0; outlines untouched. `None` for unknown preset.
- `pub fn detect(p: &Profile) -> Option<Look>`: the look whose `build` equals `p` ignoring `name`.
- `pub fn shape_color(p: &Profile) -> Option<Color>`: shared colour of all enabled shapes.
- `pub fn recolor(p: &mut Profile, c: Color)`.

- [ ] Tests first: `medium_is_the_preset_recoloured`, `small_and_big_scale_and_keep_minimums` (dot_classic r2 → small 1, big 3; cross_thin thick 1 → small 1), `detect_roundtrips_every_look` (all 12×8×3), `custom_profile_has_no_look`, `recolor_keeps_shape`, `every_look_fits_and_renders` (render every look at 1.0; width/height ≤ 128).
- [ ] Run `cargo test -p rusticle-core simple` → FAIL; implement; → PASS. Commit.

### Task 2: `core::simple` targets and switches; config field; new defaults

**Files:** Modify `crates/core/src/simple.rs`, `config.rs`, `presets.rs`.

**Produces:**
- `pub enum Target { Main, Slot(u8 /*1..=5*/), Pickaxe }`, `Target::ALL`, `label()` ("Main", "1".."5", "Pickaxe"), `key()` (None, "1".."5", "F"), `own_name()` ("My Crosshair", "Slot N", "Pickaxe").
- `impl Config`:
  - `fn target_profile(&self, t: Target) -> Option<&Profile>` (None when hidden/missing)
  - `fn target_hidden(&self, t: Target) -> bool`
  - `fn set_target_profile(&mut self, t: Target, shapes: Profile)`: upsert profile named `own_name()`, point `default_profile` / the binding at it (adding the binding to the Fortnite rule if missing).
  - `fn set_target_hidden(&mut self, t: Target)` (Pickaxe "None").
  - `fn slots_enabled(&self) -> bool`, `fn set_slots_enabled(&mut self, on: bool)` (adds `presets::fortnite_rule()` if no rule has `FORTNITE_EXE`).
  - `fn aim_dot_enabled(&self) -> bool`, `fn set_aim_dot_enabled(&mut self, on: bool)` (on: action Switch, mode Hold, `switch_to` "Micro Dot (ADS)", re-adding that preset profile if missing).
- `Config.show_crosshair: bool`, serde default `true`.
- `presets::default_config()`: Fortnite rule `enabled: false`, `aim_action.enabled: false`.

- [ ] Tests first: `main_look_does_not_touch_builtin`, `editing_slot_four_leaves_slot_five`, `slots_on_without_rule_adds_it`, `slot_target_adds_missing_binding`, `pickaxe_none_hides`, `aim_on_restores_micro_dot`, `old_file_without_show_crosshair_loads_as_true`, `new_config_has_slots_and_aim_off`; every result passes `validate()`. Update any existing test that asserted the old defaults.
- [ ] FAIL → implement → PASS (whole core suite). Commit.

### Task 3: Overlay obeys `show_crosshair`

**Files:** Modify `crates/app/src/overlay/mod.rs`.

- [ ] Startup: `user_visible = config.show_crosshair`, tray checkbox matches. `reload()`: if `show_crosshair` changed, `set_user_visible(new)`. F8/tray still toggle at runtime only.
- [ ] `cargo clippy --target x86_64-pc-windows-msvc -- -D warnings` clean. Commit.

### Task 4: Logo

**Files:** Create `tools/make_logo.py` (Pillow, dev-only), `crates/app/assets/rusticle.ico` (16/24/32/48/64/128/256), `crates/app/assets/logo.png` (256), `crates/app/assets/rusticle.rc`; modify `crates/app/build.rs`, `settings/mod.rs` (`window_icon`), `overlay/tray.rs` (`app_icon`).

- Design: dark rounded square (#14161C → #23262F), bright green (#2BFF6A) ring, four ticks pointing in, centre dot, thin black edge on the green; drawn 4× and downsampled.
- `build.rs` (msvc only): find newest `rc.exe` under `%ProgramFiles(x86)%\Windows Kits\10\bin\<ver>\x64\`, compile `rusticle.rc` → `$OUT_DIR/rusticle.res`, `cargo:rustc-link-arg-bins=<res>`; `rerun-if-changed` on rc + ico. If rc.exe is not found: `cargo:warning` and build without the icon (never fail the build).
- Window and tray decode `include_bytes!("../../assets/logo.png")` with `render::decode_png`, falling back to the old cross on error.
- [ ] Build on Windows; exe shows the logo in Explorer. Commit.

### Task 5: Simple screen

**Files:** Create `crates/app/src/settings/simple.rs`; modify `settings/mod.rs`, `settings/preview.rs`.

- `SettingsApp` gets `view: View { Simple, Advanced }` (starts Simple) and `target: Target` (starts Main). Simple view replaces the tab bar; Advanced shows "‹ Back" + the old tabs.
- Header: logo (24 px) + "Rusticle", right: big "Crosshair ON/OFF" toggle (`show_crosshair`).
- Left: preview of `target_profile(target)` (Pickaxe None → "No crosshair") on Grass backdrop, zoom 4.
- Right: "1. Pick a crosshair" 12 tiles (72 px, preset name below, rendered in the current colour+size); "2. Color" 8 round swatches; "3. Size" three buttons. Clicking builds the look and calls `set_target_profile`. Colour click with no detected look → `recolor`. With no detected look (custom profile from "More settings"), the size buttons are disabled with the hover text "Pick a crosshair first". Tile click with no detected look uses `shape_color` (else Green) and Medium. Selected tile/colour/size highlighted.
- Bottom: two big switches with one-line explanations; when slots on, a row of target buttons (Main, 1–5, Pickaxe; Pickaxe adds a "None" tile). "More settings ›" bottom-right.
- `preview.rs`: `fn look_thumbnail(&mut self, ctx, look: &Look) -> Option<&TextureHandle>` cached by look.
- [ ] Debug screenshot run (`RUSTICLE_SHOT_DIR`) shows Simple first. Commit.

### Task 6: PLAN.md, verification, hand-off

- [ ] PLAN.md: new "Phase 7b: Simple settings + logo" with ticked boxes; §2 UI decision and §4.2.1 defaults updated.
- [ ] `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` on Windows; release size < 5 MB.
- [ ] Commit, push, manual checklist to the user.

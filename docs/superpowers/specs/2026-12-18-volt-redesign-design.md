# Volt redesign: new settings app and crosshair library

Date: 2026-12-18. Status: waiting for the user's approval.
Mockups (private to the user): https://claude.ai/artifact/A2PxneXNdNfq1msVDrumfU
(artboard "B · Volt" and the font board, option 3).

## Why

The user finds the current settings window cheap-looking: no animation, weak
colours, and only 12 crosshairs. They want it to look and feel like the
crosshair apps they use (a dark app with a sidebar, categories, a big grid
of glowing tiles), with many more and more interesting crosshairs (glow,
broken scope rings, arrow arms, chevrons, like their own red-and-cyan
design). They also asked to refactor the code so the new version has no
hidden mistakes.

## Goals

- A settings app in the **Volt** look, with smooth animation everywhere a
  person interacts.
- **100–150 built-in crosshairs** in categories, every one recolourable and
  resizable, drawn sharp at any display scale.
- New crosshair building blocks the Designer can also use.
- A clean rebuild of the settings code and the crosshair model, with tests.

## Non-goals

- Animated crosshairs in the game. The in-game crosshair stays still and
  costs 0 % CPU (PLAN.md §1). Animation is in the settings app only.
- Community sharing, online galleries or accounts.
- Copying another product: the layout idea (sidebar, categories, tile grid)
  is common to the genre; colours, name, tiles and the crosshair recipes are
  Rusticle's own.
- Rewriting the overlay (window, hooks, tray). It is reviewed, not rebuilt.
- Linux (postponed) and the Game Bar widget (Phase 8, still on hold).

## Anti-goals (a failure even if it works)

- Breaking any rule of PLAN.md §3 (anti-cheat safety).
- Overlay memory over 10 MB or any idle CPU in the overlay.
- `rusticle.exe` over 5 MB.
- Losing the user's crosshairs, weapon-slot setup or hotkeys on upgrade.
- A heavy dependency (web engine, GPU stack in the overlay) to get the look.

## Constraints

- PLAN.md is the source of truth; this design changes its "UI decision" and
  §4.1 and adds a phase. The user approves this doc, then PLAN.md is updated.
- Crates: only those in PLAN.md §5. No new crate is planned (see Fonts).
- `unsafe` only in `crates/app/src/overlay/*`. No `unwrap`/`expect` at runtime.
- All decision logic in `core` (pure, tested first); `app` draws and feeds events.
- Exe size today is 4.87 MB, so the budget for everything new is about
  130 KB. Measured after every step (see Risks).

## Approaches considered

**Settings app**
1. *Chosen:* restyle in the current toolkit (egui), with hand-drawn widgets
   and egui's built-in animation helpers. No new library, small, fast start.
2. Switch to Slint or iced: easier animation, but a full rewrite onto a big
   new library with licence terms, and no better result.
3. A web UI (Electron, Tauri, WebView2): banned by PLAN.md.

**Crosshairs**
1. *Chosen:* new vector building blocks in the renderer; presets are
   recipes (data). Recolourable, resizable, sharp, nearly free in size.
2. Presets as PNG pictures: quick to fill, but not recolourable, blurry at
   125–150 %, and costly in exe size.

**Crosshair model** (Claude's call, the user handed over the how)
1. *Chosen:* a crosshair is a **list of layers**. Each layer is one shape
   with its own colour, outline and glow. Double rings, ring + chevrons +
   arrows, and so on are just several layers.
2. Keep today's fixed slots (one cross, one dot, one circle, one square)
   and add options to them. Simpler migration, but it can't express most
   of the new looks (two rings, chevrons with arrows), so it fails the goal.

## Decisions

### Look ("Volt")

| Token | Value | Use |
|---|---|---|
| bg | `#0B0B0E` | window background |
| panel | `#111114` | sidebar, top bar, bottom bar, side panel |
| tile | `#17171C` | tiles, inputs, cards |
| hover | `#1F1F26` | hover fill |
| line | `#2A2A33` | 1 px borders |
| text | `#F2F2F5` | main text |
| muted | `#9C9CA8` | secondary text (passes 4.5:1 on panel) |
| accent | `#C8FF3D` (lime) | selection, ON, main button |
| on-accent | `#1A2400` | text on lime |

- **Fonts:** headings, page titles, buttons and category chips use
  **Lilita One** (SIL Open Font License), built into the exe as a subset
  (Latin letters, digits, punctuation; about 20–30 KB). Its licence text is
  shipped next to the MIT licence. Body text and small labels use
  **Segoe UI** loaded from `C:\Windows\Fonts` at start (no size cost),
  falling back to egui's built-in font. Fortnite's own font (Burbank) is
  paid and may not be shipped or read from the game's files.
- **Icons:** simple line icons drawn with egui shapes (no icon font).

### Layout

- Top bar: logo, "RUSTICLE", Crosshair ON/OFF switch (lime when on).
- Sidebar: **Crosshairs, Designer, Position & Size, Weapon slots, Keybinds,
  Settings**. A small card at the bottom shows which game rules are on
  and whether weapon crosshairs are on (the settings window looks up no
  processes, so it can't name the running game).
- **Crosshairs page** (the start page): title + count, search box,
  category chips (**Saved**, All, Dot, Cross, Circle, T-Shape, Arrow, Glow),
  a scrolling grid of tiles. Each tile shows the crosshair, its name and a
  ♥ button.
- Clicking a tile **previews it live on screen** and slides in a **right
  panel**: big preview, 8 colours plus "custom", Size S / M / L, Glow on/off,
  Outline on/off, **Use this crosshair**, **Cancel**.
  - Use keeps it as the active crosshair. Cancel, or closing the window
    without choosing, restores the previous one.
  - The active crosshair is always kept, changed or not. ♥ adds the shown
    version (with its colour and size) to **Saved**.
- **Weapon slots:** the on/off switch for per-weapon crosshairs; slots
  1–5 and Pickaxe as tiles, each opening the same picker to choose its
  crosshair; the "tiny dot while aiming" switch and its crosshair.
- **Designer, Position & Size, Keybinds, Settings:** today's advanced
  features (exact sizes, layers, PNG image, share codes, offset, monitor,
  hotkeys, game rules, capture hiding, start with Windows, Fullscreen
  Checker), restyled.

### Motion (settings app only)

- Tile hover: lift 3 px, lime border and soft glow, crosshair scales 1.1×
  (about 180 ms ease-out).
- Selected tile: 2 px lime border with glow.
- Right panel slides in from the right (220 ms); pages cross-fade (150 ms).
- Switches slide with a small overshoot; buttons darken/press on click.
- Done with egui's `animate_*` helpers, so the window repaints only while
  something moves; an idle settings window uses ~0 CPU.
- If Windows "Animation effects" is off, every animation snaps to its end.

### Crosshair model (core)

- `Profile` keeps `name`, `offset`, `antialias`, and gets `layers:
  Vec<Layer>` instead of the fixed `cross/dot/circle/square/image` slots.
- `Layer` = `shape` + `color` + `opacity` + `outline` + `glow` (radius,
  strength; off by default) + `rotation` (0 or 45°).
- Shapes:
  - `Cross { length, thickness, gap, arms }` with arm **tip** = flat or
    arrow (pointing in or out), rotation gives the X.
  - `Dot { radius }`
  - `Ring { radius, thickness, segments, segment_gap }` (segments 0 = full
    ring; 4 = scope ring)
  - `Square { size, thickness }`
  - `Brackets { size, length, thickness }` (four corners)
  - `Chevrons { distance, size, thickness }` (four, pointing in)
  - `Arrows { distance, length, width }` (four filled triangles pointing in)
  - `Image { path, scale }` (one per crosshair, as today)
- Glow is drawn by the renderer as a blurred copy of the layer under it
  (pure Rust box blur in `core`, no new crate). The bitmap grows by the
  glow radius; still drawn once, no render loop.
- Limits keep bitmaps small: at most 8 layers, sizes clamped as today,
  bitmap side ≤ 2048 px.

### Presets

- 100–150 presets defined in `core` as recipes, each with an id, name,
  category and layers. Built from the new shapes in several colourways,
  including **Locked Chevron** (the user's red arrows + cyan chevrons).
- Presets are not copied into the config. The config holds only the
  active crosshair, Saved ones, and the ones weapon slots and the aim dot use.
- Size S / M / L and recolouring work on any preset (scale and colour
  every layer). `core::simple` is replaced by this.
- `docs/presets/*.png` and the README gallery are regenerated.

### Upgrading existing users

- Config **version 2**. A version-1 file is converted on load: each old
  slot that was enabled becomes a layer, so every crosshair looks exactly
  as before (tested pixel for pixel against the old renderer's output for
  all 12 old presets and the user's real config). The v1 file is copied to
  `config.v1.bak.toml` first.
- Old profiles become **Saved** crosshairs; weapon slots, aim action,
  hotkeys and game rules keep working unchanged.
- Share codes: new codes are `RUS2-…` (layers); `RUS1-…` codes still
  import (converted the same way).

### Refactor scope

- **Settings app:** rebuilt from scratch: `theme` (tokens, fonts),
  `widgets/` (tile, switch, chip, button, side panel, colour row, icon),
  `pages/` (one file per page), and a small state layer that talks to
  `core` and saves atomically as today. Old settings files are removed.
- **core:** new `layers` model, renderer, presets, migration, share code v2,
  all test-first; `edit`/`simple` reworked onto layers.
- **Overlay:** reviewed against PLAN.md §3/§7 and the project skills;
  changed only where the new model needs it (it already draws whatever
  `core::render` returns) or a real bug is found.

## Risks

- **Exe size.** About 130 KB of headroom. Mitigations, in order: removing
  the old settings code, size-optimised build settings for settings-only
  code (already used), font subset. If it still goes over, stop and ask the
  user (options: drop presets to ~100, or move the 5 MB target).
- **Glow cost.** Blurring is done once per profile change; worst case
  (8 layers, big glow, 4× scale) measured in a test and must stay under
  ~30 ms.
- **Migration.** Covered by pixel-equality tests; backup file kept.

## Steps (each ends with fmt + clippy + tests, a manual checklist, and the user's OK)

1. core: layer model, config v2 + migration + backup, share code v2 (TDD).
2. core: renderer for every new shape + glow (TDD, pixel tests, gallery).
3. core: preset library (100–150) + recolour/resize rules (TDD).
4. app: theme, fonts, widgets, motion helpers; app shell (top bar, sidebar).
5. app: Crosshairs page + side panel + preview/Use/Cancel + Saved.
6. app: Weapon slots, Designer (layers), Position & Size, Keybinds, Settings.
7. Overlay review, measurements (RAM, CPU, startup, exe size), README and
   screenshots, PLAN.md and HANDOFF.md.

## Small calls made while checking this doc (Claude's, correct any)

- Migration puts layers in the old renderer's draw order, so old crosshairs
  stay pixel-identical.
- Glow uses the layer's own colour; strength and radius are per layer.
- The 8 colours are today's palette (`core::simple::PALETTE`); S / M / L use
  today's size factors. "Custom" opens egui's colour picker.
- Picking a crosshair for a weapon slot stores a copy named "Slot 1"
  (… "Slot 5", "Pickaxe", "My Crosshair" for the main one), exactly as
  today's `core::simple::Target::own_name` does.
- Saved tiles show a delete button on hover; renaming is in the Designer.
- Search matches name and category, case-insensitive.
- "Animation effects" is read with `SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION)`
  in a small safe wrapper under `overlay/` (the only place `unsafe` is allowed).

## Left to the builder

- Exact spacing, radii and animation curves within the values above.
- The preset list itself (names, colourways) inside the categories above,
  as long as every category has at least 10 and "Locked Chevron" is in.
- How the settings code is split into files, within the structure above.

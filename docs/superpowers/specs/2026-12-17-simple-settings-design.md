# Simple settings screen + logo: design

Approved by the user in chat on 2026-12-17 ("go on let me see").

## Why
The user tried the Phase 7 build and found the settings window too complicated:
four tabs and sliders for every shape. They couldn't change the crosshair
(most likely the Fortnite slot rule kept switching to other profiles), and the
app has no logo. Goal: **a 10-year-old can use it without help.**

## Goals
- One screen, no tabs. Every choice is a big picture or a big button.
- Picking a crosshair changes the on-screen crosshair right away.
- Weapon-slot switching is one clear on/off switch, **off by default**.
- A real logo on the exe (desktop shortcut, taskbar), the window and the tray.

## Non-goals
- Removing features. Everything that exists today stays reachable behind
  "More settings ›".
- New crosshair shapes or a new renderer.

## Anti-goals
- A screen with sliders, numbers or jargon on the first page.
- Picking a crosshair and not seeing it on screen.

## The screen (what the user approved)
```
┌───────────────────────────────────────────────────┐
│ [logo] Rusticle                 Crosshair  [ ON ] │
├──────────────────────┬────────────────────────────┤
│   big live preview   │ 1. Pick a crosshair        │
│   on a game-like     │ [·] [+] [⊕] [○] [□] [T] …  │
│   background         │ 2. Color  ● ● ● ● ● ● ● ●  │
│                      │ 3. Size   Small Medium Big │
├──────────────────────┴────────────────────────────┤
│ Different crosshair for each weapon slot   [ OFF ]│
│ Small dot while aiming (right-click)       [ OFF ]│
│                                  More settings ›  │
└───────────────────────────────────────────────────┘
```
- **Crosshair ON/OFF** shows or hides the crosshair.
- **Pick:** the 12 built-in presets as big tiles. **Color:** 8 bright swatches
  (a black outline is always added). **Size:** Small / Medium / Big.
- **Weapon slots ON** shows a row of boxes: *Main, 1, 2, 3, 4, 5, Pickaxe*.
  The three steps then edit the selected box. Pickaxe also offers "None"
  (hidden).
- **Small dot while aiming:** right-click held shows a small dot.
- **More settings ›** opens the existing tabs, with "‹ Back" to return.

## How it maps onto the config (builder's calls, no schema break)
- Main crosshair = a profile named **"My Crosshair"**, set as `default_profile`.
  Slot boxes = profiles **"Slot 1".."Slot 5"** and **"Pickaxe"**, bound to the
  Fortnite rule's keys. A slot gets its own profile the first time it is edited,
  so editing slot 4 never changes slot 5.
- Tile/colour/size choices are not stored separately: the UI highlights the
  tile, colour and size whose result equals the profile. A profile edited in
  "More settings" simply shows nothing highlighted.
- Size: Medium = the preset as designed; Small and Big scale every length,
  gap, radius and thickness (thickness and radius never below 1).
- Slots switch = the Fortnite rule's `enabled`. Aim switch = `aim_action.enabled`
  (switch to "Micro Dot (ADS)" while held).
- New config field `show_crosshair` (default `true`, so old files still load).
  The overlay applies it when it changes; F8 and the tray still toggle at
  runtime.
- New-install defaults change: Fortnite rule **off**, aim action **off**.
  Existing config files are not rewritten.
- All of this logic lives in `core` (pure, test-first). `app` only draws.

## Logo
- A crosshair (ring, four ticks, centre dot) in bright green on a dark rounded
  square. Generated once by a script into `crates/app/assets/` (`.ico` with
  16–256 px sizes, plus a PNG for the window and tray).
- The exe icon is embedded by `build.rs`, which runs the Windows SDK's `rc.exe`
  and links the `.res`. No new crate.

## Approaches considered
1. **One simple screen, old tabs behind "More settings" (picked).** Simple
   for kids, keeps every feature, reuses existing code.
2. Simplify the existing four tabs in place. Still tabs and many controls;
   doesn't reach "10-year-old" simple.
3. Remove the advanced UI entirely. Simplest, but throws away working
   features (custom PNG, share codes, checker, hotkeys).

## Conflicts with PLAN.md (to update after approval)
- §4.2.1 defaults (aim action on by default, Fortnite rule on) → both off.
- §2 "UI decision" and Phase 5: the settings window gets a simple first page.
- Adds a phase before Phase 8 for this work.

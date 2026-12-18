# PLAN.md — Rusticle

A lightweight crosshair overlay for Windows, written in Rust. Linux support comes later.

> Rusticle is an original app with features similar to tools like Crosshair X. We do **not** copy any other product's code, assets, names or UI.

---

## 1. Goals

- **Free and open source** on GitHub. It's a portfolio project, for personal use, and a public download.
- **Very low resource use.** That is the main selling point over existing crosshair apps.
- **Safe with anti-cheat.** It never touches game processes (see §3).
- **Everything is configurable.** Every feature can be turned on or off in the settings window.
- **Works in Fortnite Fullscreen**, not only Windowed Fullscreen, without injecting into or hooking the game (see §4.6).
- **Ships with ready-made Fortnite crosshairs** (see §4.2).

### Hard targets (measure them, don't guess)
| Metric | Target |
|---|---|
| RAM with settings closed (overlay mode) | **< 10 MB** working set |
| CPU while idle (crosshair shown, nothing changing) | **~0%** |
| CPU while you play and switch weapons | < 0.1% |
| Binary size | < 5 MB |
| Startup to crosshair visible | < 200 ms |

---

## 2. Architecture

### One exe, two modes
`rusticle.exe` is the only binary.

| Mode | How it starts | What it does |
|---|---|---|
| **Overlay mode** (default) | `rusticle.exe` | Crosshair window, tray icon, input listener, config watcher. Always running and tiny. |
| **Settings mode** | `rusticle.exe --settings` (started from the tray or by double-clicking while already running) | An egui window for editing everything. It is a separate process, so closing it frees all its RAM. |

- Single instance: a named mutex. If the overlay is already running, launching the exe again opens settings instead of starting a second overlay.
- The two modes talk through `config.toml`. Settings saves the file atomically and the overlay reloads it. A named event (`Global\RusticleReload`) wakes the overlay instantly, so it never needs to poll.

### Why it's light
1. **No render loop.** The crosshair is rasterized once (tiny-skia) into a small bitmap and shown with `UpdateLayeredWindow`. Redraws happen only on a config change, a profile switch or a display change. Otherwise the thread sleeps in `GetMessageW`.
2. **egui only lives in settings mode.** The overlay code path never initializes egui or any GPU context.
3. **No web engine.** No Electron, Tauri or WebView2 anywhere.

### UI decision (final)
- **The settings window is egui (eframe).** It's native, light, and fast to build in Rust. All other UI styles are cancelled.
- The **tray icon** is only a launcher: Show/Hide crosshair, Open Settings, Quit. It is not a second settings UI.
- **Volt (2026-12-18, replaces "Simple first").** The settings window is the animated "Volt" app: near-black panels with one lime accent (`#C8FF3D`), Lilita One headings (embedded, SIL OFL) and Segoe UI body, a sidebar (Crosshairs, Designer, Position & Size, Weapon slots, Keybinds, Settings). It opens on **Crosshairs**: search, category chips, a tile grid; clicking a tile previews it live and slides in a panel (colours, S/M/L, Glow, Outline, Use / Cancel). Animations snap to their end when Windows "Animation effects" is off. Still egui, no new crates. Design: `docs/superpowers/specs/2026-12-18-volt-redesign-design.md`.

---

## 3. Safety / anti-cheat rules (non-negotiable)

Rusticle must NEVER:
- open a handle to a game process, or read or write its memory
- inject DLLs or hook DirectX, Vulkan or OpenGL
- block, change, delay or **send** keyboard or mouse input (no macros, no automation)
- read pixels from the screen (no screen capture or HUD detection)
- touch game files

It is allowed to:
- show a separate transparent, click-through, topmost window
- **passively observe** key and mouse button presses through `WH_KEYBOARD_LL` / `WH_MOUSE_LL`, the same way Discord push-to-talk and OBS hotkeys work. The hook callback must **always** call `CallNextHookEx` and must never return non-zero to swallow input.
- check the foreground window's process name (`GetForegroundWindow` → `GetWindowThreadProcessId` → `QueryFullProcessImageNameW` with `PROCESS_QUERY_LIMITED_INFORMATION`). This only reads the exe name and never touches memory.

Fullscreen support must use only the safe methods in §4.6: Windows' own fullscreen optimizations and an official Xbox Game Bar widget. **Never** hook Present/SwapChain or inject into the game to draw in fullscreen. That is exactly how cheats work, and anti-cheat can flag it.

README must explain the display modes from §4.6. Overlays like this are widely used, but no tool can guarantee that a game won't change its rules. Some tournaments ban crosshair overlays, and following the rules of each game is the player's responsibility.

---

## 4. Features (every one can be toggled in settings)

### 4.1 Crosshair designer
- **Layers (config v2):** a crosshair is a list of up to 8 layers, drawn in order. Shapes: Cross (arm length, thickness, gap, each of the 4 arms toggleable so T-shapes work, arm ends flat / pointing in / pointing out), Dot, Ring (optionally cut into up to 12 segments), Square (outline), Brackets, Chevrons, Arrows, and a custom PNG
- **Per-layer style:** color (RGBA), opacity, outline (on/off, color, thickness), glow (radius up to 24, strength), rotation (straight or 45°)
- **Anti-aliasing:** on/off (off gives a pixel-sharp crosshair)
- **Custom PNG:** the user picks a file, which is copied into `%APPDATA%\Rusticle\images\` and can be scaled
- **Offset:** X/Y pixel nudge
- **Monitor:** choose which monitor; scale follows DPI (toggle)

### 4.2 Profiles
- Named profiles: add, rename, duplicate, delete, reorder
- **Built-in preset library:** read-only presets compiled into the binary (`core/src/presets.rs`). "Use preset" copies one into an editable profile. See §4.2.1 for the full list.
- **Share codes:** export a profile as a short string. Format: `RUS2-` + base64url(zlib(postcard of the profile's layers)); the zlib checksum catches typos. Old `RUS1-` codes (v0.1.0) still import. Import validates and rejects bad codes with a clear message. PNG profiles share their shape settings only, with a warning that the image itself isn't included.

#### 4.2.1 Built-in Fortnite preset library

Based on common Fortnite crosshair advice:
- keep it **small** so it never blocks the target
- use **bright colors** that stand out on the map (green, cyan, pink, purple)
- add a **thin black outline** so it's visible on any background
- shotguns: small dot or small circle; SMGs: thin small cross; ARs: dot or small cross; ADS: subtle dot

Popular community designs that are included: Dot, Button (circle + cross), Static Cross, Locked On, Square.

Guides don't give exact numbers, so the values below are our own starting points. Sizes are in pixels at 1080p and scale with DPI. Every preset has a 1 px black outline and 100% opacity unless noted.

| ID | Name | Shapes | Color | Best for |
|---|---|---|---|---|
| `dot_classic` | Classic Dot | dot r=2 | #00FF00 green | All-round, AR |
| `dot_big` | Big Dot | dot r=3 | #00FFFF cyan | Fast movement, visibility |
| `dot_micro` | Micro Dot (ADS) | dot r=1, opacity 90% | #FF00FF pink | Aiming down sights without covering the scope |
| `cross_static` | Static Cross | cross len=6 thick=2 gap=3 | #00FF00 green | People who dislike Fortnite's moving reticle |
| `cross_thin` | Thin Cross (SMG) | cross len=4 thick=1 gap=3 | #00FFFF cyan | SMG tracking |
| `cross_dot` | Cross + Dot (AR) | cross len=4 thick=2 gap=3 + dot r=1 | #00FF00 green | AR mid-range |
| `t_shape` | T-Shape | cross len=5 thick=2 gap=3, top arm off | #FFFF00 yellow | Headshots, clear view above the target |
| `button` | Button | circle r=10 thick=1 + cross len=3 thick=1 gap=1 | #FFFFFF white | Beginners; spread weapons + rifles |
| `locked_on` | Locked On | circle r=12 thick=1 + cross len=4 thick=2 gap=14 (lines outside the circle pointing in) + dot r=1 | #00FFFF cyan | Precision + spread |
| `shotgun_ring` | Shotgun Ring | circle r=14 thick=2 + dot r=1 | #FF00FF pink | Shotguns, box fights |
| `square` | Square | square size=16 thick=1 + cross len=3 thick=1 gap=1 | #B026FF purple | Explosives, end-game |
| `zb_bright` | Zero Build Bright | cross len=5 thick=2 gap=2 + dot r=1 | #FF00FF pink | Zero Build peeks and movement |

**Default Fortnite slot mapping** (the user can edit it; slots differ per player):
- `1` → `shotgun_ring`
- `2` → `cross_dot`
- `3` → `cross_thin`
- `4`, `5` → `dot_classic`
- `F` (pickaxe) → `__hidden__`
- Hide-while-aiming default for the Fortnite rule: **off**. Instead, right-click swaps to `dot_micro` (an "Aim action: switch profile while held" option), so you still have a center reference when aiming down sights.
- **Changed 2026-12-17:** on a new install the Fortnite rule and the aim action start **switched off**, so the crosshair you pick is always the one you see. The simple page turns each on with one switch (the mapping above is what you get). Existing config files keep their settings.

Each preset needs a unit test that renders it and checks it fits in a 64×64 box at 100% scale.

### 4.3 Weapon crosshairs (slot keys)
Automatically switches the crosshair based on which weapon slot key you press. It works with any game and ships with a Fortnite preset.

- A **game rule** holds: a name, the game's exe name(s), and a list of key → profile bindings.
- The rule only works while that game's window is in the foreground, so typing in Discord doesn't switch crosshairs.
- Fortnite preset (fully editable, since players rebind keys):
  - exe: `FortniteClient-Win64-Shipping.exe`
  - `1`–`5` → five slot profiles (the user picks, e.g. slot 1 = Shotgun Circle, slot 2 = AR Cross)
  - `F` (harvesting tool) → pickaxe profile, or "hidden"
- **Optional mouse-wheel tracking** (off by default): wheel up/down moves the current slot index. The settings UI warns that this can get out of sync.
- A "Default profile" is used when the game isn't focused, or when no rule matches.
- Users can add their own game rules, e.g. Valorant or Apex.

### 4.4 Aim action (hide or swap while aiming)
- Watches the right mouse button (the button can be rebound to any mouse button or key)
- Action: **Hide**, or **Switch to a profile** (e.g. `dot_micro`)
- Mode: **Hold** (active while pressed) or **Toggle**
- Optional: only active inside a game rule's exe

### 4.5 Other toggles
- **Hide from recordings/streams:** `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)`
- **Start with Windows:** `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, off by default
- **Global hotkeys:** toggle visibility, next profile, open settings (all rebindable)

### 4.6 Fullscreen support (safe methods only)

Fortnite has three window modes: Windowed, Windowed Fullscreen and Fullscreen. Rusticle supports all of them with two display modes plus a checker. The user picks the display mode in Settings → General.

#### Display mode A: Normal overlay (default, lightest)
- The layered topmost window from §7.
- Works in **Windowed** and **Windowed Fullscreen**.
- It also usually works in **Fortnite Fullscreen**, as long as Windows **fullscreen optimizations** are on. They are on by default: "fullscreen" DX11/DX12 games then run through the desktop compositor, so topmost windows still show. It breaks when the user (or a "tweak" tool) has turned fullscreen optimizations off, or ticked compatibility boxes on Fortnite's exe.

#### Fullscreen Checker (built into Settings → General → "Check fullscreen")
Reads only Windows settings and **never touches Fortnite's files**:
1. Global fullscreen optimizations: `HKCU\System\GameConfigStore` → `GameDVR_FSEBehaviorMode` (`2` means disabled globally).
2. Per-exe compatibility flags under `HKCU\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers` and the same path under `HKLM`, for:
   - `FortniteClient-Win64-Shipping.exe`
   - `FortniteClient-Win64-Shipping_EAC_EOS.exe`
   - `FortniteLauncher.exe`

   The Fortnite folder is found from the running process path, or the user browses to it; default `C:\Program Files\Epic Games\Fortnite\FortniteGame\Binaries\Win64`. Flag `DISABLEDXMAXIMIZEDWINDOWEDMODE` (or any other flag) is a problem.
3. Shows a green/red result for each item, plus a **"Fix"** button for each red item, with a confirmation dialog explaining exactly what will change:
   - HKCU items can be fixed directly.
   - HKLM items need admin, so relaunch `rusticle.exe --fix-fullscreen` elevated (UAC prompt) to do only that one job.
   - Keep a backup of the old values in `%APPDATA%\Rusticle\backup.json` and offer an "Undo" button.
4. Live warning: while the Fortnite rule's exe is in the foreground, if `SHQueryUserNotificationState` returns `QUNS_RUNNING_D3D_FULL_SCREEN` (true exclusive fullscreen, which hides normal overlays), show **one** tray notification per session: "Crosshair may be hidden. Run the Fullscreen Checker, or play in Windowed Fullscreen." (Game Bar mode is deferred, see Phase 8.)

#### Display mode B: Game Bar widget (for true exclusive fullscreen)
Xbox Game Bar can draw official widgets on top of exclusive-fullscreen DirectX games. This is a Microsoft-supported overlay with no injection.
- **Widget:** a small UWP app using the **Xbox Game Bar Widget SDK** (`Microsoft.Gaming.XboxGameBar` NuGet), written in **C#**. Rust can't easily build a UWP XAML widget, and C# is the officially documented path.
- It is transparent, click-through and pinnable, with no title bar; the user pins it once via Win+G (a first-run tutorial in Settings shows how).
- **Packaging:** `rusticle.exe` (as a full-trust desktop app) and the widget ship in **one MSIX package**, so they share the package's `ApplicationData.LocalFolder`.
- **Rendering:** the overlay pre-renders every profile to PNG in LocalFolder using the same `core::render`, so the crosshair looks identical in both modes.
- **Switching:** an **App Service** connection (`rusticle.exe` is the client, the widget is the host) sends tiny messages: `{"profile":"shotgun_ring"}`, `{"visible":false}`. Slot keys and aim actions therefore still work in Game Bar mode with no noticeable delay.
- **Limits** (show in the UI and README):
  - Game Bar must be enabled.
  - DirectX games only, not Vulkan. Fortnite's DX11, DX12 and Performance modes are fine.
  - The widget uses more RAM than mode A (it's a UWP app), and only while it's pinned.
  - Not available in the portable zip, because it needs the MSIX install.
- When Game Bar mode is on, the normal overlay window hides itself; input listening, the switcher and the tray keep running in `rusticle.exe`.

Do **NOT** add a third mode that hooks DirectX.

---

## 5. Tech stack

| Purpose | Crate |
|---|---|
| Win32 | `windows` (enable only needed features) |
| Rasterizing crosshairs | `tiny-skia` |
| PNG loading | `png` |
| Config | `serde` + `toml` |
| Share codes | `postcard` + `miniz_oxide` + `base64` |
| Tray + menu | `tray-icon` + `muda` |
| Settings UI | `eframe` / `egui` (glow backend, settings mode only) |
| Errors | `anyhow` (binary), `thiserror` (core) |
| Logging | `log` + a tiny file logger with rotation |

Global hotkeys go through the same low-level hook as slot keys, so we only need one input system and no `global-hotkey` crate.

**Banned in this project:** Tauri, Electron, WebView2, wgpu in overlay mode, any screen-capture crate, any crate that sends input (`enigo`, `rdev` send, etc.).

---

## 6. Project structure

```
rusticle/
├── Cargo.toml                # workspace + release profile
├── PLAN.md
├── README.md
├── crates/
│   ├── core/                 # no Win32, unit-testable
│   │   └── src/
│   │       ├── config.rs     # Config, Profile, Shape, GameRule, Binding + defaults + validation
│   │       ├── presets.rs    # built-in preset library
│   │       ├── render.rs     # render(&Profile, scale) -> premultiplied BGRA pixmap
│   │       ├── sharecode.rs  # encode/decode RUS2- codes (RUS1- import)
│   │       └── switcher.rs   # pure state machine: (input event, foreground exe) -> active profile / visible
│   └── app/                  # rusticle.exe
│       └── src/
│           ├── main.rs       # #![windows_subsystem = "windows"]; arg parse → overlay or settings
│           ├── overlay/
│           │   ├── window.rs     # layered click-through window
│           │   ├── monitor.rs    # monitor pick, center, DPI
│           │   ├── input.rs      # WH_KEYBOARD_LL / WH_MOUSE_LL (passive)
│           │   ├── foreground.rs # foreground exe name (cached, refreshed on EVENT_SYSTEM_FOREGROUND)
│           │   ├── tray.rs
│           │   ├── reload.rs     # named event + config reload
│           │   ├── autostart.rs
│           │   ├── fullscreen.rs # Fullscreen Checker: registry checks/fixes + exclusive-fullscreen warning
│           │   └── gamebar.rs    # export PNGs to LocalFolder + App Service client
│           └── settings/
│               ├── mod.rs        # eframe app
│               ├── designer.rs   # shape editor + live preview (uses core::render)
│               ├── profiles.rs   # list, presets, share codes
│               ├── games.rs      # game rules + slot key bindings ("press a key to bind")
│               └── general.rs    # display mode, Fullscreen Checker, aim action, capture, autostart, hotkeys, monitor
├── widget/                   # Xbox Game Bar widget (C# UWP) — display mode B
│   └── RusticleWidget/       # transparent click-through XAML page + App Service host
├── packaging/
│   ├── msix/                 # Package.appxmanifest (full-trust rusticle.exe + widget + App Service + Game Bar extension)
│   ├── wix/                  # MSI (cargo-wix)
│   └── winget/               # manifest templates
└── .github/workflows/
    ├── ci.yml                # fmt, clippy, test on windows-latest
    └── release.yml           # build zip + msi + msix on tag
```

**Design rule:** all decision logic (which profile is active, hidden or shown) lives in `core::switcher` as a pure function, so it can be tested without Windows. The `app` crate only feeds it events.

---

## 7. Overlay window recipe

1. `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)`
2. Create the window with:
   - ex-style `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`
   - style `WS_POPUP`
3. Make the window **only as large as the crosshair** (not the full screen), centered on the chosen monitor plus the offset.
4. Draw with `core::render` → 32-bit DIB section → `UpdateLayeredWindow(ULW_ALPHA, AC_SRC_ALPHA)`.
5. **Cache a rendered bitmap per profile**, so switching weapons only calls `UpdateLayeredWindow` and never re-rasterizes. Hiding uses `ShowWindow(SW_HIDE)`.
6. Topmost keep-alive: a `SetTimer` every ~2 s calls `SetWindowPos(HWND_TOPMOST, … SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE)`.
7. Handle `WM_DISPLAYCHANGE` and `WM_DPICHANGED`: re-center and re-render the cache.

### Input hook rules
- Hooks are installed on the overlay's UI thread, which already runs `GetMessageW`.
- The callback must do almost nothing: read the vk/button, `PostMessageW` a custom message to the overlay window, then `CallNextHookEx`. Windows silently removes slow hooks, so the callback must never do I/O, allocate or lock.
- Ignore injected events (`LLKHF_INJECTED` / `LLMHF_INJECTED`).
- Foreground exe: refresh on `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` and cache it. Never query it on every keypress.

---

## 8. Config (`%APPDATA%\Rusticle\config.toml`)

> Since the Volt redesign the file is `version = 2`: each profile holds
> `[[profiles.layers]]` (see §4.1) instead of the fixed cross/dot/circle/
> square/image tables below, and Saved crosshairs carry `saved = true`. A
> version 1 file is upgraded on first start and the original is kept once as
> `config.v1.bak.toml`. The example below is the v1 layout.

```toml
version = 1
default_profile = "Classic Dot"
display_mode = "overlay"   # "overlay" | "gamebar"
hide_from_capture = false
start_with_windows = false
monitor = "primary"

[hotkeys]
toggle_visible = "F8"
next_profile = "F9"
open_settings = "F10"

[aim_action]
enabled = true
button = "MouseRight"
action = "switch"          # "hide" | "switch"
switch_to = "Micro Dot (ADS)"
mode = "hold"              # "hold" | "toggle"
only_in_games = true

[[game_rules]]
name = "Fortnite"
enabled = true
exes = ["FortniteClient-Win64-Shipping.exe"]
track_mouse_wheel = false
bindings = [
  { key = "1", profile = "Shotgun Ring" },
  { key = "2", profile = "Cross + Dot (AR)" },
  { key = "3", profile = "Thin Cross (SMG)" },
  { key = "4", profile = "Classic Dot" },
  { key = "5", profile = "Classic Dot" },
  { key = "F", profile = "__hidden__" },
]

# On first run, profiles are created from the preset library (§4.2.1).
# Example of one stored profile:
[[profiles]]
name = "Cross + Dot (AR)"
offset = [0, 0]
antialias = true
  [profiles.cross]
  enabled = true
  length = 4
  thickness = 2
  gap = 3
  arms = { top = true, bottom = true, left = true, right = true }
  color = "#00FF00FF"
  outline = { enabled = true, thickness = 1, color = "#000000FF" }
  [profiles.dot]
  enabled = true
  radius = 1
  color = "#00FF00FF"
  [profiles.circle]
  enabled = false
  radius = 10
  thickness = 1
  color = "#FFFFFFFF"
  [profiles.square]
  enabled = false
  size = 16
  thickness = 1
  color = "#B026FFFF"
  [profiles.image]
  enabled = false
  path = ""
  scale = 1.0
```

Rules:
- If the file is missing or invalid, fall back to defaults, log the problem, and show a tray notification. Never crash.
- Always save atomically: write `.tmp`, then rename it.
- The `version` field enables future migrations.

---

## 9. Phases

Claude Code: do one phase at a time. Don't start the next phase until every ✅ in the current one passes. After each phase, run `cargo fmt`, `cargo clippy -- -D warnings` and `cargo test`, then tick the boxes in this file.

### Phase 0: Scaffold
- [x] Workspace (`core`, `app`), release profile, CI workflow (fmt, clippy, test on `windows-latest`)
- ✅ `cargo build --release` works and CI is green

### Phase 1: Crosshair on screen
- [x] Layered click-through topmost window with a hardcoded cross
- ✅ Visible over a borderless window; clicks pass through; not in Alt+Tab or the taskbar; ~0% CPU

### Phase 2: Config + renderer
- [x] `core::config` (serde, defaults, validation), `core::render` with all shapes (cross, dot, circle, square), outline, AA toggle and PNG
- [x] `core::presets` with all 12 presets from §4.2.1 + the default Fortnite game rule; first run creates profiles from them
- [x] Hot reload via the named event plus file change
- [x] Unit tests: bounding box, center pixel, symmetry, outline, scaling at 100/125/150/200%, every preset fits 64×64
- ✅ Editing the TOML by hand updates the crosshair in < 1 s; a broken file doesn't crash the app; all presets look right on screen

### Phase 3: Tray, single instance, hotkeys
- [x] Tray menu, named mutex, second launch opens settings mode (it can be a stub window for now)
- [x] Passive low-level hooks + global hotkeys
- ✅ Hotkeys work while a game has focus; the hook never blocks input

### Phase 4: Switcher logic (weapon crosshairs + aim action)
- [x] `core::switcher` pure state machine + thorough unit tests (slot keys, wheel tracking, aim action hide/switch with hold/toggle, foreground filtering, `__hidden__`)
- [x] Foreground-exe tracking via WinEvent hook
- [x] Per-profile bitmap cache
- ✅ In Fortnite (or a test exe renamed to match), keys 1–5 switch crosshairs instantly; right-click swaps to the ADS dot (or hides, if set); nothing happens when another app is focused

### Phase 5: Settings app (egui)
- [x] Tabs: Designer (live preview), Profiles (preset library with thumbnails, share codes), Games (rules, "press a key to bind"), General (display mode, aim action, capture, autostart, hotkeys, monitor)
- [x] Atomic save + signal the overlay
- ✅ Every feature in §4 is toggleable from the UI; closing settings keeps the overlay under 10 MB

### Phase 5b: Simple settings page + logo (added after Phase 7 user testing)
- [x] `core::simple`: looks (preset × 8 colours × Small/Medium/Big), detection, targets (Main, slots 1–5, Pickaxe), slot and aim switches, `show_crosshair`
- [x] Simple page first; old tabs behind "More settings ›"; overlay obeys the ON/OFF switch
- [x] App logo: exe icon (rc.exe via build.rs, no new crate), window and tray icon
- ✅ A 10-year-old can change the crosshair, its colour and size, and turn weapon slots on/off without help

### Phase 6: Robustness
- [x] Multi-monitor, DPI and display changes; topmost keep-alive; exclude-from-capture; autostart; rotating log file
- ✅ Changing resolution or unplugging a monitor re-centers correctly; with capture exclusion on, OBS doesn't show the crosshair

### Phase 7: Fullscreen Checker (display mode A in Fullscreen)
- [x] `fullscreen.rs`: read global FSO + per-exe compatibility flags (HKCU + HKLM), find Fortnite's folder
- [x] Checker UI in Settings → General with green/red items, "Fix" (confirm dialog, backup, elevated `--fix-fullscreen` for HKLM), "Undo"
- [x] Exclusive-fullscreen warning via `SHQueryUserNotificationState` (once per session)
- ✅ Test matrix in Fortnite **Fullscreen** with DX11, DX12 and Performance mode: crosshair visible with Windows defaults; after enabling "Disable fullscreen optimizations" on the exe, the Checker shows red, and "Fix" makes the crosshair visible again after a Fortnite restart. Record results in README.

### Phase 8: Game Bar widget (display mode B)
> **Deferred (2026-12-18, user's choice).** The SDK (Microsoft.Gaming.XboxGameBar 7.3) has pinning, click-through and opacity (all user-controlled, read-only for the widget), but no official source confirms that pinned widgets show over *exclusive* fullscreen games, and Fortnite's Fullscreen already works with mode A when fullscreen optimizations are on. Before building it, test with the built-in Performance widget pinned in a game with "Disable fullscreen optimizations" ticked. The settings window no longer offers Game Bar mode; a config with `display_mode = "gamebar"` uses the overlay.
- [ ] C# UWP widget with the Xbox Game Bar Widget SDK: transparent, click-through, pinnable, no chrome; shows the PNG for the active profile
- [ ] MSIX package containing full-trust `rusticle.exe` + widget; App Service connection; PNG export to LocalFolder
- [ ] Settings: display mode switch + "How to pin the widget (Win+G)" tutorial
- ✅ In a true exclusive-fullscreen DirectX game, the crosshair shows; slot keys and aim action still switch it instantly; the overlay window stays hidden in this mode

### Phase 9: Release (Windows)
- [x] Portable `.zip` (exe + README + LICENSE). Overlay mode only.
- [x] MSI via `cargo-wix` + WiX 3.14 (fetched by `packaging/build.ps1`, checksum-pinned): per-user install (no admin), Start menu + desktop shortcuts, uninstall from Settings → Apps. Overlay mode only.
  - Changed: instead of an autostart checkbox, the last page has "Start Rusticle now". "Start with Windows" stays an in-app setting, because the overlay keeps the Run key in sync with `config.toml` and would undo an installer-written value.
- [ ] **MSIX** (full version with Game Bar widget). Deferred with Phase 8. It must be signed: a self-signed cert for testing; for public release use the Microsoft Store (which signs it) or a real code-signing cert.
- [x] winget manifests in `packaging/winget/` (point at the MSI; filled in per release by `build.ps1`) + instructions to submit to `microsoft/winget-pkgs`
- [x] `release.yml` builds zip + msi on a `v*` tag (tag must match Cargo.toml) and attaches them, the checksums and the winget manifests to a **draft** GitHub Release. CI also builds the packages on every PR.
- [x] README: features, preset gallery (rendered by `cargo run -p rusticle-core --example preset_gallery`), install options, display modes + Fullscreen Checker, safety section from §3, performance table
  - [x] Settings-window screenshot (`docs/settings.png`, fresh config; debug build with `RUSTICLE_SHOT_DIR`, then `tools/shot_to_png.py`)
  - [x] Comparison with other crosshair apps (features only, from their own pages; no side-by-side measuring)
- [x] Exe version info (name, version, description) generated from Cargo.toml by `build.rs`
- [x] **v0.1.0 published** (2026-12-18). Downloaded from the release on the user's PC: hashes match `SHA256SUMS.txt`, `winget validate` passes, the MSI installs silently without admin, runs (2.3 MB private, 0 ms CPU over 10 s idle) and uninstalls cleanly (settings kept).
- [ ] Submit v0.1.0 to `microsoft/winget-pkgs` (manifests validated; see `packaging/winget/README.md`)
- Note: unsigned exes trigger SmartScreen warnings. Look into free code signing for open source (e.g. SignPath Foundation).
- ✅ A fresh Windows VM can install from every method; the performance numbers are recorded

### Phase 10: Linux (postponed)
Postponed by the user's decision (2026-12-18): only worth building if the Windows version gets a real following.
- [ ] Keep `core` unchanged; add a `platform` trait in `app` (window, input, foreground, tray)
- [ ] X11 first: override-redirect ARGB window + XShape input passthrough; input through XInput2 raw events (read-only)
- [ ] Wayland: `wlr-layer-shell` (works on wlroots compositors and KDE). GNOME doesn't support layer-shell, so document that limit.
- [ ] Foreground-game detection is limited on Wayland, so weapon switching there may need manual hotkeys
- ✅ Works on Steam Deck desktop mode / KDE

### Phase 11: Volt redesign (2026-12-18)
Plan: `docs/superpowers/plans/2026-12-18-volt-redesign.md`.
- [x] Stage A: layer model, config v2 with v1 migration and backup, renderer for the new shapes and glow, `RUS2-` share codes (old crosshairs proven pixel-identical against the frozen v1 renderer)
- [x] Stage B: 103 presets in six categories (incl. "Locked Chevron"), look rules (colour, S/M/L, glow, outline), picker with Cancel, Saved crosshairs
- [x] Stage C: Volt theme, Lilita One, motion helpers (respect "Animation effects"), widgets, shell and the six pages
- [x] Stage D: overlay review (no changes needed), measurements (exe 4.83 MB; 4.61 MB from 0.2.1 with the C runtime linked in, overlay 2.2 MB private with a glowing crosshair and 30 Saved, 0 ms idle CPU, startup 40–110 ms), README and docs
- ✅ Old configs and share codes keep working; every preset renders at 1× and 2×; all four checks green on Windows
- [x] **v0.2.0 published** (2026-12-18): https://github.com/mazen-elmetwaly/rusticle/releases/tag/v0.2.0. Checked on the PC: hashes match `SHA256SUMS.txt`, `winget validate` passes, the MSI installs without admin, runs 0.2.0 (2.1 MB private) and uninstalls cleanly (settings kept).
- [x] **v0.2.1 published** (2026-12-18): 0.2.0 with the C runtime linked in (0.2.0 and 0.1.0 need the Visual C++ Redistributable, which winget's validation machines lack). Checked on the PC: hashes, no `VCRUNTIME140.dll` import, `winget validate`, MSI install/run (2.1 MB private)/uninstall.
- [ ] winget: PR https://github.com/microsoft/winget-pkgs/pull/510557 now carries 0.2.1 (0.1.0 files replaced). Waiting for the user to sign Microsoft's CLA on the PR, then validation and a moderator

---

## 10. Measuring performance
- **RAM:** Task Manager → Details → Memory (active private working set); also check Process Explorer peak working set
- **CPU:** Process Explorer over 60 s idle, then over 60 s of pressing 1–5 rapidly
- **Comparison:** run the same tests with other popular crosshair apps and put the table in the README

## 11. Coding rules for Claude Code
- Target `x86_64-pc-windows-msvc`, Windows 10 1809+ / Windows 11.
- `unsafe` is only allowed in `app/src/overlay/*`, wrapped in small safe functions with a `// SAFETY:` comment.
- The only non-Rust code is the C# Game Bar widget in `widget/`. Keep it minimal: display a PNG and listen for App Service messages; no logic.
- No `unwrap()` / `expect()` in runtime paths.
- Keep dependencies minimal; justify every new crate in the commit message.
- License: MIT (or the user's choice). Add a LICENSE file in Phase 0.
- UI language: English only.

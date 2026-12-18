<p align="center">
  <img src="docs/readme/banner.png" alt="Rusticle: the tiny crosshair overlay for Windows 10 and 11. 103 crosshairs, about 2 MB of memory, 0% idle CPU, and it never touches the game.">
</p>

<p align="center">
  <a href="https://github.com/mazen-elmetwaly/rusticle/releases/latest"><img src="docs/readme/download.png" width="300" alt="Download for Windows"></a>
</p>

<p align="center">
  <a href="https://github.com/mazen-elmetwaly/rusticle/releases/latest"><img src="https://img.shields.io/github/v/release/mazen-elmetwaly/rusticle?style=flat-square&color=C8FF3D&labelColor=17171C&label=version" alt="Latest version"></a>
  <a href="https://github.com/mazen-elmetwaly/rusticle/releases"><img src="https://img.shields.io/github/downloads/mazen-elmetwaly/rusticle/total?style=flat-square&color=C8FF3D&labelColor=17171C" alt="Downloads"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-C8FF3D?style=flat-square&labelColor=17171C" alt="Windows 10 and 11">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-C8FF3D?style=flat-square&labelColor=17171C" alt="MIT license"></a>
</p>

<p align="center">
  <b>A free crosshair for any game.</b> Pick one of 103 styles, or design your own.<br>
  It's a separate, click-through window on top of the game: it never touches the game itself.
</p>

## Start in 30 seconds

1. **Download** `rusticle-<version>-x64.msi` from the [latest release](https://github.com/mazen-elmetwaly/rusticle/releases/latest) and open it. No admin needed.
2. **Start Rusticle.** A crosshair appears in the middle of your screen.
3. **Pick your crosshair:** press **F10** (or double-click the Rusticle shortcut again), click a tile, then **Use this crosshair**.

That's it. **F8** shows or hides the crosshair at any time.

<p align="center"><img src="docs/settings.png" width="588" alt="The Rusticle settings window: a sidebar of pages, a grid of crosshair tiles with category chips and search, and a side panel with a live preview, colours, sizes, Glow and Outline"></p>

## Why Rusticle

- 🎯 **103 crosshairs**: Dots, crosses, scope rings, T-shapes, arrows and glowing neon styles. Any colour, three sizes, glow and outline.
- 🛠️ **Make your own**: The Designer stacks up to 8 layers (cross, dot, ring, square, brackets, chevrons, arrows or your own PNG) and shares them as short codes.
- 🔫 **Per-weapon crosshairs**: In Fortnite, keys 1–5 and the pickaxe can each have their own crosshair, plus a tiny dot while aiming.
- 🪶 **Featherweight**: About 2 MB of memory and no CPU while nothing changes. No render loop.
- 🛡️ **Plays it safe**: No injection, no memory reading, no screen capture, no input sending. [Details below](#safety-and-anti-cheat).
- 💸 **Free and open source**: MIT licensed, written in Rust.

## Crosshairs

103 built-in crosshairs in six groups, drawn by Rusticle's own renderer. Any
of them can be recoloured, made smaller or bigger, and given a glow or an
outline; the hearted ones go in **Saved**. The Designer builds your own from
up to 8 layers (cross, dot, ring, square, brackets, chevrons, arrows, or your
own PNG).

| Dot | Cross |
|---|---|
| <img src="docs/presets/dot.png" width="400"> | <img src="docs/presets/cross.png" width="400"> |
| **Circle** | **T-Shape** |
| <img src="docs/presets/circle.png" width="400"> | <img src="docs/presets/tshape.png" width="400"> |
| **Arrow** | **Glow** |
| <img src="docs/presets/arrow.png" width="400"> | <img src="docs/presets/glow.png" width="400"> |

Shown at 200 % display scale. Regenerate with
`cargo run -p rusticle-core --example preset_gallery -- docs/presets`.

## Using it

The other pages:

- **Weapon slots:** in Fortnite, keys 1–5 and the pickaxe (F) can each have
  their own crosshair. Click a slot to choose its crosshair. Only works while
  Fortnite is the active window, so typing in Discord doesn't switch anything.
  Also here: **Tiny dot while aiming** (hold right-click in a game).
- **Designer:** exact sizes and gaps, layers, glow, your own PNG image, share
  codes (`RUS2-…`; old `RUS1-…` codes still import).
- **Position & Size:** move the crosshair off centre, pick the monitor,
  follow Windows display scaling.
- **Keybinds:** hotkeys and the aim button.
- **Settings:** start with Windows, hide from recordings, game rules, and the
  Fullscreen check.

Default hotkeys: **F8** show/hide the crosshair, **F9** next crosshair,
**F10** open settings.

Animations follow Windows: with **Animation effects** off (Settings →
Accessibility → Visual effects) everything appears instantly.

Upgrading from 0.1.0: your crosshairs, weapon slots and hotkeys are kept. The
old settings file is saved once as `%APPDATA%\Rusticle\config.v1.bak.toml`.

## Safety and anti-cheat

Rusticle never:

- opens a handle to a game, or reads or writes its memory
- injects DLLs or hooks DirectX, Vulkan or OpenGL
- blocks, changes, delays or sends keyboard or mouse input (no macros, no automation)
- reads pixels from the screen (no screen capture, no HUD detection)
- touches game files

What it does:

- shows a separate transparent, click-through, always-on-top window
- watches key and mouse button presses passively (the same way Discord
  push-to-talk and OBS hotkeys do) and always passes them on untouched
- reads the name of the active window's program (for example
  `FortniteClient-Win64-Shipping.exe`) so weapon crosshairs only work in that game

Overlays like this are widely used, but no tool can promise a game won't
change its rules. **Some tournaments ban crosshair overlays.** Following each
game's rules is up to you.

## Fullscreen games

Rusticle draws a normal window on top of the game, so it works when the game
runs in **Windowed**, **Windowed Fullscreen** (borderless), or **Fullscreen
with Windows' fullscreen optimizations on**. That last one is the Windows
default, and it's how Fortnite's Fullscreen mode (DirectX 11, DirectX 12 and
Performance) shows overlays.

If the crosshair disappears in fullscreen, fullscreen optimizations are
probably turned off for the game. Open the **Settings** page →
**Fullscreen** → **Check fullscreen**. It reads only Windows settings (never the game's files)
and shows what is off. **Fix…** asks first, saves a backup, and **Undo fixes**
puts everything back. Rusticle also shows one tray notification if it sees a
game in true exclusive fullscreen.

A second display mode using an official Xbox Game Bar widget (for true
exclusive fullscreen) is planned but not built yet; nobody has confirmed that
pinned widgets show over exclusive-fullscreen games.

## Install options

Download from the [latest release](https://github.com/mazen-elmetwaly/rusticle/releases/latest):

| Download | What it is |
|---|---|
| `rusticle-<version>-x64.msi` | Installer. Installs for your user only (no admin needed), adds Start menu and desktop shortcuts, and uninstalls from Windows Settings → Apps. |
| `rusticle-<version>-portable.zip` | Just `rusticle.exe`. Unzip anywhere and run it. Settings are kept in `%APPDATA%\Rusticle`. |

`winget install MazenElmetwaly.Rusticle` is coming once Microsoft accepts the package.

**Windows SmartScreen:** Rusticle isn't code-signed yet, so Windows may say
"Windows protected your PC" the first time. Click **More info → Run anyway**.
Check the download against `SHA256SUMS.txt` on the release page if you want to
be sure it's the real file.

<details>
<summary><b>Performance</b></summary>

Measured during development on the author's PC (Windows 11) with the
release build; settings window closed.

| | Target | Measured |
|---|---|---|
| Memory (private working set) | < 10 MB | 2.2 MB with a glowing crosshair and 30 Saved ones |
| CPU while idle | ~0 % | 0 ms of CPU over 10 s |
| Startup to crosshair visible | < 200 ms | 40–110 ms |
| `rusticle.exe` size | < 5 MB | 4.61 MB (most of it is the settings window) |

Why it's light: the crosshair is drawn once into a small bitmap and shown with
a layered window, so there's no render loop. The settings window (egui) is a
separate process that only runs while it's open.

</details>

<details>
<summary><b>Compared with other crosshair apps</b></summary>

From each app's own store or project page, December 2026. Prices change;
check the store.

| | Rusticle | [Crosshair X](https://store.steampowered.com/app/1366800) | [HudSight](https://store.steampowered.com/app/1477830) | [CrossOver](https://github.com/lacymorrow/crossover) |
|---|---|---|---|---|
| Price | Free | Paid (Steam) | Paid (Steam) | Free |
| Source code | Open source (MIT) | Closed | Closed | Source-available ([FSL-1.1](https://github.com/lacymorrow/crossover/blob/master/LICENSE), becomes MIT two years after each release) |
| Built with | Rust, plain Win32 window | — | — | Electron (a bundled web browser) |
| True exclusive fullscreen | No (borderless and Windows' fullscreen optimizations only) | Yes, through an Xbox Game Bar widget | Yes, through game hooks, a Game Bar widget or its own "Real Overlay" mode | — |
| Hooks into the game | Never | Not stated | Optional (its hook mode) | Not stated |
| Different crosshair per weapon key | Yes (Fortnite, built in) | — | — | — |

"—" means the page doesn't say. Rusticle's memory and CPU numbers are in the
table above; the others haven't been measured side by side.

</details>

<details>
<summary><b>Building from source</b></summary>

Needs Windows 10 1809+ or 11, [Rust](https://rustup.rs) (the toolchain in
`rust-toolchain.toml` installs itself) and the Visual Studio Build Tools with
the C++ workload (for the MSVC linker and the Windows SDK).

```powershell
cargo build --release          # target\release\rusticle.exe
cargo test --workspace
.\packaging\build.ps1          # dist\: portable zip, MSI, checksums, winget manifests
```

`packaging\build.ps1` downloads WiX 3.14 and cargo-wix into `target\tools`
the first time; nothing is installed system-wide. Pushing a `v<version>` tag
that matches `Cargo.toml` runs the same script on GitHub Actions and drafts a
release with the files attached.

Layout: `crates/core` holds all the logic (config, renderer, presets, share
codes, weapon switching) with no Windows code, so it's tested on any OS.
`crates/app` is the Windows app. See `PLAN.md` for the full design.

</details>

## License

MIT. See [LICENSE](LICENSE).

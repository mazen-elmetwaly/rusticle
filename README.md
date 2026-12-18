# Rusticle

A tiny crosshair overlay for Windows 10 and 11, written in Rust.

Rusticle puts a crosshair in the middle of your screen, on top of your game.
It's a separate, click-through window: it never touches the game itself.

- **Simple:** pick a crosshair, a colour and a size on one screen.
- **Light:** about 1–2 MB of memory while it runs, and no CPU while nothing changes.
- **Weapon crosshairs (optional):** in Fortnite, keys 1–5 and the pickaxe can each have their own crosshair.
- **Free and open source** (MIT).

## Crosshairs

Twelve built-in crosshairs, drawn by Rusticle's own renderer. Every one comes
in 8 colours and 3 sizes, always with a thin black outline so it shows up on
any background.

<table>
<tr>
<td align="center"><img src="docs/presets/dot_classic.png" width="120"><br>Classic Dot</td>
<td align="center"><img src="docs/presets/dot_big.png" width="120"><br>Big Dot</td>
<td align="center"><img src="docs/presets/dot_micro.png" width="120"><br>Micro Dot</td>
<td align="center"><img src="docs/presets/cross_static.png" width="120"><br>Static Cross</td>
<td align="center"><img src="docs/presets/cross_thin.png" width="120"><br>Thin Cross</td>
<td align="center"><img src="docs/presets/cross_dot.png" width="120"><br>Cross + Dot</td>
</tr>
<tr>
<td align="center"><img src="docs/presets/t_shape.png" width="120"><br>T-Shape</td>
<td align="center"><img src="docs/presets/button.png" width="120"><br>Button</td>
<td align="center"><img src="docs/presets/locked_on.png" width="120"><br>Locked On</td>
<td align="center"><img src="docs/presets/shotgun_ring.png" width="120"><br>Shotgun Ring</td>
<td align="center"><img src="docs/presets/square.png" width="120"><br>Square</td>
<td align="center"><img src="docs/presets/zb_bright.png" width="120"><br>Zero Build Bright</td>
</tr>
</table>

Shown at 300 % display scale. Regenerate with
`cargo run -p rusticle-core --example preset_gallery -- docs/presets`.

## Install

Download from the [latest release](https://github.com/mazen-elmetwaly/rusticle/releases/latest):

| Download | What it is |
|---|---|
| `rusticle-<version>-x64.msi` | Installer. Installs for your user only (no admin needed), adds Start menu and desktop shortcuts, and uninstalls from Windows Settings → Apps. |
| `rusticle-<version>-portable.zip` | Just `rusticle.exe`. Unzip anywhere and run it. Settings are kept in `%APPDATA%\Rusticle`. |

winget support is planned (`winget install MazenElmetwaly.Rusticle`) once the
package is accepted.

**Windows SmartScreen:** Rusticle isn't code-signed yet, so Windows may say
"Windows protected your PC" the first time. Click **More info → Run anyway**.
Check the download against `SHA256SUMS.txt` on the release page if you want to
be sure it's the real file.

## Using it

1. Start **Rusticle**. A crosshair appears in the middle of your main screen,
   and the Rusticle icon appears in the tray (bottom right).
2. Open the settings: double-click the Rusticle shortcut again, or right-click
   the tray icon → **Open Settings**.
3. Pick a crosshair, a colour and a size. The crosshair on screen changes right
   away; there's nothing to save.

<p align="center"><img src="docs/settings.png" width="588" alt="The Rusticle settings page: crosshair preview, 12 crosshair tiles, 8 colours, Small / Medium / Big, and two switches"></p>

The settings page also has two switches:

- **A different crosshair for each weapon:** in Fortnite, pressing 1–5 or F
  (pickaxe) switches to that slot's crosshair. Pick which one you're changing
  with the Main / 1–5 / Pickaxe buttons. Only works while Fortnite is the
  active window, so typing in Discord doesn't switch anything.
- **Tiny dot while aiming:** while you hold right-click in a game, the
  crosshair becomes a small dot.

Everything else (exact sizes and gaps, your own PNG image, share codes, other
games, hotkeys, monitor choice, hiding the crosshair from recordings, starting
with Windows) is under **More settings**.

Default hotkeys: **F8** show/hide the crosshair, **F9** next crosshair,
**F10** open settings. Change or clear them in More settings → General.

## Fullscreen games

Rusticle draws a normal window on top of the game, so it works when the game
runs in **Windowed**, **Windowed Fullscreen** (borderless), or **Fullscreen
with Windows' fullscreen optimizations on**. That last one is the Windows
default, and it's how Fortnite's Fullscreen mode (DirectX 11, DirectX 12 and
Performance) shows overlays.

If the crosshair disappears in fullscreen, fullscreen optimizations are
probably turned off for the game. Open More settings → General →
**Check fullscreen**. It reads only Windows settings (never the game's files)
and shows what is off. **Fix…** asks first, saves a backup, and **Undo fixes**
puts everything back. Rusticle also shows one tray notification if it sees a
game in true exclusive fullscreen.

A second display mode using an official Xbox Game Bar widget (for true
exclusive fullscreen) is planned but not built yet; nobody has confirmed that
pinned widgets show over exclusive-fullscreen games.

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

## Performance

Measured during development on the author's PC (Windows 11) with the
release build; settings window closed.

| | Target | Measured |
|---|---|---|
| Memory (private working set) | < 10 MB | 1.2–1.4 MB |
| CPU while idle | ~0 % | 0 ms of CPU over 10 s |
| Startup to crosshair visible | < 200 ms | 30–41 ms warm, 117–244 ms cold |
| `rusticle.exe` size | < 5 MB | about 4.9 MB (most of it is the settings window) |

Why it's light: the crosshair is drawn once into a small bitmap and shown with
a layered window, so there's no render loop. The settings window (egui) is a
separate process that only runs while it's open.

## Compared with other crosshair apps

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

## Building from source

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

## License

MIT. See [LICENSE](LICENSE).

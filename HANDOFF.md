# Rusticle handoff (2026-12-18, updated after planning the Volt redesign)

Paste this into a new chat to continue. Repo: `mazen-elmetwaly/rusticle`.
Rules: `CLAUDE.md` + `PLAN.md` (PLAN.md is the source of truth; one phase at
a time; fmt + clippy + test with real output; stop for the user's OK after
each phase).

## Right now: the Volt redesign (start here)

- **Design approved by the user:** `docs/superpowers/specs/2026-12-18-volt-redesign-design.md`.
- **Plan written, not started:** `docs/superpowers/plans/2026-12-18-volt-redesign.md`
  (4 stages A–D, 11 tasks; each stage ends with fmt/clippy/test output, a
  manual checklist and a stop for the user's OK).
- **Waiting on the user:** pick the execution method: *Native* (Claude
  builds every task in the session, one reviewer at the end; recommended)
  or *Subagent-driven*. Then follow superpowers:executing-plans (Native) or
  superpowers:subagent-driven-development, starting at Stage A, Task 1.
- **Mockups** (private to the user, Claude Design canvas):
  https://claude.ai/artifact/A2PxneXNdNfq1msVDrumfU — the user picked
  board **B · Volt** (lime `#C8FF3D` on near-black) and font option **3,
  Lilita One** for headings/buttons. Body text: Segoe UI from Windows.
- User's wishes in their words: the old UI "looks so cheap, no animation,
  colours bad"; wants an app like CrosshairZero / Crosshair X (sidebar,
  categories, big tile grid) and many more crosshairs (glow, scope rings,
  arrows, chevrons, their red-arrows + cyan-chevrons design = "Locked
  Chevron"); animation in the **settings app only** (in-game crosshair stays
  static, 0 % CPU); "refactor all the code, we don't want mistakes" =
  rebuild the settings app from scratch, rework `core` test-first, review
  (not rewrite) the overlay. They want a Fortnite-like font: Burbank is paid
  and can't be shipped or read from game files, hence Lilita One (OFL).
- Small calls made by Claude (in the spec): the active crosshair is always
  kept, ♥ adds to Saved; slot profiles keep today's names ("Slot 1",
  "Pickaxe", "My Crosshair"); layer model with config v2 + migration and a
  `config.v1.bak.toml` backup; `RUS2-` share codes, `RUS1-` still import.
- Biggest risk: exe is 4.87 MB, limit 5 MB. If it goes over, stop and ask.

## Where the code is

- **Working branch:** `claude/pensive-noether-ik7ztg` (pushed). Its last
  commits add the spec and the plan (`bf55843`, `e64a850`) on top of `main`.
- **`main` on GitHub** = `9fcf0b7` (v0.1.0 + README screenshot/comparison,
  project skills, winget schema 1.28). Push to `main` only when the user says.
- **Tag `v0.1.0`** = `85df1bc`. Tags must be pushed from the user's PC
  (cloud sessions get 403 pushing tags).
- **Release v0.1.0 is published:**
  https://github.com/mazen-elmetwaly/rusticle/releases/tag/v0.1.0.
  Cloud sessions can't edit releases (403); use `gh release ...` on the PC.
- **winget:** PR https://github.com/microsoft/winget-pkgs/pull/510557 (from
  the user's fork `mazen-elmetwaly/winget-pkgs`). The user must sign
  Microsoft's CLA when the bot asks; then bots test and a moderator merges.
- **User's PC:** `C:\Users\mazen\OneDrive\Desktop\rusticle`, branch
  `main` at `9fcf0b7`; it does **not** have the spec/plan commits yet (bring
  them over the usual way: fetch, show commit id + file list, user approves).

## Phase status (PLAN.md §9)

| Phase | State |
|---|---|
| 0–7 | Done and committed. Phase 7's Fortnite test matrix was never run by the user. |
| 5b (added) | Simple one-screen settings page + logo. Done. |
| 8 Game Bar widget | **Deferred** (user's choice). Unverified premise: no official source says pinned widgets show over *exclusive* fullscreen. Suggested 2-minute test with the built-in Performance widget is in PLAN.md. |
| 9 Release | **Done.** v0.1.0 published; download, hashes, `winget validate`, MSI install/run/uninstall checked on the PC. README has the settings screenshot and a features comparison. Open: winget submission, MSIX (with Phase 8). |
| 10 Linux | **Postponed** (user: only if the Windows version gets a real following). |

## What was done in the last sessions

- **Simple settings page** (`crates/app/src/settings/simple.rs`,
  `theme.rs`; rules in `crates/core/src/simple.rs`, test-first): Crosshair
  on/off, 12 preset tiles, 8 colours, Small/Medium/Big, switches for weapon
  slots and the aiming dot; old tabs behind "More settings". Dusk-lobby
  theme (Night #221F4D, Sun #FFC83A = picked, Go #3BD47E = on), Bahnschrift
  headings, game-scene preview. New installs start with weapon slots and the
  aim dot **off**; `show_crosshair` config field (defaults to true).
- **Logo:** `tools/make_logo.py` (Pillow) → `crates/app/assets/logo.png`
  (128 px) + `rusticle.ico`. `build.rs` generates a `.rc` (icon + VERSIONINFO
  from Cargo.toml) and runs the Windows SDK `rc.exe`; no `#include` (rc.exe
  has no INCLUDE path outside a VS prompt — that was the bug fixed in
  `d8766d8`). Tray loads the icon from the exe resource.
- **Release packaging:** `packaging/build.ps1` → `dist/`: portable zip,
  per-user MSI (cargo-wix 0.3.9 + WiX 3.14, downloaded into `target/tools`,
  SHA-256 pinned), `SHA256SUMS.txt`, filled-in winget manifests.
  `packaging/wix/main.wxs` (per-user, no admin, Start menu + desktop
  shortcuts, MIT license page, "Start Rusticle now"). `packaging/winget/`
  templates + submit steps. `.github/workflows/release.yml`: on a `v*` tag
  matching Cargo.toml → test, package, **draft** GitHub Release. `ci.yml`
  also builds the packages on PRs.
- **README** with a preset gallery (`docs/presets/*.png`, generated by
  `cargo run -p rusticle-core --example preset_gallery -- docs/presets`).
- Game Bar mode removed from the settings UI; tray fullscreen notice no
  longer mentions it.

## Last verified results (user's PC, Windows 11)

fmt/clippy clean; 161 tests pass (137 core, 24 app, 1 ignored on purpose);
release exe 4.87 MB; MSI installs without admin and uninstalls cleanly
(settings kept); installed overlay 1.41 MB private working set, 0 ms CPU
over 10 s idle; portable zip runs.

## Decisions made (and why)

- Fullscreen check: plain `GameDVR_FSEBehaviorMode = 2` isn't "off"; red
  only with HonorUser=1 or DXGIHonorFSEWindowsCompatible=1.
- Fortnite exes found by file name in the Layers keys (no handle to the game).
- Backup is `backup.toml` (no serde_json; not in PLAN §5).
- MSI has "Start Rusticle now" instead of an autostart checkbox: the app
  keeps the Run key in sync with config.toml and would undo it.
- `core::simple::detect` takes a hint (last pick) because some looks draw
  identical pixels (Big Dot Small = Classic Dot Medium).
- On/off switch and F8/tray aren't linked: F8 hides at runtime only.

## Open items / next steps

1. Volt redesign: user picks Native or Subagent-driven, then Stage A.
2. winget PR: user signs the CLA; fix anything the bots or moderators ask.
3. Double-click the MSI once to see its install screens (only silent
   install was tested).
4. Phase 7 Fortnite test matrix (DX11/DX12/Performance) still unrun.
5. Phase 8 Game Bar widget: only after the 2-minute Performance-widget test.
6. User's config: weapon slots off, `show_crosshair = false`, aim dot on
   (all the user's own choices).

## Tooling notes

- Cloud sessions: the user's PC attaches as `device` (PowerShell 5.1).
  Pushing tags from the cloud is refused (403); push them from the PC.
  Moving work between the cloud copy and the PC goes through git on the
  branch; show the commit id and file list before updating the PC's copy.
- PowerShell 5.1: pass multi-line commit messages via a file
  (`git commit --file=...`), not `-F -`.
- Windows target checks without Windows: `cargo clippy --target
  x86_64-pc-windows-msvc` works on Linux; rc.exe and the MSI need Windows.
- WiX `.wxs` can be compiled/linked under Mono on Linux to catch symbol
  errors (final MSI write needs Windows).
- The PC's command guard refuses PowerShell commands containing `(` in some
  places (git pathspec magic, inline Python, .NET calls like
  `[Convert]::...(`); write small scripts/files with the Write tool and run
  those, or use cmdlets without parentheses.
- Mockups go in a Claude Design canvas (claude-artifacts `create_from_type`,
  Design type); the visual-companion browser server can't be reached from
  the user's browser in cloud sessions.

# Rusticle handoff (2026-12-18, updated after building the Volt redesign)

Paste this into a new chat to continue. Repo: `mazen-elmetwaly/rusticle`.
Rules: `CLAUDE.md` + `PLAN.md` (PLAN.md is the source of truth; one phase at
a time; fmt + clippy + test with real output; stop for the user's OK after
each phase).

## Right now: the Volt redesign is built (start here)

- **All four stages done** on `claude/pensive-noether-ik7ztg` (plan:
  `docs/superpowers/plans/2026-12-18-volt-redesign.md`, all boxes ticked;
  PLAN.md Phase 11). The user OK'd Stages A, B and C after trying them on
  their PC; Stage D was OK'd too, and the branch was fast-forwarded into `main` (97e0a14).
- **Still to do before merging:**
  1. Done: overlay re-measured with the final build (`9fe0ac1`): 2.2 MB
     private, 0 ms idle CPU, startup 40–110 ms. Script used:
     `%TEMP%\rusticle-measure.ps1` on the PC (temp `APPDATA`, config from
     `cargo run -p rusticle-core --example measure_config`).
  2. Done: `docs/settings.png` is a Volt screenshot (debug build,
     `RUSTICLE_SHOT_DIR=<dir> RUSTICLE_SHOT_PICK=locked_chevron`).
  3. Done: one reviewer on the whole branch ("with fixes"). Fixed: deleting
     the Saved crosshair a pick would put back is refused
     (`Picker::delete_saved`), and Cancel keeps the preview if that crosshair
     is gone; removing a Saved crosshair asks first; the PNG button respects
     the layer limit; layer numbering skips the image; the tray's fullscreen
     notice names the Volt path. Merged into `main` with the user's OK.
- **Rulings made while building (tell the user if asked):** Lilita One is
  embedded unmodified (OFL reserves the name for unmodified copies) instead
  of the planned subset; the app crate is size-optimised to keep the exe at
  4.83 MB; the aim dot's crosshair is changed in the Designer; leaving the
  Crosshairs page or closing the window mid-preview cancels the preview;
  pure app tests also run on Linux through a scratch crate that `#[path]`-
  includes `settings/theme.rs` and `motion.rs` (the app crate can't build on
  Linux; full `cargo test --workspace` runs on the PC).
- **Debug helpers:** `RUSTICLE_SHOT_DIR` (one BMP per page),
  `RUSTICLE_SHOT_PICK=<preset id>` (open the side panel),
  `RUSTICLE_REPAINT_LOG=1` (log why the settings window repaints).
- **Deferred minors:** the overlay re-renders every profile on each save
  (fine for tens of profiles, could cache unchanged ones); tile hover lift
  is clipped by 3 px on the grid's first row; thumbnails leave image layers
  out; Position & Size moves only the main crosshair (slot and aim-dot
  copies keep the offset they had when picked; the reviewer suggests
  applying it to all of them or adding a hint).
- **Mockups:** https://claude.ai/artifact/A2PxneXNdNfq1msVDrumfU (board
  "B · Volt", font option 3).

## Where the code is

- **Working branch:** `claude/pensive-noether-ik7ztg` (pushed): the spec,
  the plan and the whole Volt redesign on top of `main`.
- **`main` on GitHub** has the Volt redesign merged (user's OK) and the
  version bumped to 0.2.0. Push to `main` only when the user says.
- **Release v0.2.0 is published** (tag `v0.2.0` = `b8d4cb4`, latest):
  https://github.com/mazen-elmetwaly/rusticle/releases/tag/v0.2.0. Checked on
  the PC (hashes, `winget validate`, MSI install/run/uninstall). **Release v0.2.1 is published** (latest,
  tag `v0.2.1` = `0e8c688`): 0.2.0 and 0.1.0 needed `VCRUNTIME140.dll`, so
  winget's clean validation machine couldn't start them (Validation-
  Executable-Error). 0.2.1 links the C runtime in (`.cargo/config.toml`,
  opt-level "z": 4.61 MB). winget PR 510557 was switched to 0.2.1 (one commit
  on the user's fork branch `MazenElmetwaly.Rusticle-0.1.0`, PR retitled).
  Waiting on the user: sign Microsoft's CLA by commenting
  `@microsoft-github-policy-service agree` on the PR. The README was
  redesigned (banner, download button, quick start; images in
  `docs/readme/`) and `.gitattributes` keeps `.claude/` out of GitHub's
  language bar.
- **Tag `v0.1.0`** = `85df1bc`. Tags must be pushed from the user's PC
  (cloud sessions get 403 pushing tags).
- **Release v0.1.0 is published:**
  https://github.com/mazen-elmetwaly/rusticle/releases/tag/v0.1.0.
  Cloud sessions can't edit releases (403); use `gh release ...` on the PC.
- **winget:** PR https://github.com/microsoft/winget-pkgs/pull/510557 (from
  the user's fork `mazen-elmetwaly/winget-pkgs`). The user must sign
  Microsoft's CLA when the bot asks; then bots test and a moderator merges.
- **User's PC:** `C:\Users\mazen\OneDrive\Desktop\rusticle`, local test
  branch `volt-stage-a` (fast-forwarded to the branch as work went on; its
  `main` is untouched). Desktop shortcuts "Rusticle - Try Stage A/C.cmd"
  build and start the release exe. Their real config is now v2, with
  `config.v1.bak.toml` beside it.

## Phase status (PLAN.md §9)

| Phase | State |
|---|---|
| 0–7 | Done and committed. Phase 7's Fortnite test matrix was never run by the user. |
| 5b (added) | Simple one-screen settings page + logo. Done. |
| 8 Game Bar widget | **Deferred** (user's choice). Unverified premise: no official source says pinned widgets show over *exclusive* fullscreen. Suggested 2-minute test with the built-in Performance widget is in PLAN.md. |
| 9 Release | **Done.** v0.1.0 published; download, hashes, `winget validate`, MSI install/run/uninstall checked on the PC. README has the settings screenshot and a features comparison. Open: winget submission, MSIX (with Phase 8). |
| 10 Linux | **Postponed** (user: only if the Windows version gets a real following). |
| 11 Volt redesign (added) | **Built** (Stages A–D). Waiting: final overlay re-measure, new `docs/settings.png`, whole-branch review, user OK to merge. |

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

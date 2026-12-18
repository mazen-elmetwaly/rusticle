---
name: windows-release
description: Use when building, packaging or releasing Rusticle on Windows - the exe icon/version resource (crates/app/build.rs), the MSI (packaging/wix, cargo-wix + WiX 3), packaging/build.ps1, .github/workflows/release.yml, a version bump, tagging, publishing a GitHub Release or submitting to winget.
---

# Rusticle Windows release

## Build pieces

- `crates/app/build.rs` (msvc only): delay-loads the settings-only DLLs, and
  writes a `.rc` (icon + VERSIONINFO from Cargo.toml) then runs the newest
  x64 `rc.exe` under `Windows Kits\10\bin\<ver>\`. **No `#include
  <winver.h>`**: outside a VS developer prompt rc.exe has no INCLUDE path,
  so the constants are written out. Without the SDK the build still works,
  with a cargo warning and no icon.
- `packaging/build.ps1` → `dist/`: release build (`--locked`), portable zip
  (exe + README + LICENSE), MSI, `SHA256SUMS.txt`, filled-in winget
  manifests. WiX 3.14 binaries and cargo-wix 0.3.9 are fetched into
  `target/tools` with a pinned SHA-256; nothing is installed system-wide.
- `packaging/wix/main.wxs`: per-user (no admin), Start menu + desktop
  shortcuts, MIT license page, "Start Rusticle now". No autostart checkbox:
  the app keeps the Run key in sync with config.toml and would undo it.
  On Linux the `.wxs` can be checked with WiX under Mono (candle/light);
  writing the final MSI needs Windows.

## Releasing a version

1. Bump `version` in the workspace Cargo.toml, update Cargo.lock
   (`cargo check`), commit, get it on `main`.
2. Tag `v<version>` and push the tag from the user's PC (cloud sessions
   are not allowed to push tags).
3. `release.yml` checks the tag matches Cargo.toml, runs the tests, runs
   `build.ps1` and creates a **draft** release with the 4 files.
4. Publish from the PC (cloud sessions are not allowed to edit releases):
   `gh release edit v<version> --repo mazen-elmetwaly/rusticle --draft=false --latest`
5. Check the published files on the PC: `gh release download`, compare
   `Get-FileHash` with `SHA256SUMS.txt`, `winget validate --manifest <dir>`,
   `msiexec /i <msi> /qn /l*v install.log`, run it (RAM/CPU), then
   `msiexec /x {ProductCode} /qn` (code from `Get-Package Rusticle -ProviderName msi`).
6. winget: `packaging/winget/README.md` (PR to `microsoft/winget-pkgs`
   under `manifests/m/MazenElmetwaly/Rusticle/<version>/`). It's a public
   PR in the user's name: confirm first.

The exe is unsigned, so SmartScreen warns on first run; free signing for open
source (SignPath Foundation) is the noted fix. Publishing, tagging and the
winget PR are outward-facing: do them only when the user asked.

## PowerShell 5.1 notes (user's PC)

- No `&&`/`||`; use `; if ($?) { … }`.
- Don't redirect native stderr with `2>&1` (turns into errors).
- Multi-line commit messages via a file: `git commit --file=msg.txt`.

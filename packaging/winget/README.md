# winget manifests

Templates for submitting Rusticle to the Windows Package Manager community
repository (`microsoft/winget-pkgs`). `packaging/build.ps1` fills them in
(version, MSI download URL, MSI SHA-256) and writes the result to
`dist/winget/`; the release workflow attaches that folder to each GitHub
Release as `winget-manifests.zip`.

The package points at the **MSI** (per-user install, no admin needed).

## Submitting a new version

1. Publish the GitHub Release first (push a `v<version>` tag; see
   `.github/workflows/release.yml`). The MSI URL in the manifests must work.
2. Download `winget-manifests.zip` from the release and unzip it.
3. Check it locally on Windows:
   ```powershell
   winget validate --manifest .\winget
   winget settings --enable LocalManifestFiles   # once, as admin
   winget install --manifest .\winget
   ```
4. Fork `microsoft/winget-pkgs`, copy the three files to
   `manifests/m/MazenElmetwaly/Rusticle/<version>/`, and open a pull request.
   (Or let `wingetcreate submit` do the fork and PR for you.)
5. Microsoft's bots validate and install the package; fix anything they
   report, then a moderator merges it.

Unsigned installers can get SmartScreen warnings and extra review. Code
signing (for example through the SignPath Foundation, which signs open-source
projects for free) avoids that; see the README's install section.

# Builds the Windows release packages into dist\ (PLAN.md Phase 9):
#   rusticle-<version>-portable.zip   rusticle.exe + README.md + LICENSE + THIRD-PARTY-NOTICES.txt
#   rusticle-<version>-x64.msi        per-user installer (cargo-wix + WiX 3.14)
#   SHA256SUMS.txt                    checksums of both
#   winget\                           winget manifests filled in for this version
#
# Run from anywhere: powershell -ExecutionPolicy Bypass -File packaging\build.ps1
# Optional: -ReleaseUrl <base url the files will be downloaded from>, used in
# the winget manifests (defaults to this version's GitHub Release).
#
# WiX 3.14 and cargo-wix are fetched into target\tools the first time; nothing
# is installed system-wide.

param(
    [string]$ReleaseUrl = ""
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$WixVersion = "3.14.1"
$WixZipUrl = "https://github.com/wixtoolset/wix3/releases/download/wix3141rtm/wix314-binaries.zip"
$WixZipSha256 = "6AC824E1642D6F7277D0ED7EA09411A508F6116BA6FAE0AA5F2C7DAA2FF43D31"
$CargoWixVersion = "0.3.9"

function Invoke-Checked([string]$what, [scriptblock]$cmd) {
    & $cmd
    if ($LASTEXITCODE -ne 0) { throw "$what failed (exit $LASTEXITCODE)" }
}

# The version comes from the app crate, so the exe, zip, MSI and winget
# manifests always agree.
$meta = cargo metadata --format-version 1 --no-deps | ConvertFrom-Json
$version = ($meta.packages | Where-Object { $_.name -eq "rusticle" }).version
if (-not $version) { throw "could not read the rusticle package version" }
if (-not $ReleaseUrl) {
    $ReleaseUrl = "https://github.com/mazen-elmetwaly/rusticle/releases/download/v$version"
}
Write-Host "Packaging Rusticle $version"

$dist = Join-Path $root "dist"
if (Test-Path $dist) { Remove-Item -Recurse -Force $dist }
New-Item -ItemType Directory $dist | Out-Null

# 1. Release build.
Invoke-Checked "cargo build" { cargo build --release --locked -p rusticle }
$exe = Join-Path $root "target\release\rusticle.exe"
$exeMb = [math]::Round((Get-Item $exe).Length / 1MB, 2)
Write-Host "rusticle.exe: $exeMb MB"
if ($exeMb -ge 5) { Write-Warning "rusticle.exe is $exeMb MB, over the 5 MB target (PLAN.md section 1)" }

# 2. Portable zip.
$stage = Join-Path $root "target\package\portable"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory $stage | Out-Null
Copy-Item $exe, "README.md", "LICENSE", "THIRD-PARTY-NOTICES.txt" $stage
$zipName = "rusticle-$version-portable.zip"
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath (Join-Path $dist $zipName)

# 3. MSI. WiX 3.14 binaries (no install needed) and cargo-wix, cached.
$tools = Join-Path $root "target\tools"
$wixBin = Join-Path $tools "wix-$WixVersion"
if (-not (Test-Path (Join-Path $wixBin "candle.exe"))) {
    New-Item -ItemType Directory -Force $wixBin | Out-Null
    $zip = Join-Path $tools "wix-$WixVersion.zip"
    Invoke-WebRequest -Uri $WixZipUrl -OutFile $zip -UseBasicParsing
    $got = (Get-FileHash -Algorithm SHA256 $zip).Hash
    if ($got -ne $WixZipSha256) { throw "WiX download checksum mismatch: $got" }
    Expand-Archive -Path $zip -DestinationPath $wixBin -Force
}
$cargoWix = Join-Path $tools "bin\cargo-wix.exe"
if (-not (Test-Path $cargoWix)) {
    Invoke-Checked "cargo install cargo-wix" {
        cargo install cargo-wix --version $CargoWixVersion --locked --root $tools
    }
}
$msiName = "rusticle-$version-x64.msi"
Invoke-Checked "cargo wix" {
    & $cargoWix wix --package rusticle --no-build --nocapture `
        --bin-path $wixBin `
        --include "packaging\wix\main.wxs" `
        --output (Join-Path $dist $msiName)
}

# 4. Checksums.
$sums = foreach ($name in @($zipName, $msiName)) {
    $hash = (Get-FileHash -Algorithm SHA256 (Join-Path $dist $name)).Hash
    "$hash  $name"
}
$sums | Set-Content -Encoding ascii (Join-Path $dist "SHA256SUMS.txt")
$msiHash = (Get-FileHash -Algorithm SHA256 (Join-Path $dist $msiName)).Hash

# 5. winget manifests for this version (see packaging\winget\README.md).
$wingetOut = Join-Path $dist "winget"
New-Item -ItemType Directory $wingetOut | Out-Null
foreach ($template in Get-ChildItem (Join-Path $root "packaging\winget\*.yaml")) {
    $text = Get-Content -Raw $template.FullName
    $text = $text.Replace("{{VERSION}}", $version)
    $text = $text.Replace("{{MSI_URL}}", "$ReleaseUrl/$msiName")
    $text = $text.Replace("{{MSI_SHA256}}", $msiHash)
    [IO.File]::WriteAllText((Join-Path $wingetOut $template.Name), $text)
}

Write-Host "Done:"
Get-ChildItem -Recurse $dist | ForEach-Object { Write-Host "  $($_.FullName.Substring($dist.Length + 1))" }

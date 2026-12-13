param([Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version)
# Build + package the release assets for vX.Y.Z into dist\ (git-ignored):
#   TftCoaching-vX.Y.Z-portable.exe        single exe, icons embedded (the self-updater installs this)
#   TftCoaching-vX.Y.Z-windows-x64.zip     exe + overwolf-bridge + ow-electron-bridge + README.md
#   <each>.sha256                          "<HEX>  <filename>\n"
# Called by release.ps1; can be run alone:   .\scripts\package-release.ps1 0.2.3
# Uses its own CARGO_TARGET_DIR so a running app in target\release is never overwritten.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$tag = "v$Version"
$dist = Join-Path $root 'dist'
$prefetch = Join-Path $dist 'prefetch'
$seed = Join-Path $prefetch 'icons'
$targetDir = Join-Path $root 'target-release-build'

# Version in Cargo.toml must match, else the exe would announce another version than its name.
$cargoVersion = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version\s*=\s*"(.+)"').Matches[0].Groups[1].Value
if ($cargoVersion -ne $Version) { throw "Cargo.toml version is $cargoVersion, not $Version." }

New-Item -ItemType Directory -Force $dist | Out-Null
Remove-Item -Recurse -Force $prefetch -ErrorAction SilentlyContinue
Get-ChildItem $dist -File -Filter "TftCoaching-$tag-*" -ErrorAction SilentlyContinue | Remove-Item -Force
Remove-Item -Recurse -Force (Join-Path $dist "TftCoaching-$tag-windows-x64") -ErrorAction SilentlyContinue

# 1. Prefetch every meta icon (embedded into the exe as the first-start seed).
$env:TFT_CACHE_DIR = $prefetch
$env:CARGO_TARGET_DIR = $targetDir
cargo run --release --locked -p tft-core --example prefetch_icons
if ($LASTEXITCODE -ne 0) { throw 'Icon prefetch failed.' }

# The seed is the "icons" subfolder holding champions/items/traits/augments; empty = exe without icons.
$seedFiles = @(Get-ChildItem $seed -Recurse -File -ErrorAction SilentlyContinue).Count
if ($seedFiles -eq 0) { throw "Icon seed '$seed' is empty: refusing to build a release without icons." }
foreach ($sub in 'champions', 'items', 'traits', 'augments') {
    if (-not (Test-Path (Join-Path $seed $sub))) { throw "Icon seed is missing the '$sub' folder." }
}
Write-Host "Icon seed: $seedFiles files"

# 2. Release build with the icons packed in (tft-app/build.rs reads TFT_ICON_SEED_DIR).
$env:TFT_ICON_SEED_DIR = $seed
cargo build --release -p tft-app --locked
if ($LASTEXITCODE -ne 0) { throw 'Release build failed.' }
$builtExe = Join-Path $targetDir 'release\TftCoaching.exe'
if (-not (Test-Path $builtExe)) { throw "Built exe not found: $builtExe" }

# 3. Package.
$portable = Join-Path $dist "TftCoaching-$tag-portable.exe"
Copy-Item $builtExe $portable
$name = "TftCoaching-$tag-windows-x64"
$stage = Join-Path $dist $name
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item $builtExe $stage
Copy-Item -Recurse (Join-Path $root 'overwolf-bridge') (Join-Path $stage 'overwolf-bridge')
$ow = Join-Path $stage 'ow-electron-bridge'
New-Item -ItemType Directory -Force $ow | Out-Null
foreach ($f in 'main.js', 'package.json', 'package-lock.json') { Copy-Item (Join-Path $root "ow-electron-bridge\$f") $ow }
Copy-Item (Join-Path $root 'README.md') $stage
$zip = Join-Path $dist "$name.zip"
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip
Remove-Item -Recurse -Force $stage

# 4. "<HEX>  <filename>\n", ASCII, LF only (what parse_sha256 and `sha256sum -c` expect).
foreach ($file in @($portable, $zip)) {
    $hash = (Get-FileHash $file -Algorithm SHA256).Hash
    [IO.File]::WriteAllText("$file.sha256", "$hash  $(Split-Path $file -Leaf)`n", (New-Object System.Text.ASCIIEncoding))
}
Get-ChildItem $dist -File -Filter "TftCoaching-$tag-*" | Format-Table Name, Length -AutoSize
Write-Host "Packaged $tag in $dist"

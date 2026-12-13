param([Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version)
# Cut a release end to end from this machine (the single publisher; GitHub Actions never publishes):
#   require clean main == origin/main -> bump version -> cargo test -> commit -> tag -> atomic push
#   -> build + package (scripts\package-release.ps1) -> draft GitHub Release with the 4 assets
#   -> publish it (so `releases/latest` never points at a release without assets).
#   .\scripts\release.ps1 0.2.3
# PowerShell 5.1: $ErrorActionPreference does not catch failing native commands, so every git/cargo/gh
# call below is followed by a $LASTEXITCODE check.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$tag = "v$Version"

function Assert-Native([string]$what) {
    if ($LASTEXITCODE -ne 0) { throw "$what failed (exit code $LASTEXITCODE)." }
}

# --- Preconditions -------------------------------------------------------------------------
if (git status --porcelain) { throw 'Working tree not clean: commit or stash first.' }
Assert-Native 'git status'
$branch = git rev-parse --abbrev-ref HEAD
Assert-Native 'git rev-parse'
if ($branch -ne 'main') { throw "Release from main (on '$branch')." }
git fetch origin main --tags --quiet
Assert-Native 'git fetch'
$head = git rev-parse HEAD
Assert-Native 'git rev-parse HEAD'
$remote = git rev-parse origin/main
Assert-Native 'git rev-parse origin/main'
if ($head -ne $remote) { throw 'HEAD is not origin/main: pull / push first so the tag lands on a published commit.' }
if (git tag --list $tag) { throw "Tag $tag already exists." }
Assert-Native 'git tag --list'
gh auth status
Assert-Native 'gh auth status (run: gh auth login)'

# --- Bump + test ---------------------------------------------------------------------------
# Workspace version lives in [workspace.package] of the root Cargo.toml (pure ASCII).
$cargoToml = Join-Path $root 'Cargo.toml'
$toml = [IO.File]::ReadAllText($cargoToml)
$toml = [regex]::Replace($toml, '(?m)^version\s*=\s*"[^"]+"', "version = `"$Version`"", 1)
[IO.File]::WriteAllText($cargoToml, $toml)

cargo test --workspace
if ($LASTEXITCODE -ne 0) {
    git checkout -- Cargo.toml Cargo.lock
    throw 'Tests failed; version bump reverted.'
}

# --- Commit, tag, push (atomic: both refs or none) -----------------------------------------
git add Cargo.toml Cargo.lock
Assert-Native 'git add'
git commit -m "release: $tag"
Assert-Native 'git commit'
git tag -a $tag -m $tag
Assert-Native 'git tag'
git push --atomic origin main $tag
Assert-Native 'git push --atomic'

# --- Build, package, publish ---------------------------------------------------------------
& (Join-Path $PSScriptRoot 'package-release.ps1') -Version $Version
$dist = Join-Path $root 'dist'
$assets = @(
    "$dist\TftCoaching-$tag-portable.exe",
    "$dist\TftCoaching-$tag-portable.exe.sha256",
    "$dist\TftCoaching-$tag-windows-x64.zip",
    "$dist\TftCoaching-$tag-windows-x64.zip.sha256"
)
foreach ($asset in $assets) { if (-not (Test-Path $asset)) { throw "Missing asset: $asset" } }

# Draft first: drafts are invisible to `releases/latest`, so publishing is atomic for the updater.
gh release create $tag --draft --verify-tag --generate-notes --title $tag @assets
Assert-Native 'gh release create'
gh release edit $tag --draft=false --latest
Assert-Native 'gh release edit (publish)'
Write-Host "Released $tag - https://github.com/dungnt1312/TftCoaching/releases/tag/$tag"

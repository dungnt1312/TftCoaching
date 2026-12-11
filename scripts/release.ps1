param([Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version)
# Cut a release: bump the workspace version, run the tests, commit, tag vX.Y.Z and push.
# The tag triggers .github/workflows/release.yml, which builds and publishes the GitHub Release.
#   .\scripts\release.ps1 0.2.0
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (git status --porcelain) { throw 'Working tree not clean: commit or stash first.' }
$branch = git rev-parse --abbrev-ref HEAD
if ($branch -ne 'main') { throw "Release from main (on '$branch')." }
if (git tag --list "v$Version") { throw "Tag v$Version already exists." }

# Workspace version lives in [workspace.package] of the root Cargo.toml.
$toml = Get-Content Cargo.toml -Raw
$toml = [regex]::Replace($toml, '(?m)^version\s*=\s*"[^"]+"', "version = `"$Version`"", 1)
[IO.File]::WriteAllText((Join-Path $root 'Cargo.toml'), $toml)

cargo test --workspace
if ($LASTEXITCODE) { git checkout -- Cargo.toml Cargo.lock; throw 'Tests failed; version bump reverted.' }

git add Cargo.toml Cargo.lock
git commit -m "release: v$Version"
git tag -a "v$Version" -m "v$Version"
git push origin main "v$Version"
"Pushed v$Version - watch: gh run watch (release build ~10 min)"

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
git -C $repoRoot config core.hooksPath .githooks
Write-Host "Git hooks path set to .githooks"

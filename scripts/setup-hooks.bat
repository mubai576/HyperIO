@echo off
setlocal

set "REPO_ROOT=%~dp0.."
git -C "%REPO_ROOT%" config core.hooksPath .githooks
if errorlevel 1 (
  echo Failed to set Git hooks path.
  exit /b 1
)

echo Git hooks path set to .githooks

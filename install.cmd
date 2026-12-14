@echo off
setlocal EnableExtensions EnableDelayedExpansion
set "SCRIPT_DIR=%~dp0"

call :ensure_npm
if errorlevel 1 exit /b !errorlevel!

pushd "%SCRIPT_DIR%front"
call npm update
if errorlevel 1 (
  set "EXIT_CODE=!errorlevel!"
  popd
  exit /b !EXIT_CODE!
)
popd

pushd "%SCRIPT_DIR%front\admin-app"
call npm update
if errorlevel 1 (
  set "EXIT_CODE=!errorlevel!"
  popd
  exit /b !EXIT_CODE!
)
popd

pushd "%SCRIPT_DIR%front\public-app"
call npm update
if errorlevel 1 (
  set "EXIT_CODE=!errorlevel!"
  popd
  exit /b !EXIT_CODE!
)
popd
endlocal
exit /b 0

:ensure_npm
call npm --version >nul 2>&1
if not errorlevel 1 exit /b 0

call :refresh_path
call npm --version >nul 2>&1
if not errorlevel 1 exit /b 0

echo [install] npm is missing or cannot run. Node.js LTS includes npm.
where winget >nul 2>&1
if errorlevel 1 (
  echo [install] Automatic installation requires WinGet. Install App Installer from the Microsoft Store,
  echo [install] or install Node.js LTS with npm from https://nodejs.org/ and rerun install.cmd.
  exit /b 1
)

choice /c NY /n /m "[install] Install Node.js LTS with npm using WinGet? [y/N] "
if not "!errorlevel!"=="2" (
  echo [install] Installation cancelled. No frontend dependencies were updated.
  exit /b 1
)

winget install --id OpenJS.NodeJS.LTS --exact --source winget --accept-source-agreements --accept-package-agreements --disable-interactivity
if errorlevel 1 (
  set "EXIT_CODE=!errorlevel!"
  echo [install] Node.js installation failed. Resolve the WinGet error above and rerun install.cmd.
  exit /b !EXIT_CODE!
)

call :refresh_path
call npm --version >nul 2>&1
if errorlevel 1 (
  echo [install] npm is still unavailable. Open a new terminal and rerun install.cmd.
  echo [install] If the problem persists, repair the Node.js installation and include npm.
  exit /b 1
)
exit /b 0

:refresh_path
rem Installers update the persisted PATH, not the current terminal's environment.
for /f "delims=" %%P in ('powershell.exe -NoProfile -NonInteractive -Command "[Environment]::GetEnvironmentVariable('Path', 'Machine'); [Environment]::GetEnvironmentVariable('Path', 'User')"') do set "PATH=!PATH!;%%P"
exit /b 0

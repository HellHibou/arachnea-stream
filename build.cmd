@echo off
setlocal EnableExtensions DisableDelayedExpansion
set "SCRIPT_DIR=%~dp0"
set "ARACHNEA_BUILD_CALL_DIR=%cd%"
set "ARACHNEA_TOOLS_DIR="

:parse_bootstrap_args
if "%~1"=="" goto :launch_build
if "%~1"=="--tools-dir" goto :parse_tools_dir
shift
goto :parse_bootstrap_args

:parse_tools_dir
if "%~2"=="" goto :missing_tools_dir
set "ARACHNEA_TOOLS_VALUE=%~2"
if "%ARACHNEA_TOOLS_VALUE:~0,1%"=="-" goto :missing_tools_dir
set "ARACHNEA_TOOLS_DIR=%~f2"
powershell.exe -NoProfile -NonInteractive -Command "$dir = $env:ARACHNEA_TOOLS_DIR; if ($dir.IndexOfAny([IO.Path]::GetInvalidPathChars()) -ge 0 -or $dir.IndexOfAny([char[]]@(34,60,62,124,63,42,59)) -ge 0 -or (Test-Path -LiteralPath $dir -PathType Leaf)) { exit 1 }"
if errorlevel 1 goto :invalid_tools_dir
shift
shift
goto :parse_bootstrap_args

:launch_build
call :ensure_node
if errorlevel 1 exit /b %errorlevel%

pushd "%SCRIPT_DIR%"
if errorlevel 1 exit /b %errorlevel%
node build-release\release.mjs %*
set "EXIT_CODE=%errorlevel%"
popd
endlocal & exit /b %EXIT_CODE%

:ensure_node
call :prepend_node_dir
call :probe_node
if not errorlevel 1 exit /b 0

call :refresh_path
call :prepend_node_dir
call :probe_node
if not errorlevel 1 exit /b 0

echo [build] Node.js or npm is missing or cannot run. Node.js LTS includes npm.
if defined ARACHNEA_TOOLS_DIR echo [build] Node.js installation directory: "%ARACHNEA_TOOLS_DIR%\nodejs"
where winget >nul 2>&1
if errorlevel 1 goto :missing_winget

choice /c NY /n /m "[build] Install Node.js LTS with npm using WinGet? [y/N] "
if not "%errorlevel%"=="2" goto :installation_cancelled

set "ARACHNEA_NODE_ARCH=%PROCESSOR_ARCHITECTURE%"
if defined PROCESSOR_ARCHITEW6432 set "ARACHNEA_NODE_ARCH=%PROCESSOR_ARCHITEW6432%"
if /i "%ARACHNEA_NODE_ARCH%"=="AMD64" set "ARACHNEA_NODE_ARCH=x64"
if /i "%ARACHNEA_NODE_ARCH%"=="ARM64" set "ARACHNEA_NODE_ARCH=arm64"
set "ARACHNEA_NODE_LOCATION_ARGS="
if defined ARACHNEA_TOOLS_DIR set ARACHNEA_NODE_LOCATION_ARGS=--location "%ARACHNEA_TOOLS_DIR%\nodejs"
winget install --id OpenJS.NodeJS.LTS --exact --source winget --architecture "%ARACHNEA_NODE_ARCH%" %ARACHNEA_NODE_LOCATION_ARGS% --accept-source-agreements --accept-package-agreements --disable-interactivity
if errorlevel 1 goto :installation_failed
if defined ARACHNEA_TOOLS_DIR if not exist "%ARACHNEA_TOOLS_DIR%\nodejs\node.exe" goto :node_location_failed
if defined ARACHNEA_TOOLS_DIR if not exist "%ARACHNEA_TOOLS_DIR%\nodejs\npm.cmd" goto :node_location_failed

call :refresh_path
call :prepend_node_dir
call :probe_node
if errorlevel 1 goto :node_unavailable
exit /b 0

:probe_node
node --version >nul 2>&1
if errorlevel 1 exit /b 1
call npm --version >nul 2>&1
exit /b %errorlevel%

:prepend_node_dir
if not defined ARACHNEA_TOOLS_DIR exit /b 0
if exist "%ARACHNEA_TOOLS_DIR%\nodejs\node.exe" set "PATH=%ARACHNEA_TOOLS_DIR%\nodejs;%PATH%"
exit /b 0

:refresh_path
rem Installers update the persisted PATH, not the current terminal's environment.
for /f "delims=" %%P in ('powershell.exe -NoProfile -NonInteractive -Command "[Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')"') do set "PATH=%%P;%PATH%"
exit /b 0

:missing_winget
echo [build] Automatic installation requires WinGet. Install App Installer from the Microsoft Store,
echo [build] or install Node.js LTS with npm from https://nodejs.org/ and rerun build.cmd.
exit /b 1

:installation_cancelled
echo [build] Installation cancelled. The build was not started.
exit /b 1

:installation_failed
set "EXIT_CODE=%errorlevel%"
echo [build] Node.js installation failed. Resolve the WinGet error above and rerun build.cmd.
exit /b %EXIT_CODE%

:node_unavailable
echo [build] Node.js or npm is still unavailable. Open a new terminal and rerun build.cmd.
echo [build] If the problem persists, repair the Node.js installation and include npm.
exit /b 1

:missing_tools_dir
echo [build] Missing value for --tools-dir. Example: build.cmd --tools-dir "D:\ArachneaTools"
exit /b 1

:invalid_tools_dir
echo [build] Invalid tools directory. Use a directory without quotes, wildcards or semicolons.
exit /b 1

:node_location_failed
echo [build] The installer did not place Node.js and npm in "%ARACHNEA_TOOLS_DIR%\nodejs".
echo [build] Check the Node.js installation settings before retrying.
exit /b 1

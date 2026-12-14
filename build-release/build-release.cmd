@echo off
setlocal EnableExtensions DisableDelayedExpansion

call "%~dp0..\build.cmd" %*
endlocal & exit /b %errorlevel%

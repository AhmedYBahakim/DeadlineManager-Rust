@echo off
setlocal
cd /d "%~dp0"

:check_running
tasklist /FI "IMAGENAME eq DeadlineManager.exe" 2>nul | find /I "DeadlineManager.exe" >nul
if not errorlevel 1 (
    echo Deadline Manager is still running.
    echo Right-click its tray icon and choose Quit, then press any key to continue...
    pause >nul
    goto :check_running
)

echo Building native Rust DeadlineManager.exe (release) ...
cargo build --release
if errorlevel 1 goto :failed

if not exist "dist" mkdir "dist"
copy /Y "target\release\DeadlineManager.exe" "dist\DeadlineManager.exe" >nul

echo.
echo Done! Standalone single-file executable built at:
echo   target\release\DeadlineManager.exe
echo   dist\DeadlineManager.exe
echo.
exit /b 0

:failed
echo.
echo Build failed. See the compiler messages above.
echo.
pause
exit /b 1

@echo off
cd /d "%~dp0"
if exist "target\release\DeadlineManager.exe" (
    start "" "%~dp0target\release\DeadlineManager.exe"
) else (
    cargo run --release
)

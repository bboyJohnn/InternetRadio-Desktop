@echo off
setlocal
cd /d "%~dp0" || exit /b 1
if exist "%USERPROFILE%\.cargo\bin\cargo.exe" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
if not defined CARGO_TARGET_DIR set "CARGO_TARGET_DIR=%LOCALAPPDATA%\InternetRadioRust\target"
if not defined CARGO_BUILD_JOBS set "CARGO_BUILD_JOBS=4"
cargo run --locked
if errorlevel 1 (
    echo.
    echo Internet Radio - cargo run failed. See README.md
    pause
    exit /b 1
)
endlocal

@echo off
setlocal
cd /d "%~dp0"
if exist "%USERPROFILE%\.cargo\bin\cargo.exe" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where cargo >nul 2>nul
if errorlevel 1 (
  echo Rust/Cargo not found. Install Rust from https://rustup.rs/ and Visual Studio C++ Build Tools.
  goto fail
)
cargo check --locked
if errorlevel 1 goto fail
cargo test --locked
if errorlevel 1 goto fail
cargo build --locked --release
if errorlevel 1 goto fail
if not exist "dist" mkdir "dist"
copy /y "target\release\rust-inbox.exe" "dist\RustInbox.exe" >nul
if errorlevel 1 goto fail
echo Build OK: dist\RustInbox.exe
pause
exit /b 0
:fail
echo Build failed. Review the error above.
pause
exit /b 1

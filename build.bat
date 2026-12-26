@echo off
setlocal
cd /d "%~dp0" || goto :fail
if not exist "Cargo.toml" echo Put build.bat next to Cargo.toml. & goto :fail

rem Rust lives in .\rust, the system PATH is not changed
set "RUSTUP_HOME=%~dp0rust\rustup"
set "CARGO_HOME=%~dp0rust\cargo"
set "RUSTUP_INIT_SKIP_PATH_CHECK=yes"
set "PATH=%CARGO_HOME%\bin;%PATH%"

rem 1) Microsoft C++ Build Tools: needed to link, installed system-wide
set "VSW=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
call :find_vc
if defined VC goto :rust
echo C++ Build Tools not found. Installing (several GB, asks for admin)...
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --source winget --accept-package-agreements --accept-source-agreements --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
call :find_vc
if defined VC goto :rust
echo Could not install them. In "Visual Studio Installer" add "Desktop development with C++", then run this again.
goto :fail

:rust
rem 2) Rust inside this folder
if exist "%CARGO_HOME%\bin\cargo.exe" goto :build
if not exist "rust" mkdir "rust"
echo Downloading Rust...
curl.exe -L -f -o "rust\rustup-init.exe" https://win.rustup.rs/x86_64 || goto :fail
"rust\rustup-init.exe" -y --no-modify-path --profile minimal --default-host x86_64-pc-windows-msvc --default-toolchain stable || goto :fail

:build
rem 3) Build, then put the exe next to this file. It is not started.
rem a running copy would lock the exe
taskkill /f /im msi_rgb_tool.exe >nul 2>&1
"%CARGO_HOME%\bin\cargo.exe" build --release || goto :fail
copy /y "target\release\msi_rgb_tool.exe" "%~dp0msi_rgb_tool.exe" >nul || goto :fail
echo.
echo Done: %~dp0msi_rgb_tool.exe

rem 4) Optional cleanup
echo.
choice /c YN /m "Delete the build folders (target and rust) to free space"
if errorlevel 2 goto :end
if exist "target" rmdir /s /q "target"
if exist "rust" rmdir /s /q "rust"

:end
pause
exit /b 0

:find_vc
set "VC="
if not exist "%VSW%" exit /b
for /f "usebackq delims=" %%I in (`"%VSW%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VC=%%I"
exit /b

:fail
echo.
echo Something went wrong. Copy the messages above.
pause
exit /b 1

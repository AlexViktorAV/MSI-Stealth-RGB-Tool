@echo off
setlocal
title Building MSI Stealth RGB Tool
cd /d "%~dp0" || goto :fail
if not exist "Cargo.toml" echo Put build.bat next to Cargo.toml. & goto :fail

rem Rust lives in .\rust, the system PATH is not changed
set "RUSTUP_HOME=%~dp0rust\rustup"
set "CARGO_HOME=%~dp0rust\cargo"
set "RUSTUP_INIT_SKIP_PATH_CHECK=yes"
set "PATH=%CARGO_HOME%\bin;%PATH%"

rem 1) Microsoft C++ Build Tools: needed to link, installed system-wide
set "VSW=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
echo [1/4] Microsoft C++ Build Tools
call :find_vc
if defined VC echo       Found. & goto :rust
echo       Not found. Downloading and installing, several GB, asks for admin. This takes a while...
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --source winget --accept-package-agreements --accept-source-agreements --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
call :find_vc
if defined VC echo       Installed. & goto :rust
echo Could not install them. In "Visual Studio Installer" add "Desktop development with C++", then run this again.
goto :fail

:rust
rem 2) Rust inside this folder
echo [2/4] Rust, kept in the "rust" folder
if exist "%CARGO_HOME%\bin\cargo.exe" echo       Found. & goto :build
if not exist "rust" mkdir "rust"
echo       Downloading Rust...
curl.exe -L -f --progress-bar -o "rust\rustup-init.exe" https://win.rustup.rs/x86_64 || goto :fail
echo       Installing Rust...
"rust\rustup-init.exe" -y --no-modify-path --profile minimal --default-host x86_64-pc-windows-msvc --default-toolchain stable || goto :fail

:build
rem 3) Close running copies (also renamed ones), build, put the exe next to this file
echo [3/4] Building, the first time takes a few minutes
set "ICON="
for %%F in (*.ico) do if not defined ICON set "ICON=%%~nxF"
if exist "msi_rgb_tool.ico" set "ICON=msi_rgb_tool.ico"
if defined ICON echo       Icon: "%ICON%"
if not defined ICON echo       No .ico next to build.bat, the exe gets the default icon.
echo       Closing running copies of the tool...
powershell -NoProfile -Command "Get-Process | Where-Object { ($_.ProcessName -replace '[^a-zA-Z0-9]','') -match 'msi(stealth)?rgbtool' } | Stop-Process -Force -ErrorAction SilentlyContinue"
"%CARGO_HOME%\bin\cargo.exe" build --release || goto :fail
echo [4/4] Copying the exe
copy /y "target\release\msi_rgb_tool.exe" "%~dp0MSI Stealth RGB Tool.exe" >nul || goto :fail
rem the exe of earlier builds
if exist "%~dp0msi_rgb_tool.exe" del "%~dp0msi_rgb_tool.exe"
rem tell Explorer to reload icons
ie4uinit.exe -show >nul 2>&1
echo.
echo Done: %~dp0MSI Stealth RGB Tool.exe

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

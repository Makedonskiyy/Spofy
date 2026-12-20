@echo off
setlocal
cd /d "%~dp0"
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
set "VS=C:\Program Files\Microsoft Visual Studio\18\Community\VC\Auxiliary\Build\vcvars64.bat"
if exist "%VS%" call "%VS%"
set "TC=+stable-x86_64-pc-windows-msvc"
cargo %TC% build --release -p spofy-trainer --bin spofy-preview || goto failed
cargo %TC% build --release -p spofy-trainer-proxy --no-default-features --features coop,proxy-dxgi || goto failed
if not exist dist\preview mkdir dist\preview
if not exist dist\trainer mkdir dist\trainer
copy /y target\release\spofy-preview.exe dist\preview\ >nul || goto failed
copy /y target\release\dxgi.dll dist\trainer\ >nul || goto failed
copy /y assets\fonts\Inter-OFL.txt dist\trainer\ >nul || goto failed
copy /y assets\fonts\Inter-OFL.txt dist\preview\ >nul || goto failed
echo Built dist\preview\spofy-preview.exe and dist\trainer\dxgi.dll
if /i not "%~1"=="--no-pause" pause
exit /b 0
:failed
echo Build failed. See the error above.
if /i not "%~1"=="--no-pause" pause
exit /b 1

@echo off
title Spofy Online - 1-Click Auto-Updater
setlocal
set "ROOT=%~dp0"
if "%ROOT:~-1%"=="\" set "ROOT=%ROOT:~0,-1%"
powershell -NoProfile -ExecutionPolicy Bypass -Command ^
  "$ErrorActionPreference = 'Stop';" ^
  "$root = $env:ROOT;" ^
  "Write-Host '=== Spofy Online Auto-Updater ===' -ForegroundColor Cyan;" ^
  "$curExe = Join-Path $root 'spofy-online-launcher.exe';" ^
  "$curVer = if (Test-Path -LiteralPath $curExe) { (Get-Item -LiteralPath $curExe).VersionInfo.FileVersion } else { 'unknown' };" ^
  "Write-Host ('Installed launcher version: ' + $curVer);" ^
  "$rel = Invoke-RestMethod -Uri 'https://api.github.com/repos/Makedonskiyy/Spofy/releases/latest' -Headers @{ 'User-Agent' = 'Spofy-Online-Updater' };" ^
  "$tag = [string]$rel.tag_name;" ^
  "if ($rel.draft -or $rel.prerelease -or $tag -cnotmatch '^v\d+\.\d+\.\d+$') { throw 'Invalid release.' };" ^
  "$name = 'Spofy-Online-' + $tag + '-Windows-x64.zip';" ^
  "$asset = @($rel.assets | Where-Object { $_.name -ceq $name });" ^
  "if ($asset.Count -ne 1 -or $asset[0].digest -notmatch '^sha256:[0-9a-f]{64}$' -or $asset[0].browser_download_url -cne ('https://github.com/Makedonskiyy/Spofy/releases/download/' + $tag + '/' + $name)) { throw 'Missing verified Spofy Online package.' };" ^
  "$asset = $asset[0];" ^
  "Write-Host ('Latest release: ' + $tag + ' (' + $asset.name + ')') -ForegroundColor Green;" ^
  "$running = @(Get-Process -Name 'spofy-online-launcher','spofy-server' -ErrorAction SilentlyContinue);" ^
  "if ($running.Count -gt 0) { throw 'Close the Spofy launcher and server before updating.' };" ^
  "$tmp = Join-Path $env:TEMP ('spofy_online_upd_' + [guid]::NewGuid().ToString('N'));" ^
  "$zip = Join-Path $tmp $asset.name;" ^
  "New-Item -ItemType Directory -Path $tmp -Force | Out-Null;" ^
  "try {" ^
  "  Write-Host 'Downloading update...' -ForegroundColor Cyan;" ^
  "  Invoke-WebRequest -UseBasicParsing -Uri $asset.browser_download_url -OutFile $zip -Headers @{ 'User-Agent' = 'Spofy-Online-Updater' };" ^
  "  if (('sha256:' + (Get-FileHash -Algorithm SHA256 -LiteralPath $zip).Hash) -ne $asset.digest) { throw 'Spofy Online SHA-256 mismatch.' };" ^
  "  Expand-Archive -LiteralPath $zip -DestinationPath $tmp -Force;" ^
  "  $inner = Get-ChildItem -LiteralPath $tmp -Directory | Where-Object { Test-Path (Join-Path $_.FullName 'spofy-online-launcher.exe') } | Select-Object -First 1;" ^
  "  if (-not $inner) { throw 'Extracted archive did not contain spofy-online-launcher.exe.' };" ^
  "  New-Item -ItemType Directory -Path (Join-Path $root 'bins\online'), (Join-Path $root 'docs'), (Join-Path $root 'scripts') -Force | Out-Null;" ^
  "  foreach ($relPath in @('spofy-online-launcher.exe','spofy-server.exe','bins\online\dxgi.dll','LICENSE','README.txt')) {" ^
  "    $s = Join-Path $inner.FullName $relPath; if (Test-Path -LiteralPath $s) { Copy-Item -LiteralPath $s -Destination (Join-Path $root $relPath) -Force }" ^
  "  };" ^
  "  foreach ($dirName in @('docs','scripts')) {" ^
  "    $sd = Join-Path $inner.FullName $dirName; if (Test-Path -LiteralPath $sd) { Copy-Item -Path (Join-Path $sd '*') -Destination (Join-Path $root $dirName) -Recurse -Force }" ^
  "  };" ^
  "  Write-Host ('Updated Spofy Online to ' + $tag + '! Preserved profile.json, server.toml, player_data.db, and resources/.') -ForegroundColor Green;" ^
  "} finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }"
if errorlevel 1 (
    echo.
    echo [!] Update failed. Check the message above or download from https://github.com/Makedonskiyy/Spofy/releases/latest
    if not defined MENYOO_NO_PAUSE pause
    exit /b 1
)
echo.
if not defined MENYOO_NO_PAUSE pause
exit /b 0

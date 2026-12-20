#requires -Version 5.1
[CmdletBinding(SupportsShouldProcess)]
param(
    [Parameter(Mandatory)][string]$GameDir,
    [Parameter(Mandatory)][string]$RunnerDir,
    [string]$RunnerExe = 'vodka.exe',
    [switch]$ConfirmModsSupport,
    [switch]$BuildFromSource,
    [string]$SourceRoot = (Join-Path $PSScriptRoot '..\..\..')
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$project = 'Makedonskiyy/Spofy'

function Resolve-SpofyDirectory([string]$Path) {
    $dir = Get-Item -LiteralPath $Path -Force
    if (!$dir.PSIsContainer -or $dir.PSProvider.Name -ne 'FileSystem') { throw "Invalid folder: $Path" }
    for ($parent = $dir; $null -ne $parent; $parent = $parent.Parent) {
        if ($parent.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Linked folder: $parent" }
    }
    $dir.FullName
}

function Assert-SpofyTarget {
    $null = Resolve-SpofyDirectory $runner
    $exe = Join-Path $runner $RunnerExe
    if (!(Test-Path -LiteralPath $exe -PathType Leaf) -or
        ((Get-Item -LiteralPath $exe -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Expected a local $RunnerExe in the runner folder."
    }
    $processes = if ($RunnerExe -ieq 'vodka.exe') { 'vodka','vodka-launcher' } else {
        if (!$ConfirmModsSupport -or !(Test-Path -LiteralPath $mods -PathType Container)) {
            throw 'Other runners require an existing mods directory and documented x64 DLL loading. Verify before using -ConfirmModsSupport.'
        }
        [IO.Path]::GetFileNameWithoutExtension($RunnerExe)
    }
    if (Get-Process -Name $processes -ErrorAction SilentlyContinue) {
        throw "Close $RunnerExe and the game before installing."
    }
    foreach ($path in @($mods, $stuff, $languages)) {
        if (Test-Path -LiteralPath $path) { $null = Resolve-SpofyDirectory $path }
    }
    foreach ($dir in @($runner, $mods, (Join-Path $runner 'plugins'))) {
        if (!(Test-Path -LiteralPath $dir -PathType Container)) { continue }
        $conflict = Get-ChildItem -LiteralPath $dir -Force -File | Where-Object {
            $_.Name -match '^(Spofy.*|Menyoo.*|dxgi|version)\.(dll|asi)$'
        } | Select-Object -First 1
        if ($conflict) { throw "Possible duplicate loader. Inspect first: $($conflict.FullName)" }
    }
}

function Get-SpofyPackage([string]$Stage) {
    try {
        $release = Invoke-RestMethod -Uri "https://api.github.com/repos/$project/releases/latest" -TimeoutSec 30
    } catch {
        if ($_.Exception.Response -and [int]$_.Exception.Response.StatusCode -eq 404) {
            throw 'No stable Spofy release available. No files installed.'
        }
        throw
    }
    $tag = $release.tag_name
    if ($release.draft -or $release.prerelease -or $tag -cnotmatch '^v\d+\.\d+\.\d+$') { throw 'Unexpected release.' }
    $root = "Spofy-$tag-Windows-x64"
    $asset = @($release.assets | Where-Object { $_.name -ceq "$root.zip" })
    $url = "https://github.com/$project/releases/download/$tag/$root.zip"
    if ($asset.Count -ne 1 -or $asset[0].browser_download_url -cne $url -or
        $asset[0].digest -notmatch '^sha256:[0-9a-f]{64}$') { throw 'Missing verified Windows x64 archive.' }
    $archive = Join-Path $Stage 'package.zip'
    Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $archive -TimeoutSec 180
    if ("sha256:$((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash)" -ne $asset[0].digest) {
        throw 'Spofy ZIP SHA-256 mismatch.'
    }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [IO.Compression.ZipFile]::OpenRead($archive)
    try {
        # Only extract the mods build and translations. Never use an archive path as a destination.
        foreach ($entry in $zip.Entries) {
            if ($entry.FullName -ceq "$root/bins/both/Spofy.dll") {
                $name = 'Spofy.dll'
                $limit = 128MB
            } elseif ($entry.FullName -cmatch ("^" + [regex]::Escape($root) + '/Spofy/languages/([a-z]{2}-[A-Z]{2}\.json)$')) {
                $name = $Matches[1]
                $limit = 8MB
            } else { continue }
            if ($entry.Length -le 0 -or $entry.Length -gt $limit) { throw "Unexpected size: $name" }
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $Stage $name), $false)
        }
    } finally { $zip.Dispose() }
    Write-Host "Spofy $tag | $($asset[0].digest)"
}

function Build-SpofyPackage([string]$Stage) {
    $root = Resolve-SpofyDirectory $SourceRoot
    if (!(Test-Path -LiteralPath (Join-Path $root 'proxy\Cargo.toml'))) { throw 'Use the full Spofy source tree.' }
    $target = Join-Path $root 'target\spofy-runner'
    Push-Location -LiteralPath $root
    try {
        & cargo build --release --target x86_64-pc-windows-msvc --target-dir $target -p spofy-trainer-proxy --no-default-features --features 'coop,proxy-asi' --lib
        if ($LASTEXITCODE -ne 0) { throw 'Spofy build failed.' }
        Copy-Item -LiteralPath (Join-Path $target 'x86_64-pc-windows-msvc\release\dxgi.dll') -Destination (Join-Path $Stage 'Spofy.dll')
        Get-ChildItem -LiteralPath 'config\languages' -File -Filter '*.json' | Copy-Item -Destination $Stage
    } finally { Pop-Location }
}

if (![Environment]::Is64BitOperatingSystem -or $env:OS -ne 'Windows_NT') { throw 'Windows x64 required.' }
$game = Resolve-SpofyDirectory $GameDir
$runner = Resolve-SpofyDirectory $RunnerDir
if (!(Get-ChildItem -LiteralPath $game -Filter '*.rpf' -File | Select-Object -First 1)) { throw 'Choose the game data folder containing .rpf files.' }
if ($runner -eq $game -or $runner.StartsWith($game.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Select a separate runner folder outside the game.'
}
if ($RunnerExe -notmatch '^[\p{L}\p{N}_-][\p{L}\p{N}_. ()-]*\.exe$') {
    throw 'RunnerExe must be a plain executable filename, without a path or wildcards.'
}
$mods = Join-Path $runner 'mods'
if ($game -eq $mods -or $game.StartsWith($mods + '\', [StringComparison]::OrdinalIgnoreCase)) {
    throw 'The game data folder cannot be inside the mods directory.'
}
$stuff = Join-Path $mods 'Spofy'
$languages = Join-Path $stuff 'languages'
$dll = Join-Path $mods 'Spofy.dll'
Assert-SpofyTarget
$action = if ($BuildFromSource) { 'Build Spofy from source and install' } else { 'Fetch verified Spofy release and install' }
if (!$PSCmdlet.ShouldProcess($dll, $action)) { return }

$stage = Join-Path ([IO.Path]::GetTempPath()) ('Spofy-' + [guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $stage
try {
    if ($BuildFromSource) { Build-SpofyPackage $stage } else { Get-SpofyPackage $stage }
    $binary = Join-Path $stage 'Spofy.dll'
    $hash = (Get-FileHash -LiteralPath $binary -Algorithm SHA256).Hash
    $packs = @(Get-ChildItem -LiteralPath $stage -File -Filter '*.json')
    if ($packs.Name -notcontains 'ru-RU.json' -or $packs.Name -notcontains 'en-US.json') { throw 'Incomplete language packs.' }
    Assert-SpofyTarget
    $null = [IO.Directory]::CreateDirectory($languages)
    foreach ($pack in $packs) {
        $dest = Join-Path $languages $pack.Name
        if (!(Test-Path -LiteralPath $dest)) { [IO.File]::Copy($pack.FullName, $dest, $false) }
    }
    # Only import known data files from the same runner. Never load old code.
    $legacy = Join-Path $mods 'menyooStuff'
    if (Test-Path -LiteralPath $legacy -PathType Container) {
        $legacy = Resolve-SpofyDirectory $legacy
        foreach ($name in @('menyooConfig.ini','keybinds.ini','Favourites.ini','MenuFavourites.tsv','teleports.json','saved_outfits.json','startup_preset.ini')) {
            $sourceFile = Join-Path $legacy $name
            $newName = if ($name -eq 'menyooConfig.ini') { 'spofyConfig.ini' } else { $name }
            $destination = Join-Path $stuff $newName
            if ((Test-Path -LiteralPath $sourceFile -PathType Leaf) -and
                !(Test-Path -LiteralPath $destination) -and
                !((Get-Item -LiteralPath $sourceFile -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
                [IO.File]::Copy($sourceFile, $destination, $false)
            }
        }
    }
    # Publish the DLL last and never overwrite another mod.
    $pending = Join-Path $mods ([IO.Path]::GetRandomFileName() + '.tmp')
    try {
        [IO.File]::Copy($binary, $pending, $false)
        if ((Get-FileHash -LiteralPath $pending -Algorithm SHA256).Hash -ne $hash) { throw 'Copy verification failed.' }
        [IO.File]::Move($pending, $dll)
    } finally { if (Test-Path -LiteralPath $pending) { Remove-Item -LiteralPath $pending } }
    if ((Get-FileHash -LiteralPath $dll -Algorithm SHA256).Hash -ne $hash) { throw 'Installed file verification failed.' }
    Write-Output "Installed Spofy | $dll | SHA256 $hash"
} finally {
    # The stage only contains files created by this invocation.
    Get-ChildItem -LiteralPath $stage -File | Remove-Item
    Remove-Item -LiteralPath $stage
}

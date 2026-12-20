#requires -Version 5.1
[CmdletBinding(SupportsShouldProcess)]
param(
    [Parameter(Mandatory)][string]$GameDir,
    [Parameter(Mandatory)][string]$RunnerDir,
    [string]$RunnerExe = 'vodka.exe',
    [switch]$ConfirmModsSupport,
    [ValidateSet('Both','Trainer','Online')][string]$Edition = 'Both',
    [ValidatePattern('^(latest|v[0-9]+[.][0-9]+[.][0-9]+)$')][string]$ReleaseTag = 'latest',
    [switch]$BuildFromSource,
    [string]$SourceRoot = (Join-Path $PSScriptRoot '..\..\..')
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$project = 'Makedonskiyy/Spofy'
$mode = $Edition.ToLowerInvariant()
if ($BuildFromSource -and $PSBoundParameters.ContainsKey('ReleaseTag')) {
    throw 'Select either a release tag or a local source build.'
}
if ($ReleaseTag -cnotmatch '^(latest|v[0-9]+[.][0-9]+[.][0-9]+)\z') { throw 'Invalid release tag.' }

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
    $endpoint = if ($ReleaseTag -eq 'latest') { 'latest' } else { "tags/$ReleaseTag" }
    try {
        $release = Invoke-RestMethod -Uri "https://api.github.com/repos/$project/releases/$endpoint" -TimeoutSec 30
    } catch {
        if ($_.Exception.Response -and [int]$_.Exception.Response.StatusCode -eq 404) {
            throw "Stable Spofy release $ReleaseTag unavailable. No files installed."
        }
        throw
    }
    $tag = $release.tag_name
    if ($release.draft -or $release.prerelease -or $tag -cnotmatch '^v\d+\.\d+\.\d+$') { throw 'Unexpected release.' }
    if ($ReleaseTag -ne 'latest' -and $ReleaseTag -cne $tag) { throw 'Release tag mismatch.' }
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
        # Extract only the selected build, game data and translations. Never use an archive path as a destination.
        foreach ($entry in $zip.Entries) {
            if ($entry.FullName -ceq "$root/bins/$mode/Spofy.dll") {
                $name = 'Spofy.dll'
                $limit = 128MB
            } elseif ($entry.FullName -ceq "$root/Spofy/rvas.json") {
                $name = 'rvas.json'
                $limit = 1MB
            } elseif ($entry.FullName -ceq "$root/Spofy/names.json") {
                $name = 'names.json'
                $limit = 16MB
            } elseif ($entry.FullName -cmatch ("^" + [regex]::Escape($root) + '/Spofy/languages/([a-z]{2}-[A-Z]{2}\.json)$')) {
                $name = $Matches[1]
                $limit = 8MB
            } else { continue }
            if ($entry.Length -le 0 -or $entry.Length -gt $limit) { throw "Unexpected size: $name" }
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $Stage $name), $false)
        }
    } finally { $zip.Dispose() }
    if (!(Test-Path -LiteralPath (Join-Path $Stage 'Spofy.dll') -PathType Leaf)) {
        throw "$tag has no $mode build for mods. Select another edition or release."
    }
    if ([version]$tag.Substring(1) -ge [version]'4.6.1') { Assert-SpofyData $Stage }
    else { Write-Warning 'Legacy package. Without a matching map, only the overlay works.' }
    Write-Host "Spofy $tag ($mode) | $($asset[0].digest)"
}

function Assert-SpofyData([string]$Stage) {
    $map = Join-Path $Stage 'rvas.json'
    $catalog = Join-Path $Stage 'names.json'
    if (!(Test-Path -LiteralPath $map -PathType Leaf) -or !(Test-Path -LiteralPath $catalog -PathType Leaf)) {
        throw 'Missing Spofy game data.'
    }
    $entry = ([IO.File]::ReadAllText($map) | ConvertFrom-Json).hooks.main_tick_callsite
    if (!$entry -or $entry -match '^(0x)?0+$' -or
        [IO.File]::ReadAllText($catalog) -notmatch '"vehicles"\s*:\s*\{\s*"') {
        throw 'Invalid Spofy game data.'
    }
}

function Build-SpofyPackage([string]$Stage) {
    $root = Resolve-SpofyDirectory $SourceRoot
    if (!(Test-Path -LiteralPath (Join-Path $root 'proxy\Cargo.toml'))) { throw 'Use the full Spofy source tree.' }
    $target = Join-Path $root 'target\spofy-runner'
    Push-Location -LiteralPath $root
    try {
        $features = switch ($mode) {
            'trainer' { 'proxy-asi' }
            'online' { 'coop-standalone,proxy-asi' }
            'both' { 'coop,proxy-asi' }
        }
        if ($mode -ne 'online') { & .\scripts\prepare-vehicle-art.ps1 }
        & cargo build --release --target x86_64-pc-windows-msvc --target-dir $target -p spofy-trainer-proxy --no-default-features --features $features --lib
        if ($LASTEXITCODE -ne 0) { throw 'Spofy build failed.' }
        Copy-Item -LiteralPath (Join-Path $target 'x86_64-pc-windows-msvc\release\dxgi.dll') -Destination (Join-Path $Stage 'Spofy.dll')
        Copy-Item -LiteralPath 'config\rvas.json','config\names.json' -Destination $Stage
        Assert-SpofyData $Stage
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
$action = if ($BuildFromSource) { "Build Spofy ($mode) from source and install" } else { "Install verified Spofy $ReleaseTag ($mode)" }
if (!$PSCmdlet.ShouldProcess($dll, $action)) { return }

$stage = Join-Path ([IO.Path]::GetTempPath()) ('Spofy-' + [guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $stage
try {
    if ($BuildFromSource) { Build-SpofyPackage $stage } else { Get-SpofyPackage $stage }
    $binary = Join-Path $stage 'Spofy.dll'
    $hash = (Get-FileHash -LiteralPath $binary -Algorithm SHA256).Hash
    $packs = @(Get-ChildItem -LiteralPath $stage -File -Filter '*.json' | Where-Object Name -Match '^[a-z]{2}-[A-Z]{2}\.json$')
    if ($packs.Name -notcontains 'ru-RU.json' -or $packs.Name -notcontains 'en-US.json') { throw 'Incomplete language packs.' }
    Assert-SpofyTarget
    $null = [IO.Directory]::CreateDirectory($languages)
    foreach ($file in 'rvas.json','names.json') {
        $src = Join-Path $stage $file
        $dest = Join-Path $stuff $file
        if ((Test-Path -LiteralPath $src) -and !(Test-Path -LiteralPath $dest)) { [IO.File]::Copy($src, $dest, $false) }
    }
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
    Write-Output "Installed Spofy ($mode) | $dll | SHA256 $hash"
} finally {
    # The stage only contains files created by this invocation.
    Get-ChildItem -LiteralPath $stage -File | Remove-Item
    Remove-Item -LiteralPath $stage
}

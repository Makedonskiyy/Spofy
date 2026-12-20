# Local-only fixtures. Never fetch a release or launch the game.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$install = Join-Path $PSScriptRoot '..\skills\install-spofy\scripts\Install-Spofy.ps1'
$fixture = Join-Path ([IO.Path]::GetTempPath()) ('SpofyTest-' + [guid]::NewGuid().ToString('N'))
$game = Join-Path $fixture 'Game Data'
$runner = Join-Path $fixture 'Runner'
$mods = Join-Path $runner 'mods'
$zipPath = Join-Path $fixture 'release.zip'
$archive = 'Spofy-v4.6.1-Windows-x64.zip'
$params = @{ GameDir = $game; RunnerDir = $runner }

function Get-Process { param($Name, $ErrorAction) if ($Name -contains $runningFixture) { return $true } }
function Invoke-RestMethod {
    param($Uri, $TimeoutSec)
    $endpoint = if ($requestedTag) { "tags/$requestedTag" } else { 'latest' }
    if ($Uri -cne "https://api.github.com/repos/Makedonskiyy/Spofy/releases/$endpoint") { throw 'Wrong repository' }
    @{tag_name='v4.6.1'; assets=@(@{
        name=$archive
        digest="sha256:$fixtureHash"
        browser_download_url="https://github.com/Makedonskiyy/Spofy/releases/download/v4.6.1/$archive"
    })}
}
function Invoke-WebRequest {
    param([switch]$UseBasicParsing, $Uri, $OutFile, $TimeoutSec)
    [IO.File]::Copy($zipPath, $OutFile)
}
function Assert-SpofyFailure([string]$Expected) {
    try { & $install @params } catch {
        if ($_.Exception.Message -like "*$Expected*") { return }
        throw
    }
    throw "Expected failure: $Expected"
}
try {
    $null = [IO.Directory]::CreateDirectory($game)
    $null = [IO.Directory]::CreateDirectory($runner)
    [IO.File]::WriteAllText((Join-Path $game 'example.rpf'), 'untouched')
    Assert-SpofyFailure 'vodka.exe'
    [IO.File]::WriteAllText((Join-Path $runner 'vodka.exe'), 'fixture')
    & $install @params -WhatIf
    if (Test-Path -LiteralPath $mods) { throw 'WhatIf touched mods' }
    $zip = [IO.Compression.ZipFile]::Open($zipPath, 'Create')
    try {
        foreach ($file in 'names.json','rvas.json') {
            $null = [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, (Join-Path $PSScriptRoot "..\config\$file"), "Spofy-v4.6.1-Windows-x64/Spofy/$file")
        }
        foreach ($name in @('bins/both/Spofy.dll','bins/trainer/Spofy.dll','bins/online/Spofy.dll','Spofy/languages/en-US.json',
            'Spofy/languages/ru-RU.json','Spofy/plugins/extra.dll','../game.exe','dxgi.dll')) {
            $writer = [IO.StreamWriter]::new($zip.CreateEntry("Spofy-v4.6.1-Windows-x64/$name").Open())
            try { $writer.Write($name) } finally { $writer.Dispose() }
        }
    } finally { $zip.Dispose() }
    $fixtureHash = '0' * 64
    Assert-SpofyFailure 'SHA-256 mismatch'
    if (Test-Path -LiteralPath $mods) { throw 'Wrote unverified files' }
    $fixtureHash = (Get-FileHash -LiteralPath $zipPath).Hash
    $null = [IO.Directory]::CreateDirectory((Join-Path $mods 'Spofy\languages'))
    $ini = Join-Path $mods 'Spofy\spofyConfig.ini'
    $translation = Join-Path $mods 'Spofy\languages\ru-RU.json'
    [IO.File]::WriteAllText($ini, 'my settings')
    [IO.File]::WriteAllText($translation, 'my translation')
    & $install @params
    Assert-SpofyFailure 'duplicate loader'
    if ([IO.File]::ReadAllText((Join-Path $mods 'Spofy.dll')) -cne 'bins/both/Spofy.dll' -or
        [IO.File]::ReadAllText($ini) -cne 'my settings' -or [IO.File]::ReadAllText($translation) -cne 'my translation' -or
        !(Test-Path -LiteralPath (Join-Path $mods 'Spofy\languages\en-US.json')) -or
        @(Get-ChildItem -LiteralPath $mods -Recurse -File).Count -ne 6 -or
        !(Test-Path -LiteralPath (Join-Path $mods 'Spofy\rvas.json')) -or
        !(Test-Path -LiteralPath (Join-Path $mods 'Spofy\names.json')) -or
        @(Get-ChildItem -LiteralPath $game -File).Count -ne 1) { throw 'Unexpected installation contents' }
    foreach ($edition in @('Trainer','Online','Both')) {
        $target = Join-Path $fixture $edition
        $null = [IO.Directory]::CreateDirectory($target)
        [IO.File]::WriteAllText((Join-Path $target 'vodka.exe'), 'fixture')
        $requestedTag = 'v4.6.1'
        & $install -GameDir $game -RunnerDir $target -Edition $edition -ReleaseTag $requestedTag
        $expected = "bins/$($edition.ToLowerInvariant())/Spofy.dll"
        if ([IO.File]::ReadAllText((Join-Path $target 'mods\Spofy.dll')) -cne $expected) { throw "Wrong edition: $edition" }
    }
    $params.RunnerDir = $secondTarget = Join-Path $fixture 'Wrong Tag'
    $null = [IO.Directory]::CreateDirectory($secondTarget)
    [IO.File]::WriteAllText((Join-Path $secondTarget 'vodka.exe'), 'fixture')
    $params.ReleaseTag = $requestedTag = 'v4.6.2'
    Assert-SpofyFailure 'Release tag mismatch'
    $requestedTag = $null
    $params.Remove('ReleaseTag')
    $zip = [IO.Compression.ZipFile]::Open($zipPath, 'Update')
    try { $zip.GetEntry('Spofy-v4.6.1-Windows-x64/Spofy/rvas.json').Delete() } finally { $zip.Dispose() }
    $fixtureHash = (Get-FileHash -LiteralPath $zipPath).Hash
    Assert-SpofyFailure 'Missing Spofy game data'
    $zip = [IO.Compression.ZipFile]::Open($zipPath, 'Update')
    try {
        $null = [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, (Join-Path $PSScriptRoot '..\config\rvas.json'), 'Spofy-v4.6.1-Windows-x64/Spofy/rvas.json')
    } finally { $zip.Dispose() }
    $params.Edition = 'Online'
    $zip = [IO.Compression.ZipFile]::Open($zipPath, 'Update')
    try { $zip.GetEntry('Spofy-v4.6.1-Windows-x64/bins/online/Spofy.dll').Delete() } finally { $zip.Dispose() }
    $fixtureHash = (Get-FileHash -LiteralPath $zipPath).Hash
    Assert-SpofyFailure 'no online build for mods'
    if (Test-Path -LiteralPath (Join-Path $secondTarget 'mods')) { throw 'Substituted an unavailable edition' }
    $params.Remove('Edition')
    $params.RunnerDir = $runner
    # Exercise the source path without a compiler or the real workspace.
    $source = Join-Path $fixture 'Source'
    $null = [IO.Directory]::CreateDirectory((Join-Path $source 'proxy'))
    $null = [IO.Directory]::CreateDirectory((Join-Path $source 'config\languages'))
    [IO.File]::WriteAllText((Join-Path $source 'proxy\Cargo.toml'), 'fixture')
    foreach ($lang in @('ru-RU','en-US')) {
        [IO.File]::WriteAllText((Join-Path $source "config\languages\$lang.json"), '{}')
    }
    foreach ($file in 'names.json','rvas.json') {
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot "..\config\$file") -Destination (Join-Path $source 'config')
    }
    $null = [IO.Directory]::CreateDirectory((Join-Path $source 'scripts'))
    [IO.File]::WriteAllText((Join-Path $source 'scripts\prepare-vehicle-art.ps1'), '[IO.File]::WriteAllText((Join-Path $PWD "art.ready"), "ok")')
    function cargo {
        if (!(Test-Path -LiteralPath (Join-Path $source 'art.ready'))) { throw 'Vehicle artwork was not prepared' }
        if ($args -notcontains 'coop,proxy-asi' -or $args -notcontains '--no-default-features') {
            throw 'Wrong proxy variant'
        }
        $out = Join-Path $source 'target\spofy-runner\x86_64-pc-windows-msvc\release'
        $null = [IO.Directory]::CreateDirectory($out)
        [IO.File]::WriteAllText((Join-Path $out 'dxgi.dll'), 'source fixture')
        Set-Variable -Name LASTEXITCODE -Value 0 -Scope 1
    }
    $second = Join-Path $fixture 'Second Runner'
    $null = [IO.Directory]::CreateDirectory($second)
    [IO.File]::WriteAllText((Join-Path $second 'vodka.exe'), 'fixture')
    $old = Join-Path $second 'mods\menyooStuff'
    $null = [IO.Directory]::CreateDirectory($old)
    $null = [IO.Directory]::CreateDirectory((Join-Path $second 'mods\Spofy'))
    [IO.File]::WriteAllText((Join-Path $old 'menyooConfig.ini'), 'legacy')
    [IO.File]::WriteAllText((Join-Path $old 'keybinds.ini'), 'old keys')
    [IO.File]::WriteAllText((Join-Path $old 'plugin.dll'), 'old plugin')
    [IO.File]::WriteAllText((Join-Path $second 'mods\Spofy\keybinds.ini'), 'new keys')
    & $install -SourceRoot $source -GameDir $game -RunnerDir $second -BuildFromSource
    if ([IO.File]::ReadAllText((Join-Path $second 'mods\Spofy\spofyConfig.ini')) -cne 'legacy' -or
        [IO.File]::ReadAllText((Join-Path $old 'menyooConfig.ini')) -cne 'legacy' -or
        [IO.File]::ReadAllText((Join-Path $second 'mods\Spofy\keybinds.ini')) -cne 'new keys' -or
        (Test-Path -LiteralPath (Join-Path $second 'mods\Spofy\plugin.dll'))) { throw 'Legacy import failed' }
    if ([IO.File]::ReadAllText((Join-Path $second 'mods\Spofy.dll')) -cne 'source fixture') {
        throw 'Missing source build'
    }
    # A folder named mods is insufficient to identify a compatible loader.
    $custom = Join-Path $fixture 'Custom path\My Runner'
    $null = [IO.Directory]::CreateDirectory($custom)
    $params = @{ GameDir = $game; RunnerDir = $custom; RunnerExe = '..\vodka.exe' }
    Assert-SpofyFailure 'plain executable filename'
    $params.RunnerExe = 'Other Host.exe'
    [IO.File]::WriteAllText((Join-Path $custom $params.RunnerExe), 'fixture')
    $params.ConfirmModsSupport = $true
    Assert-SpofyFailure 'existing mods'
    $customMods = Join-Path $custom 'mods'
    $null = [IO.Directory]::CreateDirectory($customMods)
    $params.ConfirmModsSupport = $false
    Assert-SpofyFailure 'documented x64'
    $params.ConfirmModsSupport = $true
    $runningFixture = 'Other Host'
    Assert-SpofyFailure 'Close Other Host.exe'
    $runningFixture = $null
    & $install @params -WhatIf
    if (@(Get-ChildItem -LiteralPath $customMods -Force).Count) { throw 'Unexpected changes before install' }
    & $install @params
    if (!(Test-Path -LiteralPath (Join-Path $customMods 'Spofy.dll'))) { throw 'Wrong runner target' }
    Write-Output 'Spofy installer checks passed.'
} finally {
    $resolved = (Resolve-Path -LiteralPath $fixture).ProviderPath
    if ($resolved -eq [IO.Path]::GetFullPath($fixture) -and (Split-Path $resolved -Leaf) -match '^SpofyTest-[0-9a-f]{32}$') {
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}

# Build input only. Spofy never contacts an artwork host at runtime.
[CmdletBinding()]
param([string]$Archive)
$ErrorActionPreference = 'Stop'
$sha = 'd871321559584517f2a1056e2165ff443b84294c501e025e06b2fc06a4961711'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$root = Split-Path $PSScriptRoot -Parent
$out = Join-Path $root 'target/spofy-art'
$null = [IO.Directory]::CreateDirectory($out)
if (!$Archive) {
    $Archive = Join-Path $out 'previews.zip'
    if (!(Test-Path -LiteralPath $Archive)) {
        $url = 'https://github.com/afkarxyz/menyoo-dx12/releases/download/previews/previews.zip'
        $tmp = Join-Path $out ([IO.Path]::GetRandomFileName())
        try {
            Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $tmp -TimeoutSec 90
            if ((Get-FileHash -LiteralPath $tmp).Hash -ne $sha) {
                throw 'Menyoo vehicle artwork digest mismatch.'
            }
            [IO.File]::Move($tmp, $Archive)
        } finally {
            if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp }
        }
    }
}
$Archive = (Resolve-Path -LiteralPath $Archive).Path
if ((Get-FileHash -LiteralPath $Archive).Hash -ne $sha) {
    throw 'Menyoo vehicle artwork digest mismatch.'
}
# Fixed-size sorted index (little endian u64 ID, u32 offset, u32 length).
# Only the exact catalog IDs are used. No executable files or extraction.
$catalog = [IO.File]::ReadAllText((Join-Path $root 'config\names.json'))
$ids = [string[]]@(($catalog | ConvertFrom-Json).vehicles.PSObject.Properties.Name | ForEach-Object { $_.Substring(2).ToLowerInvariant() })
[Array]::Sort($ids, [StringComparer]::Ordinal)
if ($ids.Count -ne 327) { throw "Unexpected vehicle catalog size $($ids.Count)" }
$zip = [IO.Compression.ZipFile]::OpenRead($Archive)
function Write-PreviewTable($kind, $ids, $files, $expected) {
    $stream = [IO.MemoryStream]::new()
    $writer = [IO.BinaryWriter]::new($stream)
    try {
        $seen = @{}
        $offset = 16 * $ids.Count
        for ($i = 0; $i -lt $ids.Count; $i++) {
            $id = $ids[$i]
            $name = $files[$id]
            $entry = $zip.GetEntry("menyooStuff/Previews/$kind/$name")
            if (!$entry -or !$entry.Length) { throw "Missing $kind $id" }
            $stream.Position = 16 * $i
            $writer.Write([Convert]::ToUInt64($id, 16))
            if (!$seen.ContainsKey($name)) { $seen[$name] = $offset }
            $writer.Write([uint32]$seen[$name])
            $writer.Write([uint32]$entry.Length)
            if ($seen[$name] -ne $offset) { continue }
            $stream.Position = $offset
            $source = $entry.Open()
            try { $source.CopyTo($stream) } finally { $source.Dispose() }
            $offset = $stream.Position
        }
        $dest = Join-Path $out "$kind.bin"
        [IO.File]::WriteAllBytes($dest, $stream.ToArray())
        if ((Get-FileHash -LiteralPath $dest).Hash -ne $expected) { throw "Invalid embedded $kind data" }
        Write-Host "Prepared $($ids.Count) embedded $kind previews ($offset bytes)."
    } finally {
        $writer.Dispose()
        $stream.Dispose()
    }
}
try {
    $vehicles = @{}
    foreach ($id in $ids) { $vehicles[$id] = "$id.webp" }
    Write-PreviewTable vehicles $ids $vehicles '927e7abe667a1eebf85d8aeb3a52fa2c8b1ecd016a144d7343e6313deb81ffee'
    $weapons = @{}
    $reader = [IO.StreamReader]::new($zip.GetEntry('menyooStuff/Previews/weapons/index.txt').Open())
    try {
        while ($null -ne ($line = $reader.ReadLine())) {
            if (!$line.Trim()) { continue }
            if ($line -cnotmatch '^([0-9a-f]{8})=([0-9a-f]{8}\.webp)$') { throw "Invalid weapon index: $line" }
            $weapons.Add($Matches[1], $Matches[2])
        }
    } finally { $reader.Dispose() }
    $keys = [string[]]@($weapons.Keys)
    [Array]::Sort($keys, [StringComparer]::Ordinal)
    if ($keys.Count -ne 113) { throw 'Incomplete weapon index.' }
    Write-PreviewTable weapons $keys $weapons '7f4c9b0348cec08c0ed426509c832fc5bd21ba5f1ca8d8b0e5cc3e254e5ac6e1'
} finally {
    $zip.Dispose()
}

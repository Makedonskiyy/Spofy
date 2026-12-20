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
# Only the exact catalog IDs are used. No inventory, code or extraction.
$catalog = [IO.File]::ReadAllText((Join-Path $root 'config\names.json'))
$ids = [string[]]@(($catalog | ConvertFrom-Json).vehicles.PSObject.Properties.Name | ForEach-Object { $_.Substring(2).ToLowerInvariant() })
[Array]::Sort($ids, [StringComparer]::Ordinal)
if ($ids.Count -ne 327) { throw "Unexpected vehicle catalog size $($ids.Count)" }
$zip = [IO.Compression.ZipFile]::OpenRead($Archive)
$stream = [IO.MemoryStream]::new()
$writer = [IO.BinaryWriter]::new($stream)
try {
    $offset = 16 * $ids.Count
    for ($i = 0; $i -lt $ids.Count; $i++) {
        $id = $ids[$i]
        $entry = $zip.GetEntry("menyooStuff/Previews/vehicles/$id.webp")
        if (!$entry -or !$entry.Length) { throw "Missing vehicle $id" }
        $stream.Position = 16 * $i
        $writer.Write([Convert]::ToUInt64($id, 16))
        $writer.Write([uint32]$offset)
        $writer.Write([uint32]$entry.Length)
        $stream.Position = $offset
        $source = $entry.Open()
        try { $source.CopyTo($stream) } finally { $source.Dispose() }
        $offset = $stream.Position
    }
    $dest = Join-Path $out 'vehicles.bin'
    [IO.File]::WriteAllBytes($dest, $stream.ToArray())
    if ((Get-FileHash -LiteralPath $dest).Hash -ne '927e7abe667a1eebf85d8aeb3a52fa2c8b1ecd016a144d7343e6313deb81ffee') {
        throw 'Unexpected embedded vehicle data.'
    }
    Write-Host "Prepared $($ids.Count) embedded vehicle images ($offset bytes)."
} finally {
    $writer.Dispose()
    $stream.Dispose()
    $zip.Dispose()
}

# Scan the packaged Windows clients on the hosted runner before publication.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Directory)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_OS -ne 'Windows') {
    throw 'Windows release scanning requires a Windows Actions runner.'
}
$status = Get-MpComputerStatus
if (!$status.AMServiceEnabled -or !$status.AntivirusEnabled) {
    throw 'Microsoft Defender is not available on the release runner. Publication blocked.'
}
$scanner = Join-Path $env:ProgramFiles 'Windows Defender/MpCmdRun.exe'
if ((Get-AuthenticodeSignature -LiteralPath $scanner).Status -ne 'Valid') {
    throw 'Cannot verify Microsoft Defender command line utility.'
}
if ($status.AntivirusSignatureAge -gt 1) {
    Update-MpSignature
    $status = Get-MpComputerStatus
}
if (!$status.AntivirusSignatureVersion -or $status.AntivirusSignatureAge -gt 1) {
    throw 'Defender signatures are unavailable or stale.'
}
Write-Host "Defender engine $($status.AMEngineVersion), signatures $($status.AntivirusSignatureVersion)"
$archives = @(Get-ChildItem -LiteralPath $Directory -Filter 'Spofy-*-Windows-x64.zip' -File)
if ($archives.Count -ne 2) { throw 'Expected both Windows archives.' }
$started = Get-Date
foreach ($archive in $archives) {
    $dir = Join-Path $env:RUNNER_TEMP ("scan-" + [guid]::NewGuid())
    Expand-Archive -LiteralPath $archive.FullName -DestinationPath $dir
    $files = @(Get-ChildItem -LiteralPath $dir -File -Recurse | Where-Object Extension -in '.dll','.asi','.exe')
    if (!$files.Count) { throw "No executables in $archive" }
    $hashes = $files | Get-FileHash
    foreach ($item in $hashes) {
        & $scanner -Scan -ScanType 3 -File $item.Path
        if ($LASTEXITCODE -ne 0) { throw "Defender scan failed for $($item.Path)" }
        if ((Get-FileHash -LiteralPath $item.Path).Hash -ne $item.Hash) {
            throw 'Scanned file changed or was removed.'
        }
    }
    Write-Host "Scanned $($files.Count) files in $($archive.Name)"
}
if (Get-MpThreatDetection | Where-Object InitialDetectionTime -ge $started) {
    throw 'Defender reported a detection during verification.'
}

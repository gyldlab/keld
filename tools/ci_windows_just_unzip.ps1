# Compatibility for the exact pinned taiki-e/install-action v2.90.8 Windows
# invocation "unzip -q tmp". This is not a general-purpose ZIP extractor.
param(
    [Parameter(Mandatory)][ValidateSet('Provision','Extract','Verify')][string]$Mode,
    [string]$InstalledPath,
    [string]$CargoBin
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$ArchiveSha = '759f16fb7aa17c5c8b9594b6d4a8c1a6630dfd042cf2b3ff84841454d3d188dc'
$ExeSha = 'a4587e6e6a0f048eb4323d572f97796059e96cb65264fe10330294d38c1fe2dd'
$ArchiveSize = 2252404
$ExeSize = 5818368

function Require([bool]$Condition,[string]$Message) {
    if (-not $Condition) { throw $Message }
}
function Read-PinnedRegular([string]$Path,[long]$Size,[string]$Sha) {
    $item = Get-Item -LiteralPath $Path -Force
    Require (-not $item.PSIsContainer -and -not ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -and $item.Length -eq $Size) 'Unexpected file kind or size'
    $stream = [IO.File]::Open($item.FullName,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::Read)
    try {
        Require ($stream.Length -eq $Size) 'File size changed'
        $bytes = [byte[]]::new([int]$Size)
        $stream.ReadExactly($bytes)
        Require ($stream.ReadByte() -eq -1) 'Unexpected trailing file bytes'
        Require ([Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant() -ceq $Sha) 'Pinned SHA256 mismatch'
        return ,$bytes
    } finally { $stream.Dispose() }
}

if ($Mode -ceq 'Extract') {
    Require (-not $InstalledPath -and -not $CargoBin) 'Extraction accepts no paths'
    # Upstream has already downloaded and verified this extensionless file.
    # Recheck the same immutable bytes consumed by ZipArchive.
    $archive = Read-PinnedRegular (Join-Path (Get-Location).ProviderPath 'tmp') $ArchiveSize $ArchiveSha
    $memory = [IO.MemoryStream]::new($archive,$false)
    $zip = [IO.Compression.ZipArchive]::new($memory,[IO.Compression.ZipArchiveMode]::Read)
    try {
        $entries = @($zip.Entries | Where-Object { $_.FullName -ieq 'just.exe' })
        Require ($entries.Count -eq 1 -and $entries[0].FullName -ceq 'just.exe' -and $entries[0].Length -eq $ExeSize) 'Expected exactly one pinned root executable'
        $member = $entries[0].Open()
        try {
            $bytes = [byte[]]::new($ExeSize)
            $member.ReadExactly($bytes)
            Require ($member.ReadByte() -eq -1) 'Unexpected trailing executable bytes'
        } finally { $member.Dispose() }
        Require ([Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant() -ceq $ExeSha) 'Pinned executable SHA256 mismatch'
        # No archive-controlled output path, overwrite, or recursive extraction.
        $output = [IO.File]::Open((Join-Path (Get-Location).ProviderPath 'just.exe'),[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
        try { $output.Write($bytes,0,$bytes.Length); $output.Flush($true) } finally { $output.Dispose() }
        Write-Output 'KELD_JUST_ZIP: exact archive and executable verified'
    } finally { $zip.Dispose(); $memory.Dispose() }
} elseif ($Mode -ceq 'Provision') {
    Require ($IsWindows -and -not $InstalledPath -and -not $CargoBin) 'Windows provisioning only'
    Require ([bool]$env:RUNNER_TEMP -and [bool]$env:GITHUB_PATH) 'Expected hosted runner paths'
    $root = Join-Path $env:RUNNER_TEMP 'keld-just-zip'
    Require (-not (Test-Path -LiteralPath $root)) 'Shim path already exists'
    $null = New-Item -ItemType Directory -Path $root
    $utf8 = [Text.UTF8Encoding]::new($false)
    [IO.File]::WriteAllBytes((Join-Path $root 'extract.ps1'),[IO.File]::ReadAllBytes($PSCommandPath))
    $shim = @'
#!/usr/bin/env bash
set -euo pipefail
if [[ $# != 2 || $1 != -q || $2 != tmp ]]; then
  echo 'KELD_JUST_ZIP: unsupported unzip invocation' >&2
  exit 2
fi
script="$(cd -- "$(dirname -- "$0")" && pwd -P)/extract.ps1"
exec pwsh.exe -NoProfile -NonInteractive -File "$(cygpath -w "$script")" -Mode Extract
'@
    [IO.File]::WriteAllText((Join-Path $root 'unzip'),($shim.Replace("`r`n","`n")+"`n"),$utf8)
    # Git Bash recognizes the shebang on Windows. The step below asserts
    # resolution before the pinned action downloads anything.
    [IO.File]::AppendAllText($env:GITHUB_PATH,$root+[Environment]::NewLine,$utf8)
    Write-Output "KELD_JUST_ZIP: provisioned narrow job-local extractor"
} else {
    Require ($IsWindows -and [bool]$InstalledPath -and [bool]$CargoBin) 'Windows installed verification only'
    $expected = Join-Path $CargoBin 'just.exe'
    if (-not $InstalledPath.EndsWith('.exe',[StringComparison]::OrdinalIgnoreCase)) { $InstalledPath += '.exe' }
    Require ([IO.Path]::GetFullPath($InstalledPath) -ieq [IO.Path]::GetFullPath($expected)) 'PATH selected a different just executable'
    $null = Read-PinnedRegular $expected $ExeSize $ExeSha
    $version = & $expected --version
    Require ($LASTEXITCODE -eq 0 -and @($version).Count -eq 1 -and $version -ceq 'just 1.58.0') 'Wrong installed just version'
    Write-Output "KELD_JUST_ZIP: installed exact just 1.58.0 ($ExeSha)"
}

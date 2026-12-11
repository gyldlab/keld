# Native Windows install of the exact reviewed just release; no ambient ZIP tool.
param(
    [Parameter(Mandatory)][ValidateSet('Install','Extract','Verify', IgnoreCase = $false)][string]$Mode,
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

function Extract-PinnedJust {
    # Check the same immutable bytes consumed by ZipArchive.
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
}
if ($Mode -ceq 'Extract') {
    Require (-not $InstalledPath -and -not $CargoBin) 'Extraction accepts no paths'
    Extract-PinnedJust
} elseif ($Mode -ceq 'Install') {
    Require ($IsWindows -and -not $InstalledPath -and [bool]$CargoBin -and [bool]$env:RUNNER_TEMP) 'Windows installation only'
    $directory = Get-Item -LiteralPath $CargoBin -Force
    Require ($directory.PSIsContainer -and -not ($directory.Attributes -band [IO.FileAttributes]::ReparsePoint)) 'Cargo bin must be an existing real directory'
    # Use fresh private inputs per attempt, including a retry on the same runner.
    $root = Join-Path $env:RUNNER_TEMP ('keld-just-zip-' + [Guid]::NewGuid().ToString('N'))
    Require (-not (Test-Path -LiteralPath $root)) 'Installation path already exists'
    $null = New-Item -ItemType Directory -Path $root
    $archivePath = Join-Path $root 'tmp'
    Invoke-WebRequest -Uri 'https://github.com/casey/just/releases/download/1.58.0/just-1.58.0-x86_64-pc-windows-msvc.zip' -OutFile $archivePath -MaximumRedirection 5 -TimeoutSec 90 -ErrorAction Stop
    Push-Location $root
    try { Extract-PinnedJust } finally { Pop-Location }
    # Run the reviewed disposable regression suite against this same pinned download.
    $controls = Join-Path $PSScriptRoot 'ci_windows_just_unzip.test.ps1'
    $results = @(& ([Environment]::ProcessPath) -NoProfile -NonInteractive -File $controls -Archive $archivePath -EvidenceRoot $root)
    $controlExit = $LASTEXITCODE
    $results | Write-Output
    $expectedResults = @('PASS valid','PASS tampered-same-size','PASS truncated','PASS occupied-output','PINNED ZIP CONTROLS PASS')
    Require ($controlExit -eq 0 -and ($results -join "`n") -ceq ($expectedResults -join "`n")) 'Pinned ZIP regression controls failed or incomplete'
    $bytes = Read-PinnedRegular (Join-Path $root 'just.exe') $ExeSize $ExeSha
    $expected = Join-Path $directory.FullName 'just.exe'
    # Reuse only a verified existing executable. When installing, stage in the
    # same directory so publication is a rename, not a cross-volume copy.
    # A hard stop can leave one stage (up to $ExeSize bytes) in Cargo bin per
    # attempt. Later installs neither reuse nor sweep it. The runner owner
    # can reclaim abandoned stages as part of runner teardown.
    $disposition = 'reused'
    if (-not (Test-Path -LiteralPath $expected)) {
        $staged = Join-Path $directory.FullName ('.keld-just-' + [Guid]::NewGuid().ToString('N') + '.tmp')
        $output = [IO.File]::Open($staged,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
        try {
            try { $output.Write($bytes,0,$bytes.Length); $output.Flush($true) } finally { $output.Dispose() }
            $null = Read-PinnedRegular $staged $ExeSize $ExeSha
            # Never replace a destination that appeared during staging.
            [IO.File]::Move($staged,$expected,$false)
            $disposition = 'published'
        } catch {
            $failure = $_
            # This attempt exclusively created the staging file. Do not touch the destination.
            try { [IO.File]::Delete($staged) }
            catch { Write-Warning 'Could not remove this attempt''s staging file' -WarningAction Continue }
            throw $failure
        }
    }
    $null = Read-PinnedRegular $expected $ExeSize $ExeSha
    Write-Output "KELD_JUST_ZIP: disposition=$disposition executable_sha256=$ExeSha"
} elseif ($Mode -ceq 'Verify') {
    Require ($IsWindows -and [bool]$InstalledPath -and [bool]$CargoBin) 'Windows installed verification only'
    $expected = Join-Path $CargoBin 'just.exe'
    if (-not $InstalledPath.EndsWith('.exe',[StringComparison]::OrdinalIgnoreCase)) { $InstalledPath += '.exe' }
    Require ([IO.Path]::GetFullPath($InstalledPath) -ieq [IO.Path]::GetFullPath($expected)) 'PATH selected a different just executable'
    $null = Read-PinnedRegular $expected $ExeSize $ExeSha
    $version = & $expected --version
    Require ($LASTEXITCODE -eq 0 -and @($version).Count -eq 1 -and $version -ceq 'just 1.58.0') 'Wrong installed just version'
    Write-Output "KELD_JUST_ZIP: installed exact just 1.58.0 ($ExeSha)"
} else {
    throw 'Unsupported Windows just ZIP mode'
}

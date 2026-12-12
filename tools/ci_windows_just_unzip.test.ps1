# Run against the exact public release archive, on a disposable directory only.
param(
    [Parameter(Mandatory)][string]$Archive,
    [Parameter(Mandatory)][string]$EvidenceRoot,
    [switch]$RequireLinkControl
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
# A caller requiring the five-case non-Windows receipt must not pass here on Windows.
if ($RequireLinkControl -and $IsWindows) { throw 'The link-output control requires non-Windows PowerShell' }
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot 'ci_windows_just_unzip.ps1')).Path
$archive = (Resolve-Path -LiteralPath $Archive).Path
$exeSha = 'a4587e6e6a0f048eb4323d572f97796059e96cb65264fe10330294d38c1fe2dd'
$pwsh = [Environment]::ProcessPath
$root = Join-Path (Resolve-Path -LiteralPath $EvidenceRoot).Path ('zip-controls-'+[Guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $root
function Require([bool]$ok,[string]$message) { if (-not $ok) { throw $message } }
function Run-Case([string]$Name,[string]$Mutation,[bool]$Success) {
    $case = Join-Path $root $Name
    $null = New-Item -ItemType Directory -Path $case
    $bytes = [IO.File]::ReadAllBytes($archive)
    if ($Mutation -ceq 'tampered') { $bytes[100] = $bytes[100] -bxor 1 }
    if ($Mutation -ceq 'truncated') { $bytes = $bytes[0..($bytes.Length-2)] }
    [IO.File]::WriteAllBytes((Join-Path $case 'tmp'),$bytes)
    $output = Join-Path $case 'just.exe'
    if ($Mutation -ceq 'occupied') { [IO.File]::WriteAllText($output,'preserve sentinel') }
    if ($Mutation -ceq 'symlink') {
        $sentinel = Join-Path $case 'sentinel'
        [IO.File]::WriteAllText($sentinel,'outside sentinel')
        $null = New-Item -ItemType SymbolicLink -Path $output -Target $sentinel
    }
    Push-Location $case
    try {
        $log = @(& $pwsh -NoProfile -NonInteractive -File $source -Mode Extract 2>&1)
        $exit = $LASTEXITCODE
    } finally { Pop-Location }
    $log | Out-File -LiteralPath (Join-Path $case 'result.log')
    if ($Success) {
        Require ($exit -eq 0 -and (Get-FileHash -LiteralPath $output -Algorithm SHA256).Hash.ToLowerInvariant() -ceq $exeSha) "Valid archive failed: $log"
        Require (@(Get-ChildItem -LiteralPath $case -Force).Count -eq 3) 'Extractor wrote unrelated archive members'
    } else {
        Require ($exit -ne 0) "Invalid archive accepted: $Name"
        # PowerShell may wrap rendered errors in long runner paths. Keep the
        # specific Open/CreateNew refusal, not the formatter-dependent path.
        $expectedFragments = switch -CaseSensitive ($Mutation) {
            'tampered' { 'Pinned SHA256 mismatch' }
            'truncated' { 'Unexpected file kind or size' }
            'occupied' { 'Exception calling "Open" with "4" argument(s)'; 'already exists.' }
            'symlink' { 'Exception calling "Open" with "4" argument(s)'; 'already exists.' }
            default { throw "Unknown negative control: $Mutation" }
        }
        $diagnostic = [regex]::Replace(($log -join ' '), '\s+', ' ')
        foreach ($fragment in @($expectedFragments)) {
            Require ($diagnostic.Contains($fragment)) "Wrong rejection diagnostic for ${Name}: $log"
        }
        if ($Mutation -ceq 'occupied') { Require ([IO.File]::ReadAllText($output) -ceq 'preserve sentinel') 'Existing output modified' }
        elseif ($Mutation -ceq 'symlink') { Require ([IO.File]::ReadAllText($sentinel) -ceq 'outside sentinel') 'Symlink target modified' }
        else { Require (-not (Test-Path -LiteralPath $output)) 'Invalid input created an executable' }
    }
    Write-Output "PASS $Name"
}
Run-Case 'valid' 'none' $true
Run-Case 'tampered-same-size' 'tampered' $false
Run-Case 'truncated' 'truncated' $false
Run-Case 'occupied-output' 'occupied' $false
if (-not $IsWindows) { Run-Case 'symlink-output' 'symlink' $false }
Write-Output 'PINNED ZIP CONTROLS PASS'

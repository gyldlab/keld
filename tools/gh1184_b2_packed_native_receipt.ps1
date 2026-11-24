# Opt-in K8/K10 physical B2 packed-original request. No installer or signing.
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Binary,
    [Parameter(Mandatory = $true)][string]$ProviderRoot,
    [Parameter(Mandatory = $true)][string]$EvidenceDir,
    [switch]$W1ForegroundReleased
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if (-not $W1ForegroundReleased) {
    throw 'W1 foreground UI has not been released: no physical WebView2 run'
}
$root = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$dirty = @(git -C $root status --porcelain=v1)
if ($LASTEXITCODE -ne 0 -or $dirty.Count -ne 0) {
    throw 'Native acceptance requires clean committed source'
}
$head = (git -C $root rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0) { throw 'Source head unavailable' }

$binaryPath = (Resolve-Path -LiteralPath $Binary).ProviderPath
$expectedTarget = 'E:\k8-b2-native-packed-target-w4-20261124\debug\deps\'
if (-not $binaryPath.StartsWith($expectedTarget, [System.StringComparison]::OrdinalIgnoreCase)) {
    throw 'Refuse binary outside the owned native test target'
}
$provider = (Resolve-Path -LiteralPath $ProviderRoot).ProviderPath
$approved = 'D:\WORK\keld-showcase-acceptance\drawio31-desktop-bridge-sdk-6f06049c\node_modules'
if (-not [string]::Equals($provider.TrimEnd('\'), $approved, [System.StringComparison]::OrdinalIgnoreCase)) {
    throw 'Provider must be the old independently qualified pinned three-tree fixture'
}
$names = [ordered]@{
    electron = 'electron\dist\index.js'
    api = '@keld\api\app.js'
    kipc = '@keld\kipc\transport.js'
}
$modules = [ordered]@{}
foreach ($member in $names.GetEnumerator()) {
    $path = Join-Path $provider $member.Value
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Missing provider: $path" }
    $modules[$member.Key] = [ordered]@{
        path = $path
        sha256 = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
        bytes = (Get-Item -LiteralPath $path).Length
    }
}
if (-not (Test-Path -LiteralPath $EvidenceDir)) {
    New-Item -ItemType Directory -Path $EvidenceDir -Force | Out-Null
}
$folder = (Resolve-Path -LiteralPath $EvidenceDir).ProviderPath
$id = [DateTime]::UtcNow.ToString('yyyyMMddTHHmmssfffffffZ')
$stdout = Join-Path $folder "b2-packed-$id.stdout.log"
$stderr = Join-Path $folder "b2-packed-$id.stderr.log"
$receiptPath = Join-Path $folder "b2-packed-$id.receipt.json"
$env:KELD_TEST_PINNED_WINDOWS_PROVIDERS = $provider
$env:KELD_TEST_WINDOWS_CORE_REQUEST_ROUNDTRIP = '1'
$env:KELD_TEST_WINDOWS_CORE_REQUEST_PACKED = '1'
$env:KELD_TEST_WINDOWS_T2_OBSERVE = '1'
$env:RUST_BACKTRACE = '1'
$started = [DateTime]::UtcNow.ToString('o')
$process = Start-Process -FilePath $binaryPath -ArgumentList @('--ignored', '--exact', 'actual_windows_core_original_route', '--nocapture', '--test-threads=1') -WorkingDirectory $root -RedirectStandardOutput $stdout -RedirectStandardError $stderr -PassThru -Wait
$finished = [DateTime]::UtcNow.ToString('o')
$text = [System.IO.File]::ReadAllText($stdout) + [Environment]::NewLine + [System.IO.File]::ReadAllText($stderr)
$required = @(
    'KELD_CORE_B2_PACKED_IMPORTS_CHECKED',
    'KELD_CORE_REQUEST_ROUNDTRIP_OBSERVED',
    'KELD_CORE_TERMINAL_FENCE_DONE',
    'KELD_CORE_REQUEST_ROUNDTRIP_DONE',
    'KELD_CORE_B2_NATIVE_PACKED_DONE',
    'CLOSE_DISPATCHED'
)
$markers = [ordered]@{}
foreach ($marker in $required) { $markers[$marker] = $text.Contains($marker) }
$pass = $process.ExitCode -eq 0
foreach ($marker in $required) { if (-not $markers[$marker]) { $pass = $false } }
$receipt = [ordered]@{
    classification = $(if ($pass) { 'B2_TEST_ONLY_NATIVE_PACKED_REQUEST_PROVED' } else { 'B2_NATIVE_PACKED_NOT_PROVED' })
    scope = 'Ramani app MVP, test-only; no installer, no signing, no production acceptance'
    source_head = $head
    source_clean_before_run = $true
    binary_path = $binaryPath
    binary_sha256 = (Get-FileHash -LiteralPath $binaryPath -Algorithm SHA256).Hash.ToLowerInvariant()
    provider_root = $provider
    provider_modules = $modules
    started_utc = $started
    finished_utc = $finished
    exit_code = $process.ExitCode
    required_markers = $markers
    stdout = $stdout
    stderr = $stderr
    stdout_sha256 = (Get-FileHash -LiteralPath $stdout -Algorithm SHA256).Hash.ToLowerInvariant()
    stderr_sha256 = (Get-FileHash -LiteralPath $stderr -Algorithm SHA256).Hash.ToLowerInvariant()
    separately_authenticated_two_generation_receipt = 'E:\k8-mvp-native-join-evidence-20261124\b2-authenticated-generations.json'
    production_gate_closed = $false
}
$receipt | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $receiptPath -Encoding UTF8
Write-Output "B2_NATIVE_PACKED_RECEIPT=$receiptPath"
Write-Output "B2_NATIVE_PACKED_CLASSIFICATION=$($receipt.classification)"
if (-not $pass) { exit 1 }
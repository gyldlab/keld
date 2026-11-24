# K10-only bounded physical public original BrowserWindow acceptance, test-only.
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$Binary,
    [Parameter(Mandatory=$true)][string]$ExpectedSourceHead,
    [Parameter(Mandatory=$true)][string]$ExpectedBinarySha256,
    [Parameter(Mandatory=$true)][string]$EvidenceDir,
    [switch]$W1ForegroundReleased
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if (-not $W1ForegroundReleased) { throw 'W1 foreground UI is not explicitly released' }
$root = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$stage = 'E:\k8-w6-pack-requalification-20261124\fresh-drawio31-a3f70d52a2ae'
$providerRoot = Join-Path $stage 'node_modules'
$w6Receipt = 'E:\k8-w6-pack-requalification-20261124\W6-NEW-A3F70D52-REQUALIFICATION-SELECTION-RECEIPT.json'
$verifier = Join-Path $PSScriptRoot 'gh1184_b2_new_provider_verify.py'
$folder = [System.IO.Path]::GetFullPath($EvidenceDir)
if (-not (Test-Path -LiteralPath $folder)) { New-Item -ItemType Directory -Force -Path $folder | Out-Null }
$head = (git -C $root rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0 -or $head -ne $ExpectedSourceHead) { throw "Unexpected source head $head" }
$dirty = @(git -C $root status --porcelain=v1)
if ($LASTEXITCODE -ne 0 -or $dirty.Count -ne 0) { throw 'Native test needs clean committed source' }
$bin = (Resolve-Path -LiteralPath $Binary).ProviderPath
$target = 'E:\k8-b2-native-packed-target-w4-20261124\debug\deps\'
if (-not $bin.StartsWith($target, [System.StringComparison]::OrdinalIgnoreCase)) {
    throw 'Foreign test binary outside W4 isolated target'
}
$binHash = (Get-FileHash -LiteralPath $bin -Algorithm SHA256).Hash
if ($binHash -ne $ExpectedBinarySha256) { throw 'Native test binary differs from reviewed build' }
$busy = @(Get-CimInstance Win32_Process | Where-Object {
    $_.Name -match '^(native_renderer_joint_main|keld-host)\.exe$' -or
    ($_.Name -eq 'bun.exe' -and $_.CommandLine -match 'b2-original-request-role')
})
if ($busy.Count -ne 0) { throw 'Foreground native UI already occupied' }
$verified = & py -3 -B $verifier --receipt $w6Receipt --stage $stage 2>&1
if ($LASTEXITCODE -ne 0 -or -not (($verified -join [Environment]::NewLine).Contains('B2_NEW_PROVIDER_INDEPENDENT_REHASH_MATCH_TEST_ONLY'))) {
    throw "W6 exact provider changed: $verified"
}
$stamp = [DateTime]::UtcNow.ToString('yyyyMMddTHHmmssfffffffZ')
$outFile = Join-Path $folder "b2-public-sdk-$stamp.stdout.log"
$errFile = Join-Path $folder "b2-public-sdk-$stamp.stderr.log"
$receiptFile = Join-Path $folder "b2-public-sdk-$stamp.receipt.json"
foreach ($path in @($outFile,$errFile,$receiptFile)) {
    if (Test-Path -LiteralPath $path) { throw "Evidence collision: $path" }
}
Remove-Item Env:\KELD_TEST_WINDOWS_CORE_REQUEST_PACKED -ErrorAction SilentlyContinue
$env:KELD_TEST_PINNED_WINDOWS_PUBLIC_PROVIDERS = $providerRoot
$env:KELD_TEST_WINDOWS_CORE_REQUEST_PUBLIC_SDK = '1'
$env:KELD_TEST_WINDOWS_CORE_REQUEST_ROUNDTRIP = '1'
$env:KELD_TEST_WINDOWS_T2_OBSERVE = '1'
$env:RUST_BACKTRACE = '1'
$started = [DateTime]::UtcNow.ToString('o')
# PowerShell 5.1 Start-Process -PassThru with redirected logs returns a
# NULL ExitCode after WaitForExit; witnessed for harmless exit 0 AND exit 17.
# Use the real .NET Process handle and stream byte copies instead. The native
# UI still launches normally; only the observer changes, never Host authority.
$info = New-Object System.Diagnostics.ProcessStartInfo
$info.FileName = $bin
$info.Arguments = '--ignored --exact actual_windows_core_original_route --nocapture --test-threads=1'
$info.WorkingDirectory = $root
$info.UseShellExecute = $false
$info.RedirectStandardOutput = $true
$info.RedirectStandardError = $true
$info.CreateNoWindow = $false
$process = New-Object System.Diagnostics.Process
$process.StartInfo = $info
$outSink = [System.IO.File]::Create($outFile)
$errSink = [System.IO.File]::Create($errFile)
try {
    if (-not $process.Start()) { throw 'OS refused native test process start' }
    $outTask = $process.StandardOutput.BaseStream.CopyToAsync($outSink)
    $errTask = $process.StandardError.BaseStream.CopyToAsync($errSink)
    $timedOut = -not $process.WaitForExit(90000)
    if ($timedOut) {
        $process.Kill()
        $process.WaitForExit(10000) | Out-Null
    }
    $copiesComplete = ($outTask.Wait(10000) -and $errTask.Wait(10000))
    if (-not $copiesComplete) { throw 'Native stdout/stderr byte copies did not quiesce' }
    $process.Refresh()
    $exitCode = if ($timedOut) { -1 } else { [int]$process.ExitCode }
}
finally {
    $outSink.Dispose()
    $errSink.Dispose()
    $process.Dispose()
}
$finished = [DateTime]::UtcNow.ToString('o')
$raw = [System.IO.File]::ReadAllText($outFile) + [Environment]::NewLine + [System.IO.File]::ReadAllText($errFile)
$required = @(
    'KELD_CORE_B2_PUBLIC_CREATE',
    'KELD_CORE_B2_PUBLIC_LOADED',
    'KELD_CORE_B2_PUBLIC_SDK_REPORT',
    'KELD_CORE_B2_PUBLIC_SDK_NATIVE_DONE',
    'KELD_CORE_B2_PACKED_IMPORTS_CHECKED',
    'KELD_CORE_REQUEST_ROUNDTRIP_OBSERVED',
    'KELD_CORE_TERMINAL_FENCE_DONE',
    'KELD_CORE_REQUEST_ROUNDTRIP_DONE',
    'CLOSE_DISPATCHED',
    'KELD_CORE_NATIVE_RESULTS native=Ok(()) events=Ok(()) router=Ok(()) renderer=Ok(()) owner=Ok(())'
)
$markers = [ordered]@{}
foreach ($needle in $required) { $markers[$needle] = $raw.Contains($needle) }
$leftover = @(Get-CimInstance Win32_Process | Where-Object {
    $_.Name -match '^(native_renderer_joint_main|keld-host)\.exe$' -or
    ($_.Name -eq 'bun.exe' -and $_.CommandLine -match 'b2-original-request-role|keld-installed-runtime-entry')
})
$dirtyAfter = @(git -C $root status --porcelain=v1)
$pass = ($exitCode -eq 0 -and -not $timedOut -and $leftover.Count -eq 0 -and $dirtyAfter.Count -eq 0)
foreach ($needle in $required) { if (-not $markers[$needle]) { $pass = $false } }
$modules = [ordered]@{}
foreach ($entry in @(@('electron','electron\dist\index.js'), @('api','@keld\api\app.js'), @('kipc','@keld\kipc\transport.js'))) {
    $file = Join-Path $providerRoot $entry[1]
    $modules[$entry[0]] = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
}
$record = [ordered]@{
    classification = $(if ($pass) {'B2_PUBLIC_SDK_NATIVE_TEST_ONLY_PASS'} else {'B2_PUBLIC_SDK_NATIVE_NOT_PROVED'})
    source_head = $head
    source_clean_before = $true
    source_clean_after = ($dirtyAfter.Count -eq 0)
    binary = $bin
    binary_sha256 = $binHash.ToLowerInvariant()
    source_sdk_commit = 'a3f70d52a2ae7f199106f4b4a6d59513bc8abc51'
    provider_root = $providerRoot
    w6_selection_receipt = $w6Receipt
    w6_receipt_sha256 = (Get-FileHash -LiteralPath $w6Receipt -Algorithm SHA256).Hash.ToLowerInvariant()
    module_sha256 = $modules
    started_utc = $started
    finished_utc = $finished
    exit_code = $exitCode
    timed_out = $timedOut
    required_markers = $markers
    remaining_native_bun_process_count = $leftover.Count
    stdout_log = $outFile
    stderr_log = $errFile
    stdout_sha256 = (Get-FileHash -LiteralPath $outFile -Algorithm SHA256).Hash.ToLowerInvariant()
    stderr_sha256 = (Get-FileHash -LiteralPath $errFile -Algorithm SHA256).Hash.ToLowerInvariant()
    production_framework_grant = $false
    original_drawio_full_workflows_passed = $false
    installer_or_signing = $false
}
$record | ConvertTo-Json -Depth 9 | Set-Content -LiteralPath $receiptFile -Encoding UTF8
Write-Output "B2_PUBLIC_SDK_NATIVE_RECEIPT=$receiptFile"
Write-Output "B2_PUBLIC_SDK_NATIVE_CLASSIFICATION=$($record.classification)"
Write-Output "B2_PUBLIC_SDK_NATIVE_EXIT=$exitCode MARKERS=$($markers.Count) LEFTOVER=$($leftover.Count)"
if (-not $pass) { exit 1 }

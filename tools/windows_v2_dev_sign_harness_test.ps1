# Controlled harness regressions. No certificates, keys, or trust are modified.
# Run with Windows PowerShell: powershell.exe -NoProfile -NonInteractive -File tools/windows_v2_dev_sign_harness_test.ps1
# Inert scratch is retained under the path printed on success.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$harness = Join-Path $PSScriptRoot 'windows_v2_dev_sign_test.ps1'
$signer = Join-Path $PSScriptRoot 'windows_v2_dev_sign.ps1'
$root = Join-Path ([IO.Path]::GetTempPath()) ('keld-dev-harness-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $root -ErrorAction Stop | Out-Null
Copy-Item -LiteralPath $signer -Destination (Join-Path $root 'windows_v2_dev_sign.ps1')
$fixture = Join-Path $root 'fixture.exe'
[IO.File]::WriteAllText($fixture, 'inert fixture; never executed')
$pin = (Get-FileHash -LiteralPath $fixture -Algorithm SHA256).Hash
$source = [IO.File]::ReadAllText($harness)
$tokens = $null; $errors = $null
$ast = [System.Management.Automation.Language.Parser]::ParseInput($source, [ref]$tokens, [ref]$errors)
if (@($errors).Count) { throw 'harness parse failed' }
$outer = @($ast.FindAll({ param($n) $n -is [System.Management.Automation.Language.TryStatementAst] -and $n.Body.Extent.Text.Contains('$ca = New-SelfSignedCertificate') }, $true))
if ($outer.Count -ne 1) { throw 'expected one fixture body' }
$body = $outer[0].Body.Extent
$marker = "Write-Output 'POSITIVE_2_NEGATIVE_7_SOURCE_PRESERVED'"
$child = Join-Path $root 'windows_v2_dev_sign_test.ps1'
$ps = Join-Path $PSHOME 'powershell.exe'
function Invoke-Child([string]$text, [string]$inputFile, [string]$outputDir) {
    [IO.File]::WriteAllText($child, $text)
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $lines = @(& $ps -NoProfile -NonInteractive -File $child -UnsignedFixture $inputFile -FixtureSha256 $pin -EvidenceDirectory $outputDir 2>&1)
        $code = $LASTEXITCODE
    } finally { $ErrorActionPreference = $previous }
    return @{ Code = $code; Output = ($lines -join "`n") }
}
$sentinel = $source.Insert($body.StartOffset + 1, "`nthrow 'CERTIFICATE_CREATION_SENTINEL'`n")
Push-Location $root
try {
    $out1 = Join-Path $root 'relative-input-output'
    $a = Invoke-Child $sentinel 'fixture.exe' $out1
    if ($a.Code -eq 0 -or !$a.Output.Contains('expected an absolute normalized local path') -or $a.Output.Contains('CERTIFICATE_CREATION_SENTINEL') -or (Test-Path -LiteralPath $out1)) { throw 'relative fixture was not rejected before effects' }
    $a = Invoke-Child $sentinel $fixture 'relative-output'
    if ($a.Code -eq 0 -or !$a.Output.Contains('expected an absolute normalized local path') -or $a.Output.Contains('CERTIFICATE_CREATION_SENTINEL') -or (Test-Path -LiteralPath (Join-Path $root 'relative-output'))) { throw 'relative evidence path was not rejected before effects' }
    $out3 = Join-Path $root 'valid-output'
    $a = Invoke-Child $sentinel $fixture $out3
    if ($a.Code -eq 0 -or !$a.Output.Contains('CERTIFICATE_CREATION_SENTINEL') -or !(Test-Path -LiteralPath $out3 -PathType Container)) { throw 'valid paths did not reach fixture body' }
} finally { Pop-Location }
$keptMarker = if ($body.Text.Contains($marker)) { "`n$marker`n" } else { '' }
$mutated = $source.Remove($body.StartOffset + 1, $body.EndOffset - $body.StartOffset - 2).Insert($body.StartOffset + 1, $keptMarker)
$tokens = $null; $errors = $null
$mutatedAst = [System.Management.Automation.Language.Parser]::ParseInput($mutated, [ref]$tokens, [ref]$errors)
$fixtureTry = @($mutatedAst.FindAll({ param($n) $n -is [System.Management.Automation.Language.TryStatementAst] -and $n.Finally -and $n.Finally.Extent.Text.Contains("'Cert:\CurrentUser\My\'") }, $true))
if ($fixtureTry.Count -ne 1) { throw 'expected one fixture cleanup block' }
$mutated = $mutated.Insert($fixtureTry[0].Finally.Extent.StartOffset + 1, "`nthrow 'CONTROLLED_CLEANUP_FAILURE'`n")
$a = Invoke-Child $mutated $fixture (Join-Path $root 'cleanup-output')
if ($a.Code -eq 0 -or !$a.Output.Contains('CONTROLLED_CLEANUP_FAILURE') -or $a.Output.Contains('POSITIVE_2_NEGATIVE_7_SOURCE_PRESERVED')) { throw 'aggregate success emitted before cleanup failure' }
$fakeBody = @'
    $mockMode = 'MODE_SENTINEL'
    $owned['RECOVERY'] = [pscustomobject]@{ Thumbprint = 'RECOVERY'; Subject = 'R'; RawData = [byte[]]@(1) }
    $owned['APP'] = [pscustomobject]@{ Thumbprint = 'APP'; Subject = 'A'; RawData = [byte[]]@(2) }
    function Get-Item {
        param($LiteralPath, $ErrorAction)
        $role = $LiteralPath.Split('\')[-1]
        if ($role -eq 'RECOVERY' -and $mockMode -eq 'MISSING') { return $null }
        if ($role -eq 'RECOVERY' -and $mockMode -eq 'MISMATCH') {
            return [pscustomobject]@{ Thumbprint = 'RECOVERY'; Subject = 'foreign'; RawData = [byte[]]@(3) }
        }
        return $owned[$role]
    }
    function Remove-Item {
        param($LiteralPath, [switch]$DeleteKey, [switch]$Force, $ErrorAction)
        $role = $LiteralPath.Split('\')[-1]
        [IO.File]::AppendAllText((Join-Path $PSScriptRoot 'cleanup.log'), "remove:$role`n")
        if ($role -eq 'RECOVERY' -and $mockMode -eq 'REMOVAL') { throw 'CONTROLLED_REMOVAL_FAILURE' }
    }
    function Test-Path { param($LiteralPath) return $false }
    function Get-TrustInventory {
        [IO.File]::AppendAllText((Join-Path $PSScriptRoot 'cleanup.log'), "trust-checked`n")
        if ($mockMode -eq 'TRUST') { throw 'CONTROLLED_TRUST_FAILURE' }
        return $trustBefore
    }
    if ($mockMode -eq 'REMOVAL') { throw 'CONTROLLED_BODY_FAILURE' }
'@
foreach ($mode in @('REMOVAL', 'MISSING', 'MISMATCH', 'TRUST', 'PASS')) {
    [IO.File]::WriteAllText((Join-Path $root 'cleanup.log'), '')
    $caseBody = $fakeBody.Replace('MODE_SENTINEL', $mode)
    $fake = $source.Remove($body.StartOffset + 1, $body.EndOffset - $body.StartOffset - 2).Insert($body.StartOffset + 1, "`n$caseBody`n")
    $a = Invoke-Child $fake $fixture (Join-Path $root ('cleanup-' + $mode))
    $events = [IO.File]::ReadAllText((Join-Path $root 'cleanup.log'))
    if (!$events.Contains('remove:APP') -or !$events.Contains('trust-checked')) { throw "later cleanup or trust check missing: $mode" }
    if ($mode -eq 'PASS') {
        if ($a.Code -ne 0 -or !$a.Output.Contains('POSITIVE_2_NEGATIVE_7_SOURCE_PRESERVED')) { throw 'successful cleanup did not report aggregate success' }
    } else {
        if ($a.Code -eq 0 -or $a.Output.Contains('POSITIVE_2_NEGATIVE_7_SOURCE_PRESERVED')) { throw "cleanup failure reported success: $mode" }
        if ($mode -eq 'REMOVAL' -and (!$a.Output.Contains('CONTROLLED_BODY_FAILURE') -or !$a.Output.Contains('CONTROLLED_REMOVAL_FAILURE'))) { throw 'body or cleanup error was lost' }
        if ($mode -eq 'TRUST' -and !$a.Output.Contains('CONTROLLED_TRUST_FAILURE')) { throw 'trust failure was lost' }
        if ($mode -eq 'MISSING' -and !$a.Output.Contains('owned certificate missing')) { throw 'missing certificate was not reported' }
        if ($mode -eq 'MISMATCH' -and !$a.Output.Contains('unexpected certificate')) { throw 'identity mismatch was not reported' }
        if ($mode -in @('MISSING', 'MISMATCH') -and $events.Contains('remove:RECOVERY')) { throw 'uncertain certificate was removed' }
    }
}
Write-Output "HARNESS_PREFLIGHT_AND_CLEANUP_FAILURE_REGRESSIONS_PASS scratch=$root"

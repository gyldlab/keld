# Controlled regression: in-memory child scripts, no certificate or filesystem writes.
# Run: powershell.exe -NoProfile -NonInteractive -File tools/windows_v2_dev_sign_harness_test.ps1
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$harness = Join-Path $PSScriptRoot 'windows_v2_dev_sign_test.ps1'
$signer = Join-Path $PSScriptRoot 'windows_v2_dev_sign.ps1'
$fixture = $signer
$pin = (Get-FileHash -LiteralPath $fixture -Algorithm SHA256).Hash
$source = [IO.File]::ReadAllText($harness)
$source = $source.Replace('$scriptPath = Join-Path $PSScriptRoot ''windows_v2_dev_sign.ps1''', '$scriptPath = $env:KELD_DEV_TEST_SIGNER')
$create = 'New-Item -ItemType Directory -Path $EvidenceDirectory -ErrorAction Stop | Out-Null'
if ([regex]::Matches($source, [regex]::Escape($create)).Count -ne 1) { throw 'fixture creation anchor changed' }
$source = $source.Replace($create, "[Console]::Out.WriteLine('DIRECTORY_WOULD_BE_CREATED')")
$tokens = $null; $errors = $null
$ast = [System.Management.Automation.Language.Parser]::ParseInput($source, [ref]$tokens, [ref]$errors)
if (@($errors).Count) { throw 'harness parse failed' }
$outer = @($ast.FindAll({ param($n) $n -is [System.Management.Automation.Language.TryStatementAst] -and $n.Body.Extent.Text.Contains('$ca = New-SelfSignedCertificate') }, $true))
if ($outer.Count -ne 1) { throw 'expected one fixture body' }
$body = $outer[0].Body.Extent
$marker = "Write-Output 'POSITIVE_2_NEGATIVE_11_SOURCE_PRESERVED'"
$nl = [Environment]::NewLine
$ps = Join-Path $PSHOME 'powershell.exe'
$loader = '& ([scriptblock]::Create([Console]::In.ReadToEnd())) -UnsignedFixture $env:KELD_DEV_TEST_FIXTURE -FixtureSha256 $env:KELD_DEV_TEST_PIN -EvidenceDirectory $env:KELD_DEV_TEST_EVIDENCE'
$encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($loader))
function Invoke-Child([string]$text, [string]$inputFile, [string]$outputDir) {
    $start = New-Object System.Diagnostics.ProcessStartInfo
    $start.FileName = $ps
    $start.Arguments = '-NoProfile -NonInteractive -EncodedCommand ' + $encoded
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardInput = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.EnvironmentVariables['KELD_DEV_TEST_SIGNER'] = $signer
    $start.EnvironmentVariables['KELD_DEV_TEST_FIXTURE'] = $inputFile
    $start.EnvironmentVariables['KELD_DEV_TEST_PIN'] = $pin
    $start.EnvironmentVariables['KELD_DEV_TEST_EVIDENCE'] = $outputDir
    $child = [Diagnostics.Process]::Start($start)
    try {
        $stdout = $child.StandardOutput.ReadToEndAsync()
        $stderr = $child.StandardError.ReadToEndAsync()
        $writing = $child.StandardInput.WriteAsync($text)
        if (!$writing.Wait(30000)) {
            $child.Kill()
            if (!$child.WaitForExit(5000)) { throw 'controlled test child did not exit after termination' }
            throw 'controlled test child did not read input'
        }
        $child.StandardInput.Close()
        if (!$child.WaitForExit(30000)) {
            $child.Kill()
            if (!$child.WaitForExit(5000)) { throw 'controlled test child did not exit after termination' }
            throw 'controlled test child timed out'
        }
        $out = $stdout.GetAwaiter().GetResult()
        $err = $stderr.GetAwaiter().GetResult()
        return @{ Code = $child.ExitCode; Output = ($out + $err) }
    } finally {
        try {
            if (!$child.HasExited) {
                $child.Kill()
                if (!$child.WaitForExit(5000)) { throw 'controlled test child did not exit after termination' }
            }
        } finally { $child.Dispose() }
    }
}
$sentinel = $source.Insert($body.StartOffset + 1, $nl + "throw 'CERTIFICATE_CREATION_SENTINEL'" + $nl)
$evidence = Join-Path ([IO.Path]::GetTempPath()) ('keld-dev-test-absent-' + [guid]::NewGuid().ToString('N'))
$a = Invoke-Child $sentinel 'relative.exe' $evidence
if ($a.Code -eq 0 -or !$a.Output.Contains('expected an absolute normalized local path') -or $a.Output.Contains('DIRECTORY_WOULD_BE_CREATED')) { throw 'relative fixture was not rejected before effects' }
$a = Invoke-Child $sentinel $fixture 'relative-output'
if ($a.Code -eq 0 -or !$a.Output.Contains('expected an absolute normalized local path') -or $a.Output.Contains('DIRECTORY_WOULD_BE_CREATED')) { throw 'relative evidence path was not rejected before effects' }
$a = Invoke-Child $sentinel $fixture $evidence
if ($a.Code -eq 0 -or !$a.Output.Contains('DIRECTORY_WOULD_BE_CREATED') -or !$a.Output.Contains('CERTIFICATE_CREATION_SENTINEL')) { throw 'valid paths did not reach fixture body' }
$keptMarker = if ($body.Text.Contains($marker)) { $nl + $marker + $nl } else { '' }
$mutated = $source.Remove($body.StartOffset + 1, $body.EndOffset - $body.StartOffset - 2).Insert($body.StartOffset + 1, $keptMarker)
$tokens = $null; $errors = $null
$mutatedAst = [System.Management.Automation.Language.Parser]::ParseInput($mutated, [ref]$tokens, [ref]$errors)
$fixtureTry = @($mutatedAst.FindAll({ param($n) $n -is [System.Management.Automation.Language.TryStatementAst] -and $n.Finally -and $n.Finally.Extent.Text.Contains("'Cert:\CurrentUser\My\'") }, $true))
if ($fixtureTry.Count -ne 1) { throw 'expected one fixture cleanup block' }
$mutated = $mutated.Insert($fixtureTry[0].Finally.Extent.StartOffset + 1, $nl + "throw 'CONTROLLED_CLEANUP_FAILURE'" + $nl)
$a = Invoke-Child $mutated $fixture $evidence
if ($a.Code -eq 0 -or !$a.Output.Contains('CONTROLLED_CLEANUP_FAILURE') -or $a.Output.Contains('POSITIVE_2_NEGATIVE_11_SOURCE_PRESERVED')) { throw 'aggregate success emitted before cleanup failure' }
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
        [Console]::Out.WriteLine('remove:' + $role)
        if ($role -eq 'RECOVERY' -and $mockMode -eq 'REMOVAL') { throw 'CONTROLLED_REMOVAL_FAILURE' }
    }
    function Test-Path { param($LiteralPath) return $false }
    function Get-TrustInventory {
        [Console]::Out.WriteLine('trust-checked')
        if ($mockMode -eq 'TRUST') { throw 'CONTROLLED_TRUST_FAILURE' }
        return $trustBefore
    }
    if ($mockMode -eq 'REMOVAL') { throw 'CONTROLLED_BODY_FAILURE' }
'@
foreach ($mode in @('REMOVAL', 'MISSING', 'MISMATCH', 'TRUST', 'PASS')) {
    $caseBody = $fakeBody.Replace('MODE_SENTINEL', $mode)
    $fake = $source.Remove($body.StartOffset + 1, $body.EndOffset - $body.StartOffset - 2).Insert($body.StartOffset + 1, $nl + $caseBody + $nl)
    $a = Invoke-Child $fake $fixture $evidence
    if (!$a.Output.Contains('remove:APP') -or !$a.Output.Contains('trust-checked')) { throw "later cleanup or trust check missing: $mode" }
    if ($mode -eq 'PASS') {
        if ($a.Code -ne 0 -or !$a.Output.Contains('POSITIVE_2_NEGATIVE_11_SOURCE_PRESERVED')) { throw 'successful cleanup did not report aggregate success' }
    } else {
        if ($a.Code -eq 0 -or $a.Output.Contains('POSITIVE_2_NEGATIVE_11_SOURCE_PRESERVED')) { throw "cleanup failure reported success: $mode" }
        if ($mode -eq 'REMOVAL' -and (!$a.Output.Contains('CONTROLLED_BODY_FAILURE') -or !$a.Output.Contains('CONTROLLED_REMOVAL_FAILURE'))) { throw 'body or cleanup error was lost' }
        if ($mode -eq 'TRUST' -and !$a.Output.Contains('CONTROLLED_TRUST_FAILURE')) { throw 'trust failure was lost' }
        if ($mode -eq 'MISSING' -and !$a.Output.Contains('owned certificate missing')) { throw 'missing certificate was not reported' }
        if ($mode -eq 'MISMATCH' -and !$a.Output.Contains('unexpected certificate')) { throw 'identity mismatch was not reported' }
        if ($mode -in @('MISSING', 'MISMATCH') -and $a.Output.Contains('remove:RECOVERY')) { throw 'uncertain certificate was removed' }
    }
}
Write-Output 'HARNESS_PREFLIGHT_AND_CLEANUP_FAILURE_REGRESSIONS_PASS'

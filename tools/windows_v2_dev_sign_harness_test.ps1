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

function New-UnsignedPeFixture([uint16]$Machine, [uint16]$Magic, [uint16]$OptionalSize,
    [int]$DirectoryCountOffset, [switch]$Overlay) {
    $stream = [IO.MemoryStream]::new()
    $writer = [IO.BinaryWriter]::new($stream)
    try {
        $writer.Write([uint16]0x5A4D)
        $stream.Position = 0x3C
        $writer.Write([int]0x40)
        $writer.Write([uint32]0x4550)
        $writer.Write($Machine)
        $writer.Write([uint16]1)
        $stream.Position = 0x40 + 20
        $writer.Write($OptionalSize)
        $writer.Write([uint16]2)
        $writer.Write($Magic)
        $stream.Position = 0x40 + 60
        $writer.Write([uint32]512)
        $stream.Position = 0x40 + 84
        $writer.Write([uint32]512)
        $stream.Position = 0x40 + $DirectoryCountOffset
        $writer.Write([uint32]16)
        $stream.Position = 0x40 + 24 + $OptionalSize + 16
        $writer.Write([uint32]512)
        $writer.Write([uint32]512)
        $stream.SetLength(1024)
        if ($Overlay) {
            $stream.Position = $stream.Length
            $writer.Write([byte]0x7F)
        }
        return ,$stream.ToArray()
    } finally { $writer.Dispose() }
}

# Use the signer try block that receives the retained input. Replace signing
# and staging with sentinels. The borrowed block cannot access a signing key.
function Test-UnsignedSourcePreflight([string]$SignerSource) {
    $tokens = $null; $errors = $null
    $ast = [System.Management.Automation.Language.Parser]::ParseInput($SignerSource, [ref]$tokens, [ref]$errors)
    if ($errors.Count -ne 0) { throw 'signer parse failed' }
    foreach ($definition in $ast.EndBlock.Statements) {
        if ($definition -is [System.Management.Automation.Language.FunctionDefinitionAst] -and
            $definition.Name -cne 'Get-ObservedAuthenticode') {
            . ([scriptblock]::Create($definition.Extent.Text))
        }
    }
    function Get-ObservedAuthenticode([string]$Path) { return @{ Status = 'NotSigned' } }
    $blocks = @($ast.EndBlock.Statements | Where-Object {
        $_ -is [System.Management.Automation.Language.TryStatementAst] -and
            $_.Body.Extent.Text.Contains('.ComputeHash($source)')
    })
    if ($blocks.Count -ne 1) { throw 'expected one retained unsigned source block' }
    $text = $blocks[0].Extent.Text
    $effects = @{
        'New-Item -ItemType Directory -Path $candidate -ErrorAction Stop | Out-Null' = 'STAGING_WOULD_START'
        '& $signTool sign /s My /sha1 $leaf.Thumbprint /fd SHA256 /ac $publicRoot /d (''keld.app-id/v1:'' + $AppId) $destination' = 'SIGNING_WOULD_START'
    }
    foreach ($effect in $effects.Keys) {
        if ([regex]::Matches($text, [regex]::Escape($effect)).Count -ne 1) {
            throw "expected one signer effect anchor: $effect"
        }
        $text = $text.Replace($effect, "throw '$($effects[$effect])'")
    }
    $preflight = [scriptblock]::Create($text)
    $inputPath = Join-Path $PSHOME 'in-memory-fixture.exe'
    $parent = $PSHOME
    $clean = New-UnsignedPeFixture 0x8664 0x020B 240 132
    $addressOnly = $clean.Clone()
    $sizeOnly = $clean.Clone()
    # PE32+ security directory at PE+168. Change one DWORD per fixture.
    ([BitConverter]::GetBytes([uint32]1024)).CopyTo($addressOnly, 0x40 + 168)
    ([BitConverter]::GetBytes([uint32]16)).CopyTo($sizeOnly, 0x40 + 172)
    $cases = @(
        @{ Name = 'x86'; Bytes = (New-UnsignedPeFixture 0x014C 0x010B 224 116); Refusal = 'unsupported signing PE32+ headers' },
        @{ Name = 'amd64-overlay'; Bytes = (New-UnsignedPeFixture 0x8664 0x020B 240 132 -Overlay); Refusal = 'unsupported signing certificate or overlay geometry' },
        @{ Name = 'amd64-certificate-address'; Bytes = $addressOnly; Refusal = 'unsupported signing certificate or overlay geometry' },
        @{ Name = 'amd64-certificate-size'; Bytes = $sizeOnly; Refusal = 'unsupported signing certificate or overlay geometry' },
        @{ Name = 'amd64-clean'; Bytes = $clean; Refusal = '' }
    )
    $failures = @()
    foreach ($case in $cases) {
        $sourcePin = Get-Sha256 $case.Bytes
        $source = [IO.MemoryStream]::new([byte[]]$case.Bytes, $false)
        $temporary = $null
        $expected = if ($case.Refusal) {
            "KEL270-DEV-SIGN: $($case.Refusal); no installation or production authority granted"
        } else { 'STAGING_WOULD_START' }
        $actual = ''
        try { & $preflight }
        catch { $actual = $_.Exception.Message }
        if ($actual -cne $expected) { $failures += "$($case.Name) expected '$expected', got '$actual'" }
    }
    if ($failures.Count -gt 0) { throw ($failures -join [Environment]::NewLine) }
    Write-Output 'DEV_UNSIGNED_SOURCE_PREFLIGHT_PASS x86=REFUSED overlay=REFUSED cert_address=REFUSED cert_size=REFUSED amd64=STAGING_BOUNDARY'
}

Test-UnsignedSourcePreflight ([IO.File]::ReadAllText($signer))

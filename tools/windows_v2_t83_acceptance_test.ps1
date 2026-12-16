# KEL-270 T83 native PowerShell 5.1 source-only negative controls.
# No Keld installer, Host, CLI, provider or recovery role is launched.
# The signed Git, x86 SDK and Windows catalog images are third-party OS witnesses only;
# they cannot commission a Keld publisher or create a positive T83 receipt.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$gate = Join-Path $PSScriptRoot 'windows_v2_t83_acceptance.ps1'
$powershell = Join-Path $PSHOME 'powershell.exe'
if ($env:OS -cne 'Windows_NT' -or $PSVersionTable.PSVersion.Major -ne 5) {
    throw 'KEL270-T83-TEST requires native Windows PowerShell 5.1'
}

function Assert-Refuses([string]$Case, [string[]]$Arguments, [string]$Expected) {
    $ErrorActionPreference = 'Continue'
    try {
        $output = (& $powershell '-NoProfile' '-NonInteractive' '-File' $gate @Arguments 2>&1 | Out-String)
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = 'Stop'
    }
    if ($code -eq 0 -or $output -notmatch [regex]::Escape($Expected) -or
        $output -match 'KEL270_T83_SIGNED_INSTALLED_PASS|KELD_RELEASE_SIGNED_INSTALLED_PASS') {
        throw "KEL270-T83-TEST $Case did not refuse at its named boundary: exit=$code output=$output"
    }
    Write-Output "KEL270_T83_NEGATIVE_PASS case=$Case"
}

function Assert-PeHeader([string]$Name, [int]$Offset, [uint16]$Machine,
    [uint16]$Magic, [uint16]$OptionalSize, [string]$Expected) {
    $buffer = [IO.MemoryStream]::new()
    $writer = [IO.BinaryWriter]::new($buffer)
    try {
        $writer.Write([uint16]0x5A4D)
        $buffer.Position = 0x3C
        $writer.Write($Offset)
        $buffer.Position = $Offset
        $writer.Write([uint32]0x00004550)
        $writer.Write($Machine)
        $buffer.Position = $Offset + 20
        $writer.Write($OptionalSize)
        $buffer.Position = $Offset + 24
        $writer.Write($Magic)
        $buffer.SetLength(512)
        $peBytes = $buffer.ToArray()
    } finally { $writer.Dispose() }

    $actual = ''
    try { Require-RoleImageArchitecture '<in-memory>' $Name }
    catch { $actual = $_.Exception.Message }
    if ($Expected) {
        $Expected = "KEL270-T83: $Expected; signed Windows v2 installed acceptance NOT_RUN"
    }
    if ($actual -cne $Expected) {
        throw "KEL270-T83-TEST PE header role=$Name offset=$Offset magic=$Magic size=$OptionalSize expected='$Expected' actual='$actual'"
    }
}

function Test-RoleSignerBoundary([System.Management.Automation.Language.ScriptBlockAst]$Ast) {
    $reason = 'APP, RECOVERY and installer lack independent roles and distinct signed bytes'
    $calls = @($Ast.FindAll({
        param($node)
        $node -is [System.Management.Automation.Language.CommandAst] -and
            $node.GetCommandName() -ceq 'Refuse' -and $node.CommandElements.Count -eq 2 -and
            $node.CommandElements[1] -is [System.Management.Automation.Language.StringConstantExpressionAst] -and
            $node.CommandElements[1].Value -ceq $reason
    }, $false))
    if ($calls.Count -ne 1) { throw 'KEL270-T83-TEST expected one role-separation refusal' }
    $guard = $calls[0]
    while ($null -ne $guard -and $guard.Parent -ne $Ast.EndBlock) { $guard = $guard.Parent }
    if ($guard -isnot [System.Management.Automation.Language.IfStatementAst]) {
        throw 'KEL270-T83-TEST expected a top-level role-separation guard'
    }

    # Execute the gate's condition and its real Refuse function. These facts
    # start after image observation and do not establish native signing trust.
    $check = [scriptblock]::Create($guard.Extent.Text)
    $app = [pscustomobject]@{ Digest = 'A' * 64; Signer = '1' * 40 }
    $recovery = [pscustomobject]@{ Digest = 'B' * 64; Signer = '2' * 40 }
    $installer = [pscustomobject]@{ Digest = 'C' * 64; Signer = '3' * 40 }
    try { & $check }
    catch { throw "KEL270-T83-TEST distinct signers and images refused: $($_.Exception.Message)" }
    $recovery.Signer = $app.Signer
    $diagnostic = ''
    try { & $check }
    catch { $diagnostic = $_.Exception.Message }
    if ($diagnostic -cne "KEL270-T83: $reason; signed Windows v2 installed acceptance NOT_RUN") {
        throw "KEL270-T83-TEST identical APP/RECOVERY signer with distinct images: expected role refusal, got '$diagnostic'"
    }
    Write-Output 'KEL270_T83_ROLE_SIGNER_BOUNDARY_PASS in_memory=true distinct_images=3'
}

function Test-GateSourceBoundaries([string]$GateSource) {
    $tokens = $null; $parseErrors = $null
    $ast = [System.Management.Automation.Language.Parser]::ParseInput(
        $GateSource, [ref]$tokens, [ref]$parseErrors)
    if ($parseErrors.Count -ne 0) { throw 'KEL270-T83-TEST gate source must parse' }
    foreach ($name in @('Refuse', 'Require-RoleImageArchitecture')) {
        $functions = @($ast.FindAll({
            param($node)
            $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and
                $node.Name -ceq $name
        }, $true))
        if ($functions.Count -ne 1) { throw "KEL270-T83-TEST expected exactly one $name definition" }
        $text = $functions[0].Extent.Text
        if ($name -ceq 'Require-RoleImageArchitecture') {
            # Run the gate's classifier with only its stream acquisition replaced.
            # These synthetic headers never become files or enter Authenticode.
            $open = '[IO.File]::OpenRead($Path)'
            $at = $text.IndexOf($open, [StringComparison]::Ordinal)
            if ($at -lt 0 -or $at -ne $text.LastIndexOf($open, [StringComparison]::Ordinal)) {
                throw 'KEL270-T83-TEST expected one classifier file-open expression'
            }
            $text = $text.Replace($open, '[IO.MemoryStream]::new($peBytes, $false)')
        }
        . ([scriptblock]::Create($text))
    }

    Test-RoleSignerBoundary $ast
    Assert-PeHeader InstallerExe 64 0x014c 0x010b 95 'InstallerExe has a malformed PE optional header'
    Assert-PeHeader InstallerExe 64 0x014c 0x010b 96 ''
    Assert-PeHeader InstallerExe 64 0x014c 0x020b 96 'InstallerExe is not an x86 PE32 image'
    foreach ($role in @('ApplicationHost', 'RecoveryHost')) {
        Assert-PeHeader $role 64 0x8664 0x020b 111 "$role has a malformed PE optional header"
        Assert-PeHeader $role 64 0x8664 0x020b 112 ''
        Assert-PeHeader $role 64 0x8664 0x010b 112 "$role is not an AMD64 PE32+ image"
    }
    # 392 + 24 + 96 = 512. The larger declaration extends one byte past EOF.
    Assert-PeHeader InstallerExe 392 0x014c 0x010b 96 ''
    Assert-PeHeader InstallerExe 392 0x014c 0x010b 97 'InstallerExe has a malformed PE optional header'
    # The PE offset leaves only one byte for the two-byte optional magic.
    Assert-PeHeader InstallerExe 487 0x014c 0x010b 96 'InstallerExe has a malformed PE header'
    Write-Output 'KEL270_T83_PE_HEADER_BOUNDARIES_PASS in_memory=true'
}

Test-GateSourceBoundaries ([IO.File]::ReadAllText($gate))

# A terminating KEL270-T83 refusal exits 1. Only named ordinary-runner
# policy refusals can skip this distinct-role test; API/read failures and
# unrelated child errors are test failures, not evidence of a token refusal.
function New-RefusalRecord([string]$Message) {
    return 'KEL270_T83_CHILD_REFUSAL=' + [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($Message))
}

function Get-RoleRefusalDisposition([int]$ExitCode, [string]$Output) {
    # Only one exact exception record from the isolated child wrapper is
    # admissible. Other stdout/stderr, multiple records and crashes fail.
    $match = [regex]::Match($Output, '\AKEL270_T83_CHILD_REFUSAL=([A-Za-z0-9+/]+={0,2})\z')
    $diagnostic = $Output
    if ($ExitCode -eq 1 -and $match.Success) {
        try { $diagnostic = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($match.Groups[1].Value)) }
        catch { throw "KEL270-T83-TEST unexpected distinct-role child result: exit=$ExitCode output=$Output" }
        $suffix = '; signed Windows v2 installed acceptance NOT_RUN'
        $role = 'KEL270-T83: APP, RECOVERY and installer lack independent roles and distinct signed bytes' + $suffix
        if ($diagnostic -ceq $role) { return 'role-refused' }
        foreach ($reason in @(
            'runner is an administrator or filtered administrator account',
            'runner has a nonordinary primary, elevated, filtered, UIAccess or AppContainer token',
            'runner token session differs from its process session',
            'runner lacks observed medium integrity or retains administrator group'
        )) {
            if ($diagnostic -ceq ('KEL270-T83: ' + $reason + $suffix)) { return 'token-refused' }
        }
    }
    throw "KEL270-T83-TEST unexpected distinct-role child result: exit=$ExitCode diagnostic=$diagnostic output=$Output"
}

# The classification oracle is exercised even on an administrator runner.
# These are diagnostic inputs only, not native ordinary-token acceptance.
$roleDiagnostic = New-RefusalRecord 'KEL270-T83: APP, RECOVERY and installer lack independent roles and distinct signed bytes; signed Windows v2 installed acceptance NOT_RUN'
$tokenDiagnostic = New-RefusalRecord 'KEL270-T83: runner has a nonordinary primary, elevated, filtered, UIAccess or AppContainer token; signed Windows v2 installed acceptance NOT_RUN'
if ((Get-RoleRefusalDisposition 1 $roleDiagnostic) -cne 'role-refused' -or
    (Get-RoleRefusalDisposition 1 $tokenDiagnostic) -cne 'token-refused') {
    throw 'KEL270-T83-TEST role refusal classifier rejected a named refusal'
}
foreach ($failure in @(
    @{ code = 1; output = 'unrelated child failure' },
    @{ code = 1; output = (New-RefusalRecord 'KEL270-T83: native token class 8 was not readable (bytes=0 win32=5); signed Windows v2 installed acceptance NOT_RUN') },
    @{ code = 1; output = (New-RefusalRecord 'KEL270-T83: OS whoami.exe group query failed (exit=1); signed Windows v2 installed acceptance NOT_RUN') },
    @{ code = 1; output = (New-RefusalRecord 'KEL270-T83: OS whoami.exe group query returned no integrity SID; signed Windows v2 installed acceptance NOT_RUN') },
    @{ code = 2; output = $tokenDiagnostic },
    @{ code = 0; output = $roleDiagnostic },
    @{ code = 1; output = "$roleDiagnostic KEL270_T83_SIGNED_INSTALLED_PASS" },
    @{ code = 1; output = "$tokenDiagnostic`nunrelated child failure" },
    @{ code = 1; output = "$roleDiagnostic`n$tokenDiagnostic" }
)) {
    $rejected = $false
    try { $null = Get-RoleRefusalDisposition $failure.code $failure.output }
    catch {
        if ($_.Exception.Message -notmatch '^KEL270-T83-TEST unexpected distinct-role child result:') { throw }
        $rejected = $true
    }
    if (-not $rejected) { throw 'KEL270-T83-TEST unexpected failure was classified as a skip or pass' }
}
Write-Output 'KEL270_T83_ROLE_CLASSIFIER_PASS source_diagnostics_only=true unexpected_failures_refused=9'

Assert-Refuses 'missing-application-signature' @() 'missing required ApplicationHost'

$git = Join-Path $env:ProgramFiles 'Git\cmd\git.exe'
if (-not (Test-Path -LiteralPath $git -PathType Leaf)) {
    throw 'KEL270-T83-TEST needs the existing signed Git for Windows binary'
}
$sig = Get-AuthenticodeSignature -LiteralPath $git
if ($sig.Status.ToString() -cne 'Valid' -or
    $sig.SignatureType.ToString() -cne 'Authenticode' -or
    $null -eq $sig.SignerCertificate) {
    throw 'KEL270-T83-TEST Git witness must have a valid embedded signature'
}
$sha = (Get-FileHash -LiteralPath $git -Algorithm SHA256).Hash
$thumbprint = $sig.SignerCertificate.Thumbprint
$currentSid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value

# NSIS 3.13's pinned toolchain emits an x86 PE32 wrapper. Use a real,
# independently verified embedded-signed x86 SDK witness for this read-only
# image boundary; neither the witness nor the Git binary is an installer.
$x86 = 'C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x86\cert2spc.exe'
if (-not (Test-Path -LiteralPath $x86 -PathType Leaf)) {
    throw 'KEL270-T83-TEST needs the existing signed Windows SDK x86 witness'
}
$x86Sig = Get-AuthenticodeSignature -LiteralPath $x86
if ($x86Sig.Status.ToString() -cne 'Valid' -or
    $x86Sig.SignatureType.ToString() -cne 'Authenticode' -or
    $null -eq $x86Sig.SignerCertificate) {
    throw 'KEL270-T83-TEST SDK witness must have a valid embedded signature'
}
$x86Sha = (Get-FileHash -LiteralPath $x86 -Algorithm SHA256).Hash
$x86Thumbprint = $x86Sig.SignerCertificate.Thumbprint

$application = @('-ApplicationHost', $git, '-ApplicationSha256', $sha,
    '-ApplicationSignerThumbprint', $thumbprint)
$recovery = @('-RecoveryHost', $git, '-RecoverySha256', $sha,
    '-RecoverySignerThumbprint', $thumbprint)
$installer = @('-InstallerExe', $x86, '-InstallerSha256', $x86Sha,
    '-InstallerSignerThumbprint', $x86Thumbprint)
$installed = @('-ExpectedOrdinarySid', $currentSid,
    '-InstalledRoot', (Split-Path -Parent $git),
    '-InstallerExecutionEvidence', $git)

Assert-Refuses 'missing-recovery-signature' $application 'missing required RecoveryHost'
Assert-Refuses 'missing-installer-image' ($application + $recovery) 'missing required InstallerExe'
Assert-Refuses 'missing-installer-execution-evidence' (
    $application + $recovery + $installer +
    @('-ExpectedOrdinarySid', $currentSid, '-InstalledRoot', (Split-Path -Parent $git))
) 'missing required InstallerExecutionEvidence'

# The architecture admission must reach the existing digest check for the
# x86 wrapper. No actual executable is launched and no authority is granted.
$wrongInstallerHash = @('-InstallerExe', $x86, '-InstallerSha256', ('0' * 64),
    '-InstallerSignerThumbprint', $x86Thumbprint)
Assert-Refuses 'x86-installer-reaches-digest-check' (
    $application + $recovery + $wrongInstallerHash + $installed
) 'InstallerExe differs from independently supplied SHA256'
$wrongInstallerSigner = @('-InstallerExe', $x86, '-InstallerSha256', $x86Sha,
    '-InstallerSignerThumbprint', ('0' * 40))
Assert-Refuses 'x86-installer-still-requires-signer-pin' (
    $application + $recovery + $wrongInstallerSigner + $installed
) 'InstallerExe differs from independently supplied signer thumbprint'
$x64Installer = @('-InstallerExe', $git, '-InstallerSha256', $sha,
    '-InstallerSignerThumbprint', $thumbprint)
Assert-Refuses 'wrong-wrapper-architecture' (
    $application + $recovery + $x64Installer + $installed
) 'InstallerExe is not an x86 PE32 image'
$x86Application = @('-ApplicationHost', $x86, '-ApplicationSha256', $x86Sha,
    '-ApplicationSignerThumbprint', $x86Thumbprint)
Assert-Refuses 'x86-is-not-application-host' (
    $x86Application + $recovery + $installer + $installed
) 'ApplicationHost is not an AMD64 PE32+ image'
$x86Recovery = @('-RecoveryHost', $x86, '-RecoverySha256', $x86Sha,
    '-RecoverySignerThumbprint', $x86Thumbprint)
Assert-Refuses 'x86-is-not-recovery-host' (
    $application + $x86Recovery + $installer + $installed
) 'RecoveryHost is not an AMD64 PE32+ image'

$catalog = Join-Path $PSHOME 'powershell.exe'
$catalogSig = Get-AuthenticodeSignature -LiteralPath $catalog
if ($catalogSig.Status.ToString() -cne 'Valid' -or
    $catalogSig.SignatureType.ToString() -cne 'Catalog') {
    throw 'KEL270-T83-TEST expected a valid OS catalog-only image'
}
$catalogArgs = @(
    '-ApplicationHost', $catalog,
    '-ApplicationSha256', (Get-FileHash -LiteralPath $catalog -Algorithm SHA256).Hash,
    '-ApplicationSignerThumbprint', $catalogSig.SignerCertificate.Thumbprint
) + $recovery + $installer + $installed
Assert-Refuses 'catalog-only-is-not-embedded-app' $catalogArgs 'ApplicationHost lacks a valid embedded Authenticode signature'

$wrongSigner = @('-ApplicationHost', $git, '-ApplicationSha256', $sha,
    '-ApplicationSignerThumbprint', ('0' * 40)) + $recovery + $installer + $installed
Assert-Refuses 'wrong-app-signer' $wrongSigner 'ApplicationHost differs from independently supplied signer thumbprint'

# The expected SID is a public account identifier, not a username/password.
# A deliberately foreign SID must fail even when all three input images have
# valid embedded Windows signatures. No fake or altered signer is created.
$foreignSid = 'S-1-5-21-1-2-3-1001'
if ($currentSid -ceq $foreignSid) {
    $foreignSid = 'S-1-5-21-1-2-3-1002'
}
$foreignRunner = @('-ExpectedOrdinarySid', $foreignSid,
    '-InstalledRoot', (Split-Path -Parent $git),
    '-InstallerExecutionEvidence', $git)
Assert-Refuses 'foreign-ordinary-sid' (
    $application + $recovery + $installer + $foreignRunner
) 'actual Windows account SID differs from pinned ordinary SID'

$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
$principal = New-Object Security.Principal.WindowsPrincipal($identity)
$groups = @($identity.Groups | ForEach-Object { $_.Value })
if (($currentSid -match '^S-1-5-21-(?:[0-9]+-){3}[0-9]+$') -and
    ($principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator) -or
     $groups -contains 'S-1-5-32-544' -or $currentSid -match '-500$')) {
    Assert-Refuses 'current-admin-or-filtered-admin-refused' (
        $application + $recovery + $installer + $installed
    ) 'runner is an administrator or filtered administrator account'
} else {
    Write-Output 'KEL270_T83_NEGATIVE_NOT_RUN case=filtered-admin-token owner=distinct-admin-account'
    # If this is an actual ordinary medium-integrity token, all three real
    # embedded-signed input reads succeed and the reused APP/RECOVERY role gate must refuse.
    # An unadmitted token itself is also a valid refusal but not role coverage.
    $roleArgs = $application + $recovery + $installer + $installed
    # Catch the actual terminating exception in the child, before console
    # formatting can wrap it. The only accepted record is that exact message.
    $named = [ordered]@{}
    for ($i = 0; $i -lt $roleArgs.Count; $i += 2) {
        $named[$roleArgs[$i].Substring(1)] = $roleArgs[$i + 1]
    }
    $payload = ConvertTo-Json -InputObject ([ordered]@{ Entrypoint = $gate; Arguments = $named }) -Compress
    $payload64 = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($payload))
    $child = @'
$ErrorActionPreference = 'Stop'
$values = ConvertFrom-Json -InputObject ([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('__PAYLOAD__')))
$entrypoint = [string]$values.Entrypoint
$arguments = @{}
foreach ($property in $values.Arguments.PSObject.Properties) {
    $arguments[$property.Name] = [string]$property.Value
}
try {
    & $entrypoint @arguments
    exit 0
} catch {
    [Console]::Out.WriteLine('KEL270_T83_CHILD_REFUSAL=' + [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($_.Exception.Message)))
    exit 1
}
'@
    $encodedChild = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($child.Replace('__PAYLOAD__', $payload64)))
    $ErrorActionPreference = 'Continue'
    try {
        $roleRecords = @(& $powershell '-NoProfile' '-NonInteractive' '-EncodedCommand' $encodedChild 2>&1)
        $roleExit = $LASTEXITCODE
        $roleOutput = ($roleRecords | ForEach-Object { $_.ToString() }) -join "`n"
    } finally {
        $ErrorActionPreference = 'Stop'
    }
    $disposition = Get-RoleRefusalDisposition $roleExit $roleOutput
    if ($disposition -ceq 'role-refused') {
        Write-Output 'KEL270_T83_NEGATIVE_PASS case=identical-signed-roles-rejected'
    } else {
        Write-Output "KEL270_T83_NEGATIVE_NOT_RUN case=identical-signed-roles runner_token=not_qualified exit=$roleExit"
    }
}
$identity.Dispose()

Write-Output 'KEL270_T83_NEGATIVE_SUITE_PASS source_only=1 installed_positive=NOT_RUN signed_native_d45=NOT_RUN no_flag=NOT_RUN drawio=0/10 crash_recovery=NOT_RUN'

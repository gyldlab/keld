#requires -Version 7.3
# GH-1188: supplemental hosted Windows observations, not an acceptance runner.
[CmdletBinding()]
param([Parameter(Mandatory)][ValidateSet('packet','runtime','wv','host')][string]$Lane)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
$Source = '42feb516c4e8d6e7f7ce2c091c73e51324a4121f'
$Tree = 'b2ed31bda3253e4137a4fd0acc42d364c18ec0e8'
$Base = '159e99955fe2175ed19ab9ad86e0981bcad9ae22'
$Branch = 'agent/gh-1188-t2-hosted-advisory-20261210'
$Inventory = '5f5dfb3ae93645013ee58286b81385973e0d597f0d94dbf8987d39470d9f6520'
$Utf8 = [Text.UTF8Encoding]::new($false,$true)
function Require([bool]$Ok,[string]$Message) { if (-not $Ok) { throw $Message } }
function Hash([string]$Path) { (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant() }
function Git-Read([string]$Repo,[string[]]$Argv) {
    $output = @(& git -C $Repo @Argv)
    Require ($LASTEXITCODE -eq 0) "Git read failed: $($Argv -join ' ')"
    $output
}
function Validate-Event($Event,[string]$Ref,[string]$Sha,[string]$Repo,[string]$Parents) {
    Require ($Event -is [Collections.IDictionary] -and $Event.pull_request -is [Collections.IDictionary]) 'Missing PR event'
    $pr = $Event.pull_request
    Require ($Event.action -in @('opened','synchronize','reopened') -and $pr.draft -is [bool] -and $pr.draft) 'Only draft PR events admitted'
    Require ($Repo -ceq 'gyldlab/keld' -and $pr.head.repo.full_name -ceq $Repo -and $pr.base.repo.full_name -ceq $Repo) 'Foreign repository refused'
    foreach ($field in @($pr.head.ref,$pr.base.ref,$pr.base.sha,$pr.head.repo.full_name,$pr.base.repo.full_name)) {
        Require ($field -is [string]) 'Non-scalar event identity'
    }
    Require ($pr.head.ref -ceq $Branch -and $pr.base.ref -ceq 'main' -and $pr.base.sha -ceq $Base) 'Unexpected branch or base'
    Require ($pr.head.sha -is [string] -and $pr.head.sha -match '^[a-f0-9]{40}$' -and $Sha -match '^[a-f0-9]{40}$') 'Malformed event SHA'
    Require ($pr.number -is [long] -or $pr.number -is [int]) 'Malformed PR number'
    Require ($pr.number -gt 0 -and $Ref -ceq "refs/pull/$($pr.number)/merge" -and $Parents -ceq "$Base $($pr.head.sha)") 'Merge identity mismatch'
}
function Assert-ExactTest([string]$Listing,[string]$Output,[string]$Selector,[string]$Marker) {
    Require (@($Listing -split '\r?\n' | Where-Object { $_ -ceq "$($Selector): test" }).Count -eq 1) "Absent/ambiguous selector: $Selector"
    Require ([regex]::Matches($Output,'(?m)^test result: ok\. 1 passed; 0 failed; 0 ignored;').Count -eq 1) "No exact 1/1 result: $Selector"
    if ($Marker) { Require ([regex]::IsMatch($Output,$Marker)) "Missing observable: $Selector" }
}
function Tree-RelativePath([string]$Line) {
    $m = [regex]::Match($Line,'^(?:100644|100755) blob [0-9a-f]{40}\t(?<relative>[^\r\n\t]+)$')
    Require $m.Success 'Unexpected source tree entry'
    $rel = $m.Groups['relative'].Value
    Require ($rel -notmatch '[\\:"\x00]' -and -not $rel.StartsWith('/') -and
        @($rel.Split('/') | Where-Object { $_ -in @('','.','..') }).Count -eq 0) 'Noncanonical source path'
    $rel
}
function Assert-ProductSource([string]$ManifestName) {
    Require (((Git-Read $Product @('rev-parse','HEAD')) -join '') -ceq $Source) 'Product SHA mismatch'
    Require (((Git-Read $Product @('rev-parse','HEAD^{tree}')) -join '') -ceq $Tree) 'Product tree mismatch'
    Require (@(Git-Read $Product @('status','--porcelain','--untracked-files=all')).Count -eq 0) 'Product checkout changed'
    $rows = [Collections.Generic.List[string]]::new()
    foreach ($line in (Git-Read $Product @('-c','core.quotepath=false','ls-tree','-r','--full-tree',$Source))) {
        $rel = Tree-RelativePath $line
        $path = [IO.Path]::GetFullPath((Join-Path $Product $rel))
        $separator = [IO.Path]::DirectorySeparatorChar
        $comparison = if ($IsWindows) { [StringComparison]::OrdinalIgnoreCase } else { [StringComparison]::Ordinal }
        Require ($path.StartsWith($Product.TrimEnd($separator)+$separator,$comparison)) 'Source path escaped'
        $rows.Add((Hash $path)+[char]9+$rel)
    }
    Require ($rows.Count -eq 1379) 'Unexpected tracked source denominator'
    $manifest = Join-Path $Evidence $ManifestName
    [IO.File]::WriteAllText($manifest,(($rows -join [char]10)+[char]10),$Utf8)
    Require ((Hash $manifest) -ceq $Inventory) 'Raw source inventory mismatch (including CRLF/filter changes)'
}
# A created fixture is eligible only if its actual owner is the invoking user.
# Never fix a failing observation by assigning an owner or changing a token/ACL.
function Assert-CurrentOwnerRows([string]$UserSid,[object[]]$Rows) {
    $roles = @('root','project','src','config','entry','renderer')
    Require ($UserSid -match '^S-1-\d+(?:-\d+)+$' -and $Rows.Count -eq $roles.Count) 'Invalid owner-probe denominator'
    foreach ($role in $roles) {
        $r = @($Rows | Where-Object { $_.role -ceq $role })
        Require ($r.Count -eq 1 -and $r[0].owner -is [string] -and $r[0].owner -ceq $UserSid -and $r[0].reparse -is [bool] -and -not $r[0].reparse) "Fixture owner/reparse admission failed: $role; no ACL/token repair"
    }
}
function Assert-NormalHostTemp {
    $raw = [IO.Path]::GetTempPath()
    $temp = [IO.Path]::GetFullPath($raw).TrimEnd('\')
    Require ($temp -match '^[A-Za-z]:\\.+$') 'Expected existing local OS temp directory'
    $drive = [IO.DriveInfo]::new([IO.Path]::GetPathRoot($temp))
    Require ($drive.DriveType -eq [IO.DriveType]::Fixed -and $drive.DriveFormat -ceq 'NTFS') 'Host temp must be fixed local NTFS'
    $ancestor = [IO.DirectoryInfo]::new($temp)
    while ($null -ne $ancestor) {
        Require ($ancestor.Exists -and -not ($ancestor.Attributes -band [IO.FileAttributes]::ReparsePoint)) "Host temp ancestor absent or reparse: $($ancestor.FullName)"
        $ancestor = $ancestor.Parent
    }
    $root = Join-Path $temp ('keld-t2-owner-probe-'+[Guid]::NewGuid().ToString('N'))
    $project = Join-Path $root 'project'
    $src = Join-Path $project 'src'
    $entry = Join-Path $src 'main.ts'
    $config = Join-Path $project 'keld.config.ts'
    $renderer = Join-Path $project 'index.html'
    Require (-not (Test-Path -LiteralPath $root)) 'Owner probe root already exists'
    foreach ($path in @($root,$project,$src)) {
        $null = New-Item -ItemType Directory -Path $path
    }
    foreach ($file in @($config,$entry,$renderer)) { [IO.File]::WriteAllText($file,'isolated owner probe',$Utf8) }
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $rows = @(foreach ($pair in @(@('root',$root),@('project',$project),@('src',$src),@('config',$config),@('entry',$entry),@('renderer',$renderer))) {
        $item = Get-Item -LiteralPath $pair[1] -Force
        $acl = Get-Acl -LiteralPath $pair[1]
        [pscustomobject]@{role=$pair[0];path=$item.FullName;owner=$acl.GetOwner([Security.Principal.SecurityIdentifier]).Value;reparse=[bool]($item.Attributes -band [IO.FileAttributes]::ReparsePoint)}
    })
    Save-Receipt 'host-normal-temp-ownership.json' @{source=$Source;scope='HOSTED_PROBE_ONLY';userSid=$identity.User.Value;temp=$temp;envTemp=$env:TEMP;envTmp=$env:TMP;envTmpdir=$env:TMPDIR;driveFormat=$drive.DriveFormat;rows=$rows;ownerMutation=$false}
    Assert-CurrentOwnerRows $identity.User.Value $rows
    Write-Host 'PASS normal Host fixture temp ownership; no ownership mutation'
}
function Save-Receipt([string]$Name,$Value) {
    $path = Join-Path $Evidence $Name
    Require (-not (Test-Path -LiteralPath $path)) "Existing evidence: $Name"
    [IO.File]::WriteAllText($path,($Value | ConvertTo-Json -Depth 10),$Utf8)
}
function Read-Packet([string]$Name,[string]$Digest,[string]$Body) {
    $escaped = [regex]::Escape($Name)
    $pattern = '(?s)<!-- KELD-PACKET-BEGIN '+$escaped+' -->\n\x60\x60\x60[^\n]*\n(.*?)\x60\x60\x60\n<!-- KELD-PACKET-END '+$escaped+' -->'
    $found = [regex]::Matches($Body,$pattern)
    Require ($found.Count -eq 1) "Ambiguous packet payload: $Name"
    $bytes = $Utf8.GetBytes($found[0].Groups[1].Value)
    Require ([Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant() -ceq $Digest) "Packet hash mismatch: $Name"
    $path = Join-Path $Evidence $Name
    Require (-not (Test-Path -LiteralPath $path)) 'Existing packet file'
    [IO.File]::WriteAllBytes($path,$bytes)
    $path
}
function Run-Logged([string]$Label,[string]$Program,[string[]]$Argv,[int]$TimeoutMs=720000) {
    $script:Step++
    $stem = '{0:D3}-{1}' -f $script:Step,$Label
    $out = Join-Path $Evidence "$stem.stdout.log"
    $err = Join-Path $Evidence "$stem.stderr.log"
    $before = Hash $Program
    Save-Receipt "$stem-start.json" @{program=$Program;sha256=$before;argv=$Argv;cwd=(Get-Location).ProviderPath;timeoutMs=$TimeoutMs}
    $c = Invoke-NativeCapture $Program $Argv $out $err $TimeoutMs
    $after = if (Test-Path -LiteralPath $Program -PathType Leaf) { Hash $Program } else { $null }
    $outHash = if (Test-Path -LiteralPath $out -PathType Leaf) { Hash $out } else { $null }
    $errHash = if (Test-Path -LiteralPath $err -PathType Leaf) { Hash $err } else { $null }
    Save-Receipt "$stem-result.json" @{label=$Label;capture=$c;before=$before;after=$after;stdoutSha256=$outHash;stderrSha256=$errHash}
    Require ($c.started -and $c.ownedProcessExitConfirmed -and $c.drained -and -not $c.timedOut -and $null -eq $c.error -and $c.exitCode -eq 0 -and $before -ceq $after) "Failed boundary: $Label; preserve artifacts; no retry"
    Assert-NoCleanupFailure $out $err
    Write-Host "PASS boundary=$Label exit=0 stdout_sha256=$outHash stderr_sha256=$errHash"
    [pscustomobject]@{Stdout=$out;Stderr=$err;Text=[IO.File]::ReadAllText($out)}
}
function Build-Test([string]$Package,[string]$Target,[string[]]$Options) {
    $log = Run-Logged "build-$Target" $Cargo (@('test','--locked','--target','x86_64-pc-windows-msvc','-p',$Package)+$Options+@('--no-run','--message-format=json')) 3600000
    $records = @(foreach ($line in Get-Content -LiteralPath $log.Stdout) {
        if ($line.StartsWith('{')) {
            $j = ConvertFrom-Json -InputObject $line -AsHashtable
            if ($j['reason'] -ceq 'compiler-artifact' -and $j['executable']) { $j }
        }
    })
    $script:CargoRecords = $records
    Select-Binary $Package $Target $true
}
function Select-Binary([string]$Package,[string]$Target,[bool]$Test) {
    $crate = [IO.Path]::GetFullPath((Join-Path $Product "crates/$Package"))
    $rows = @($script:CargoRecords | Where-Object {
        $_.target.name -ceq $Target -and $_.profile.test -is [bool] -and $_.profile.test -eq $Test -and
        ([IO.Path]::GetFullPath($_.target.src_path)).StartsWith($crate.TrimEnd('\')+'\',[StringComparison]::OrdinalIgnoreCase)
    })
    $paths = @($rows | ForEach-Object { $_.executable } | Sort-Object -Unique)
    Require ($paths.Count -eq 1) "Expected one Cargo executable: $Target"
    $binary = [IO.Path]::GetFullPath($paths[0])
    Require ($binary.StartsWith($env:CARGO_TARGET_DIR.TrimEnd('\')+'\',[StringComparison]::OrdinalIgnoreCase)) 'Foreign Cargo executable'
    $script:BinaryPins[$binary] = Hash $binary
    Save-Receipt "binary-$Target.json" @{package=$Package;target=$Target;test=$Test;path=$binary;sha256=$script:BinaryPins[$binary];records=$rows}
    $binary
}
function Assert-BinaryPins {
    foreach ($path in $script:BinaryPins.Keys) {
        Require ((Hash $path) -ceq $script:BinaryPins[$path]) "Pinned binary changed: $path"
    }
}
function Assert-NoOwnedOrphans {
    $rows = @(Get-CimInstance Win32_Process | Where-Object {
        $_.Name -match '^(keld(?:[-_].*)?|bun|windows_held_environment_descendant|windows_primary_generation-.*|no_flag_windows-.*)\.exe$'
    } | Select-Object Name,ProcessId,ExecutablePath)
    Require ($rows.Count -eq 0) "Dedicated runner has unexpected Keld/Bun fixture processes: $($rows | ConvertTo-Json -Compress)"

}
function Run-Exact([string]$Binary,[string]$Package,[string]$Selector,[bool]$Ignored,[string]$Marker='') {
    $name = $Selector.Split(':')[-1]
    Assert-BinaryPins
    Assert-NoOwnedOrphans
    $digest = Hash $Binary
    $opts = @($Selector,'--exact')
    if ($Ignored) { $opts += '--ignored' }
    Push-Location (Join-Path $Product "crates/$Package")
    try {
        $list = Run-Logged "list-$name" $Binary ($opts+@('--list','--format','terse')) 60000
        Require (@($list.Text -split '\r?\n' | Where-Object { $_ -ceq "$($Selector): test" }).Count -eq 1) "Absent/ambiguous selector: $Selector"
        Require ((Hash $Binary) -ceq $digest) 'Test binary changed after discovery'
        $result = Run-Logged $name $Binary ($opts+@('--nocapture','--test-threads=1'))
        Assert-ExactTest $list.Text $result.Text $Selector $Marker
        if ($Marker -match 'hold_ms') {
            $hold = [regex]::Match($result.Text,'at_risk=1 hold_ms=(\d+)')
            Require ($hold.Success -and [long]$hold.Groups[1].Value -ge 2000) 'Missing >=2s native held-child evidence'
        }
        Require ((Hash $Binary) -ceq $digest) 'Test binary changed'
        Assert-BinaryPins
        Assert-NoOwnedOrphans
        Save-Receipt "test-$name.json" @{selector=$Selector;source=$Source;binarySha256=$digest;ignored=$Ignored;status='HOSTED_PASS';physical=$false;signing=$false}
        $script:Completed.Add($Selector)
        Write-Host "HOSTED_PASS $Selector"
    } finally { Pop-Location }
}
Require ($IsWindows -and $env:GITHUB_ACTIONS -ceq 'true' -and $env:RUNNER_OS -ceq 'Windows' -and $env:GITHUB_EVENT_NAME -ceq 'pull_request') 'Only hosted Windows PR execution admitted'
$Evidence = Join-Path $env:RUNNER_TEMP "keld-t2-advisory-$Lane"
Require (-not (Test-Path -LiteralPath $Evidence)) 'Existing evidence root'
$null = New-Item -ItemType Directory -Path $Evidence
$Product = (Resolve-Path (Join-Path $env:GITHUB_WORKSPACE 'product')).Path
$Advisory = (Resolve-Path (Join-Path $env:GITHUB_WORKSPACE 'advisory')).Path
$script:Step = 0
$script:Completed = [Collections.Generic.List[string]]::new()
$script:BinaryPins = @{}
try {
    $event = Get-Content -Raw -LiteralPath $env:GITHUB_EVENT_PATH | ConvertFrom-Json -AsHashtable
    Require (((Git-Read $Advisory @('rev-parse','HEAD')) -join '') -ceq $env:GITHUB_SHA) 'Diagnostic checkout mismatch'
    Validate-Event $event $env:GITHUB_REF $env:GITHUB_SHA $env:GITHUB_REPOSITORY ((Git-Read $Advisory @('show','-s','--format=%P','HEAD')) -join '')
    $paths = @('.github/workflows/t2-windows-advisory.yml','.github/scripts/t2-windows-advisory.ps1','.github/scripts/t2-windows-advisory.test.ps1')
    $changes = @(Git-Read $Advisory @('diff','--no-renames','--name-status',$Base,$event.pull_request.head.sha))
    Require ($changes.Count -eq $paths.Count) 'Unexpected diagnostic scope'
    $diagnosticPins = [ordered]@{}
    foreach ($path in $paths) {
        Require ($changes -ccontains ('A'+[char]9+$path)) "Only named additive diagnostic paths admitted: $path"
        $diagnosticPins[$path] = Hash (Join-Path $Advisory $path)
    }
    Save-Receipt 'diagnostic-files.json' $diagnosticPins
    Assert-ProductSource 'source-before.tsv'
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = [Security.Principal.WindowsPrincipal]::new($identity)
    Save-Receipt 'admission.json' @{scope='HOSTED_DIAGNOSTIC_ONLY';source=$Source;tree=$Tree;sourceInventory=$Inventory;diagnosticHead=$event.pull_request.head.sha;diagnosticMerge=$env:GITHUB_SHA;eventBase=$Base;run=$env:GITHUB_RUN_ID;attempt=$env:GITHUB_RUN_ATTEMPT;lane=$Lane;os=[Environment]::OSVersion.VersionString;ps=$PSVersionTable.PSVersion.ToString();admin=$principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator);session=(Get-Process -Id $PID).SessionId;physical=$false;signing=$false}
    foreach ($name in @('GH_TOKEN','GITHUB_TOKEN','GITHUB_OUTPUT','GITHUB_ENV','GITHUB_PATH','GITHUB_STEP_SUMMARY','ACTIONS_RUNTIME_TOKEN','ACTIONS_ID_TOKEN_REQUEST_TOKEN')) {
        [Environment]::SetEnvironmentVariable($name,$null,'Process')
    }
    $comment = Invoke-RestMethod -Uri 'https://api.github.com/repos/gyldlab/keld/issues/comments/7569466894' -UserAgent 'Keld-T2-advisory' -TimeoutSec 60
    Require ($comment.id -eq 7569466894 -and $comment.issue_url -ceq 'https://api.github.com/repos/gyldlab/keld/issues/1389' -and $comment.user.login -ceq '0monish') 'Packet comment identity mismatch'
    $body = $comment.body
    Require ($body -is [string]) 'No pinned packet body'
    $packet = Read-Packet 'accept.ps1' '578d67d38cf158a18867a2f20a38f4884fd30dcb543e8923aa89df68fcd7a51a' $body
    $tokens = $null; $errors = $null
    $ast = [System.Management.Automation.Language.Parser]::ParseFile($packet,[ref]$tokens,[ref]$errors)
    Require ($errors.Count -eq 0) 'Packet parser failure'
    foreach ($name in @('Invoke-NativeCapture','Assert-NoCleanupFailure')) {
        $nodes = @($ast.FindAll({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name},$false))
        Require ($nodes.Count -eq 1) "Missing/ambiguous packet helper: $name"
        . ([ScriptBlock]::Create($nodes[0].Extent.Text))
    }
    Set-Location $Product
    if ($Lane -ceq 'packet') {
        $reg = Read-Packet 'packet-regression.ps1' '2f9e63fda44f4111d5616d7a1ffdfd513d8207a5aad21fc2380c0b5bcbaa85ba' $body
        $ps = (Get-Process -Id $PID).Path
        $controls = Join-Path $Advisory '.github/scripts/t2-windows-advisory.test.ps1'
        $check = Run-Logged 'advisory-admission-regressions' $ps @('-NoLogo','-NoProfile','-NonInteractive','-File',$controls,'-ScriptPath',$PSCommandPath)
        Require ($check.Text -match 'ADVISORY CONTROLS 12/12 PASS') 'Advisory control count mismatch'
        $python = (Get-Command python.exe -CommandType Application | Select-Object -First 1).Source
        $result = Run-Logged 'packet-regression' $ps @('-NoLogo','-NoProfile','-NonInteractive','-File',$reg,'-Packet',$packet,'-EvidenceRoot',$Evidence,'-Python',$python)
        Require ($result.Text -match 'PACKET CONTROLS 16/16 PASS') 'Packet regression count mismatch'
        $records = @(Get-ChildItem -LiteralPath $Evidence -Recurse -Filter regression-result.json)
        Require ($records.Count -eq 1) 'No unique packet result'
        $receipt = Get-Content -Raw -LiteralPath $records[0].FullName | ConvertFrom-Json -AsHashtable
        Require ($receipt.isWindows -is [bool] -and $receipt.isWindows -and $receipt.packetSha256 -ceq (Hash $packet) -and @($receipt.cases).Count -eq 16 -and @($receipt.cases | Where-Object { $_.result -cne 'PASS' }).Count -eq 0) 'Packet receipt mismatch'
        $script:Completed.Add('packet-regression-16')
    } else {
        $Cargo = (Get-Command cargo.exe -CommandType Application | Select-Object -First 1).Source
        $Rustc = (Get-Command rustc.exe -CommandType Application | Select-Object -First 1).Source
        $rv = Run-Logged 'rustc-version' $Rustc @('-Vv') 60000
        Require ($rv.Text -match '(?m)^release: 1\.99\.1\s*$' -and $rv.Text -match '(?m)^host: x86_64-pc-windows-msvc\s*$') 'Wrong Rust toolchain'
        $env:CARGO_TARGET_DIR = Join-Path $env:RUNNER_TEMP "keld-t2-target-$Lane"
        Require (-not (Test-Path -LiteralPath $env:CARGO_TARGET_DIR)) 'Existing build target'
        if ($Lane -ceq 'host') {
            # Previous exact ordinary CI used OS temp; our extra LocalAppData
            # override was not admitted by the actual project-owner guard.
            # Probe untouched default TEMP/TMP/TMPDIR before building anything.
            Assert-NormalHostTemp
        } else {
            $temp = Join-Path $env:LOCALAPPDATA ('Keld\t2-hosted-'+$env:GITHUB_RUN_ID+'-'+$env:GITHUB_RUN_ATTEMPT+'-'+$Lane)
            Require (-not (Test-Path -LiteralPath $temp)) 'Existing native fixture temp'
            $null = New-Item -ItemType Directory -Path $temp
            $env:TEMP=$temp; $env:TMP=$temp; $env:TMPDIR=$temp
        }
        if ($Lane -in @('runtime','host')) {
            $Bun = (Get-Command bun.exe -CommandType Application | Select-Object -First 1).Source
            $bv = Run-Logged 'bun-version' $Bun @('--version') 60000
            Require ($bv.Text.Trim() -ceq '1.4.4') 'Wrong Bun version'
            foreach ($pkg in @('kipc','api','electron')) {
                Push-Location (Join-Path $Product "packages/@keld/$pkg")
                try { $null = Run-Logged "links-$pkg" $Bun @('install','--frozen-lockfile') 300000 } finally { Pop-Location }
            }
        }
        if ($Lane -ceq 'runtime') {
            $bin = Build-Test 'keld-runtime' 'windows_primary_generation' @('--test','windows_primary_generation')
            Run-Exact $bin 'keld-runtime' 'families::windows_primary_family_release_covers_real_crash_generations' $true 'KELD_T2_PRIMARY_FAMILIES .*enrolled=true sealed=true live_echo=true'
        } elseif ($Lane -ceq 'wv') {
            $bin = Build-Test 'keld-wv' 'keld_wv' @('--features','media-acceptance','--lib')
            foreach ($name in @('windows_zero_controller_constructor_is_running','windows_zero_controller_quit_gates_idle_on_the_release_witness','windows_ephemeral_quit_keeps_the_directory_when_release_is_unproved','windows_release_witness_does_not_replace_the_browser_receipt')) {
                Run-Exact $bin 'keld-wv' "webview2::media_acceptance::tests::profile_release::$name" $true 'KELD_T2_PROFILE_ROOT '
            }
        } else {
            $bin = Build-Test 'keld-host' 'no_flag_windows' @('--features','profile-test-hooks,kel135-profile-test-root','--test','no_flag_windows')
            $null = Select-Binary 'keld-host' 'keld-host' $false
            $null = Select-Binary 'keld-host' 'keld-role-launcher' $false
            $helper = Join-Path $env:CARGO_TARGET_DIR 'windows_held_environment_descendant.exe'
            $null = Run-Logged 'build-held-helper' $Rustc @('--edition=2024','--target','x86_64-pc-windows-msvc',(Join-Path $Product 'crates/keld-host/tests/fixtures/windows_held_environment_descendant.rs'),'-o',$helper) 120000
            $sig = Get-AuthenticodeSignature -LiteralPath $helper
            Require ($sig.Status -eq 'NotSigned') 'Expected deliberately unsigned helper, not a signature error'
            $script:BinaryPins[$helper] = Hash $helper
            Save-Receipt 'unsigned-helper.json' @{sha256=$script:BinaryPins[$helper];signatureStatus=$sig.Status.ToString();scope='unsigned fixture only'}
            $env:KELD_T2_HELD_DESCENDANT_HELPER=$helper
            Run-Exact $bin 'keld-host' 'profiles::release_witness::ephemeral::ephemeral_renderer_close_waits_for_non_family_release' $true 'KELD_T2_EPHEMERAL_RELEASE facade=false .*at_risk=1 hold_ms=\d+ .*deleted=true'
            Run-Exact $bin 'keld-host' 'profiles::release_witness::ephemeral::ephemeral_zero_window_quit_waits_for_non_family_release' $true 'KELD_T2_EPHEMERAL_RELEASE facade=true .*at_risk=1 hold_ms=\d+ .*deleted=true'
            Run-Exact $bin 'keld-host' 'facade_ready::admitted::windows_direct_entry_boot_mode_survives_environment_deletion' $false
            Run-Exact $bin 'keld-host' 'dev_lifecycle::shipping_windows_keld_dev_cleans_a_facade_stage_after_the_attempt_job_empties' $false 'KELD_GH1188_AC19 stalled=true .*stage_count=0'
        }
    }
    Assert-ProductSource 'source-after.tsv'
    Assert-BinaryPins
    Assert-NoOwnedOrphans
    foreach ($path in $diagnosticPins.Keys) {
        Require ((Hash (Join-Path $Advisory $path)) -ceq $diagnosticPins[$path]) 'Diagnostic file changed'
    }
    $expected = @{packet=1;runtime=1;wv=4;host=4}[$Lane]
    Require ($Completed.Count -eq $expected) 'Incomplete supplemental scope'
    $receipts = [ordered]@{}
    foreach ($file in (Get-ChildItem -LiteralPath $Evidence -Recurse -File | Sort-Object FullName)) {
        $rel = [IO.Path]::GetRelativePath($Evidence,$file.FullName)
        $receipts[$rel] = Hash $file.FullName
    }
    Save-Receipt 'result.json' @{status='HOSTED_DIAGNOSTIC_PASS';source=$Source;tree=$Tree;lane=$Lane;completed=@($Completed.ToArray());run=$env:GITHUB_RUN_ID;attempt=$env:GITHUB_RUN_ATTEMPT;diagnosticHead=$event.pull_request.head.sha;diagnosticMerge=$env:GITHUB_SHA;evidenceSha256=$receipts;physical=$false;signing=$false;mergeAuthority=$false}
} catch {
    Save-Receipt 'blocked.json' @{status='HOSTED_DIAGNOSTIC_BLOCKED';source=$Source;lane=$Lane;completed=@($Completed.ToArray());message=$_.Exception.Message;physical=$false;signing=$false}
    throw
}

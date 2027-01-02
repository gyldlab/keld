# GH-1189 test-only Windows build. This script MUST NOT run either native executable.
# Independent exact-target review and an exclusive Windows operator slot are required
# before -Build. Source and manifest hashes bind the reviewed input set.
[CmdletBinding()]
param([switch]$Build)
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'Requires native Windows' }

$here = Split-Path -Parent $PSCommandPath
$repo = (Resolve-Path (Join-Path $here '..\..\..')).Path
$manifest = Join-Path $here 'gh1189_taskdialog_v6.manifest'
$target = 'x86_64-pc-windows-msvc'

# Freeze each independently reviewed input. Reject substitutions before and after a build.
$inputs = @(
    @{ Path = (Join-Path $here 'gh1189_taskdialog_fixture.rs'); Hash = 'CD4257CF7C1D2FF9462C8506E320B325B2E116941ED0E577A4E542D8D766BF0E' }
    @{ Path = (Join-Path $here 'gh1189_winevent_observer.rs'); Hash = '3B7F94806639E9876B932C4B04E0081BECEEA7AFDBD2C1F32DDC087A2EDA5CD3' }
    @{ Path = $manifest; Hash = '3CBF2DF66E7AACB0A4992FF2F50C2F2A6010C20BF133CD6E6E29C1822B56D84E' }
    @{ Path = (Join-Path $here 'AGENTS.md'); Hash = '28BB7214FBD2409411BC0883887285A7AE2CE0E7CC01C750A1DF795B18D8F6A0' }
)
function Assert-ReviewedInputs {
    foreach ($input in $inputs) {
        if (-not (Test-Path -LiteralPath $input.Path -PathType Leaf)) {
            throw "Reviewed input is missing: $($input.Path)"
        }
        $current = (Get-FileHash -LiteralPath $input.Path -Algorithm SHA256).Hash
        if ($current -ne $input.Hash) {
            throw "Source hash differs from reviewed input: $($input.Path)"
        }
    }
}
Assert-ReviewedInputs
if (-not $Build) {
    Write-Output 'PREVIEW ONLY: reviewed source, FFI ownership, Cargo target and manifest hashes match.'
    Write-Output "PREVIEW ONLY: build example gh1189_taskdialog_fixture for $target with Common-Controls v6 manifest."
    Write-Output "PREVIEW ONLY: build example gh1189_winevent_observer for $target."
    Write-Output 'No compiler, native UI, or test process was started.'
    return
}

# The default PowerShell PATH can select Git's link.exe and omit the Windows SDK mt.exe.
# Load a detected Visual Studio x64 developer environment in this process only.
$programFilesX86 = [Environment]::GetEnvironmentVariable('ProgramFiles(x86)')
if ([string]::IsNullOrWhiteSpace($programFilesX86)) { throw 'ProgramFiles(x86) is unavailable' }
$vswhere = Join-Path $programFilesX86 'Microsoft Visual Studio/Installer/vswhere.exe'
if (-not (Test-Path -LiteralPath $vswhere -PathType Leaf)) { throw 'Visual Studio discovery tool unavailable' }
$install = @(& $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath)
if ($LASTEXITCODE -ne 0 -or $install.Count -ne 1 -or [string]::IsNullOrWhiteSpace($install[0])) {
    throw 'Cannot identify exactly one supported Visual Studio installation'
}
$vsRoot = (Resolve-Path -LiteralPath $install[0]).Path
$vcvars = Join-Path $vsRoot 'VC/Auxiliary/Build/vcvars64.bat'
if (-not (Test-Path -LiteralPath $vcvars -PathType Leaf)) { throw 'MSVC x64 environment script missing' }
$cmdLine = 'call "' + $vcvars + '" >nul && set'
$environment = @(& $env:ComSpec /d /s /c $cmdLine)
if ($LASTEXITCODE -ne 0) { throw 'MSVC environment setup failed' }
foreach ($entry in $environment) {
    $separator = $entry.IndexOf('=')
    if ($separator -gt 0) {
        [Environment]::SetEnvironmentVariable(
            $entry.Substring(0, $separator), $entry.Substring($separator + 1), 'Process')
    }
}
$link = (Get-Command link.exe -ErrorAction Stop).Source
$msvcPrefix = $vsRoot.TrimEnd('\') + '\'
if (-not $link.StartsWith($msvcPrefix, [StringComparison]::OrdinalIgnoreCase)) {
    throw "MSVC linker was not selected: $link"
}
$mt = (Get-Command mt.exe -ErrorAction Stop).Source
$kitPrefix = (Join-Path $programFilesX86 'Windows Kits/10/bin').TrimEnd('\') + '\'
if (-not $mt.StartsWith($kitPrefix, [StringComparison]::OrdinalIgnoreCase) -or
    -not $mt.EndsWith('\x64\mt.exe', [StringComparison]::OrdinalIgnoreCase)) {
    throw "Windows SDK x64 manifest tool was not selected: $mt"
}
if ($manifest.Length -ge 260) { throw 'Manifest input path exceeds linker limit' }
Assert-ReviewedInputs

Push-Location $repo
try {
    $metadata = & cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Cargo target lookup failed' }
    $binDir = Join-Path $metadata.target_directory "$target\debug\examples"
    $fixture = Join-Path $binDir 'gh1189_taskdialog_fixture.exe'
    # Cargo does not track /MANIFESTINPUT bytes. Remove the old output so Cargo relinks it.
    if (Test-Path -LiteralPath $fixture) { Remove-Item -LiteralPath $fixture -Force }
    if (Test-Path -LiteralPath $fixture) { throw 'Stale fixture executable could not be removed' }
    & cargo rustc -p keld-wv --locked --target $target --example gh1189_taskdialog_fixture -- -C 'link-arg=/MANIFEST:EMBED' -C "link-arg=/MANIFESTINPUT:$manifest"
    if ($LASTEXITCODE -ne 0) { throw 'TaskDialog fixture build failed' }
    & cargo build -p keld-wv --locked --target $target --example gh1189_winevent_observer
    if ($LASTEXITCODE -ne 0) { throw 'WinEvent observer build failed' }
    Assert-ReviewedInputs
    $observer = Join-Path $binDir 'gh1189_winevent_observer.exe'
    if (-not (Test-Path -LiteralPath $fixture -PathType Leaf) -or
        -not (Test-Path -LiteralPath $observer -PathType Leaf)) { throw 'Expected executables missing' }
    $probeDir = Join-Path $metadata.target_directory 'gh1189'
    New-Item -ItemType Directory -Path $probeDir -Force | Out-Null
    $probe = Join-Path $probeDir 'fixture-manifest-resource1.xml'
    & $mt "-inputresource:$fixture;#1" "-out:$probe"
    if ($LASTEXITCODE -ne 0) { throw 'Manifest resource extraction failed' }
    $embedded = [IO.File]::ReadAllText($probe)
    if ($embedded -notmatch 'Microsoft\.Windows\.Common-Controls' -or
        $embedded -notmatch '6\.0\.0\.0') { throw 'Required v6 Common-Controls manifest absent' }
    Write-Output "BUILT, NOT RUN: $fixture"
    Write-Output "BUILT, NOT RUN: $observer"
    foreach ($exe in @($fixture, $observer)) {
        $digest = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
        Write-Output "EXECUTABLE SHA256: $digest $exe"
    }
    Write-Output "EMBEDDED MANIFEST VERIFIED: $probe"
} finally {
    Pop-Location
}

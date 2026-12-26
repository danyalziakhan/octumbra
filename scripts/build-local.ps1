<#
.SYNOPSIS
Builds octumbra.exe and octumbra-launcher.exe locally with the settings of the published VODKA 0.9.2 build.
.DESCRIPTION
Works on a PC without any build tools. scripts/setup-toolchain.ps1 downloads the pinned ones into .toolchain first.
Needs no git checkout. The settings come from vodka/scripts/build-release.ps1 and from the published
0.9.2 executables:

  rustc 1.100.1 (20ddd0171)   Embedded in both executables. rust-toolchain.toml says 1.98.1.
  MSVC 14.51.36260            From the PE linker version and Rich header. Shipped in VS 18.11.2.
  clang-cl 23.1.4             For the Opus decoder (crates/larp-opus/build.rs).
                              23.1.1 to 23.1.4 reproduce the published functions. MSVC and 23.1.5+ do not.
  dxc 1.8.2502.11             From Windows SDK 10.0.26100.7705. Reproduces the published shaders.
  target-cpu=x86-64-v3        octumbra.exe only.
  fat LTO, 1 codegen unit     octumbra.exe only. The launcher uses Cargo's release defaults.
  F:\DevCaches\Cargo          Cargo home. Its path is embedded in panic messages.

octumbra.exe is optimized with the profile pgo\vodka.profdata, recorded by scripts\pgo-virage.ps1.
Cargo still calls the program "vodka" because the PGO profile finds its functions by name.
It gets its real name when it is staged.
.PARAMETER Only
Runtime (octumbra.exe), Launcher (octumbra-launcher.exe) or All (default, also stages dist).
.PARAMETER BuildId
Text embedded as the build ID, <12 hex>-<14 digits>. Defaults to twelve zeros and the UTC time.
.PARAMETER PgoProfdata
Another merged LLVM profile in place of pgo\vodka.profdata, trained with rustc 1.100.1.
.PARAMETER NoPgo
Builds without a profile in target\quick. Faster to build, for work on the code.
.PARAMETER PgoGenerate
Builds only an instrumented octumbra.exe under target\pgo for training. It is slow and not for
normal play. It writes .toolchain\pgo\raw\*.profraw every 30 seconds while the game runs.
#>
[CmdletBinding()]
param(
    [ValidateSet('All', 'Runtime', 'Launcher')][string]$Only = 'All',
    [ValidatePattern('^[0-9a-f]{12}-\d{14}$')][string]$BuildId =
        ('0' * 12 + '-' + (Get-Date).ToUniversalTime().ToString('yyyyMMddHHmmss')),
    [string]$PgoProfdata,
    [switch]$NoPgo,
    [switch]$PgoGenerate
)
$ErrorActionPreference = 'Stop'
$repo = (Get-Item -LiteralPath (Join-Path $PSScriptRoot '..')).FullName
$tools = Join-Path $repo '.toolchain'
$sdkVersion = '10.0.26100.0'

& (Join-Path $PSScriptRoot 'setup-toolchain.ps1') -Destination $tools
$versions = @{}
foreach ($group in (Get-Content -Raw -LiteralPath (Join-Path $PSScriptRoot 'toolchain.json') | ConvertFrom-Json).groups) {
    $versions[$group.name] = $group.version
}
$rust = $versions.rust
$vc = (Get-ChildItem -LiteralPath "$tools\msvc\$($versions.msvc)\VC\Tools\MSVC" -Directory | Select-Object -First 1).FullName
$sdk = "$tools\sdk\$($versions.sdk)\Windows Kits\10"
$dxc = "$sdk\bin\$sdkVersion\x64\dxc.exe"
$clang = "$tools\llvm\$($versions.llvm)\bin"
$node = "$tools\node\$($versions.node)"
$pnpm = "$node\pnpm\bin\pnpm.mjs"
$rustHome = "$tools\rust\$rust"
$cargo = "$rustHome\cargo\bin\cargo.exe"
foreach ($path in "$vc\bin\Hostx64\x64\link.exe", "$clang\clang-cl.exe", $dxc, "$node\node.exe", $pnpm, $cargo) {
    if (-not (Test-Path -LiteralPath $path)) { throw "Missing build tool '$path'." }
}
if (([bool]$PgoProfdata + [bool]$NoPgo + [bool]$PgoGenerate) -gt 1) {
    throw 'Use only one of -PgoProfdata, -NoPgo and -PgoGenerate.'
}
if ($PgoGenerate) { $Only = 'Runtime' }
elseif (-not $PgoProfdata -and -not $NoPgo) { $PgoProfdata = "$repo\pgo\vodka.profdata" }
if ($PgoProfdata) { $PgoProfdata = (Resolve-Path -LiteralPath $PgoProfdata).ProviderPath.Replace('\', '/') }

$saved = @{}
function Set-Env([hashtable]$Values) {
    foreach ($name in $Values.Keys) {
        if (-not $saved.ContainsKey($name)) { $saved[$name] = [Environment]::GetEnvironmentVariable($name) }
        if ($null -eq $Values[$name]) { Remove-Item -LiteralPath "Env:$name" -ErrorAction SilentlyContinue }
        else { [Environment]::SetEnvironmentVariable($name, $Values[$name]) }
    }
}
function Invoke-Step([string]$Dir, [scriptblock]$Command) {
    Push-Location -LiteralPath $Dir
    try {
        $global:LASTEXITCODE = 0
        & $Command
        if ($LASTEXITCODE -ne 0) { throw "Build step in '$Dir' failed with exit code $LASTEXITCODE." }
    } finally { Pop-Location }
}

# F: is only a name for .toolchain\drive-f, so embedded registry paths equal the published ones.
# With F: in use, the folder itself does as well.
$drive = Join-Path $tools 'drive-f'
New-Item -ItemType Directory -Force -Path "$drive\DevCaches\Cargo" | Out-Null
$mapped = $false
$cargoHome = 'F:\DevCaches\Cargo'
if (-not (Test-Path -LiteralPath 'F:\')) {
    & subst F: $drive
    $mapped = $LASTEXITCODE -eq 0
}
if (-not $mapped -and (& subst) -notcontains "F:\: => $drive") { $cargoHome = "$drive\DevCaches\Cargo" }

try {
    # The same variables vcvars64.bat sets. With VSCMD_ARG_TGT_ARCH present, rustc and the cc
    # crate take cl.exe and link.exe from PATH and do not search for an installed Visual Studio.
    Set-Env @{
        PATH = "$vc\bin\Hostx64\x64;$sdk\bin\$sdkVersion\x64;$clang;$node;$env:PATH"
        INCLUDE = @("$vc\include") + ('ucrt', 'shared', 'um', 'winrt', 'cppwinrt' | ForEach-Object { "$sdk\Include\$sdkVersion\$_" }) -join ';'
        LIB = "$vc\lib\x64;$sdk\Lib\$sdkVersion\ucrt\x64;$sdk\Lib\$sdkVersion\um\x64"
        LIBPATH = $null; CL = $null; _CL_ = $null; LINK = $null; _LINK_ = $null
        VCINSTALLDIR = "$tools\msvc\VC\"
        VCToolsInstallDir = "$vc\"
        VSCMD_ARG_TGT_ARCH = 'x64'
        VisualStudioVersion = '18.0'
        WindowsSdkDir = "$sdk\"
        WindowsSDKVersion = "$sdkVersion\"
        CARGO_HOME = $cargoHome
        RUSTUP_HOME = "$rustHome\rustup"
        RUSTUP_TOOLCHAIN = $rust
        CARGO_ENCODED_RUSTFLAGS = $null
        CARGO_INCREMENTAL = $null
        VODKA_BUILD_ID = $BuildId
        CI = 'true'
    }

    if ($Only -ne 'Runtime') {
        Invoke-Step "$repo\launcher" { & "$node\node.exe" $pnpm install --frozen-lockfile }
        Invoke-Step "$repo\launcher" { & "$node\node.exe" $pnpm run build }
        Set-Env @{ RUSTFLAGS = $null; CARGO_TARGET_DIR = "$repo\target\launcher" }
        Invoke-Step "$repo\launcher\src-tauri" { & $cargo build --release --locked }
    }
    if ($Only -ne 'Launcher') {
        $flags = @('-C', 'target-cpu=x86-64-v3')
        if ($PgoProfdata) { $flags += '-C', "profile-use=$PgoProfdata" }
        # Same optimization settings in both passes, so the profile fits the final build.
        $runtimeTarget = if ($PgoProfdata) { "$repo\target" } else { "$repo\target\quick" }
        if ($PgoGenerate) {
            $raw = "$tools\pgo\raw"
            New-Item -ItemType Directory -Force -Path $raw | Out-Null
            $flags += '-C', "profile-generate=$($raw.Replace('\', '/'))"
            $flags += '--cfg', 'pgo_flush'
            $runtimeTarget = "$repo\target\pgo"
        }
        Set-Env @{
            DXC = $dxc
            RUSTFLAGS = $null
            CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
            CARGO_TARGET_DIR = $runtimeTarget
            CARGO_PROFILE_RELEASE_LTO = 'fat'
            CARGO_PROFILE_RELEASE_CODEGEN_UNITS = '1'
        }
        Invoke-Step $repo { & $cargo build --release --locked -p larp --target x86_64-pc-windows-msvc }
    }
} finally {
    Set-Env $saved.Clone()
    if ($mapped) { & subst F: /D }
}

if ($Only -eq 'All') {
    $out = Join-Path $repo 'dist\octumbra-win64'
    New-Item -ItemType Directory -Force -Path "$out\shader-replace\nvidia-od" | Out-Null
    Copy-Item -LiteralPath "$runtimeTarget\x86_64-pc-windows-msvc\release\vodka.exe" -Destination "$out\octumbra.exe"
    Copy-Item -LiteralPath "$repo\target\launcher\release\larp-launcher.exe" -Destination "$out\octumbra-launcher.exe"
    # Retired replacements are compiled but not shipped, as in vodka/scripts/build-release.ps1.
    $retiredSource = Get-Content -Raw -LiteralPath "$repo\crates\larp-gpu\src\retired_shaders.rs"
    $retired = [regex]::Matches($retiredSource, '"([0-9a-f]{16}\.\w+)"') | ForEach-Object { $_.Groups[1].Value }
    Get-ChildItem -LiteralPath "$repo\target\shader-replace" -File |
        Where-Object { $retired -notcontains $_.BaseName } |
        Copy-Item -Destination "$out\shader-replace"
    Copy-Item -Path "$repo\target\shader-replace\nvidia-od\*.dxil" -Destination "$out\shader-replace\nvidia-od"
    Write-Host "Staged $out (build $BuildId)."
}

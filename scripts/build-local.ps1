<#
.SYNOPSIS
Builds octumbra.exe and octumbra-launcher.exe with the pinned tools and release settings.
.DESCRIPTION
Works on a PC without any build tools. scripts/setup-toolchain.ps1 downloads the pinned ones into .toolchain first.
Needs no git checkout. The settings come from the release this project is based on, and from its published
0.9.2 executables:

  rustc 1.100.1 (20ddd0171)   Embedded in both executables. rust-toolchain.toml says 1.98.1.
  MSVC 14.51.36260            From the PE linker version and Rich header. Shipped in VS 18.11.2.
  clang-cl 23.1.4             For the Opus and Deflate decoders (crates/larp-opus/build.rs, crates/larp-deflate/build.rs).
                              23.1.1 to 23.1.4 reproduce the published functions. MSVC and 23.1.5+ do not.
  dxc 1.8.2502.11             From Windows SDK 10.0.26100.7705. Reproduces the published shaders.
  target-cpu=x86-64-v3        octumbra.exe only.
  fat LTO, 1 codegen unit     octumbra.exe only. The launcher uses Cargo's release defaults.
  F:\DevCaches\Cargo          Cargo home. Its path is embedded in panic messages.

octumbra.exe is optimized with the profile pgo\octumbra.profdata, recorded by scripts\pgo-virage.ps1.
Cargo names the program after apps/larp/Cargo.toml, as the PGO profile finds its functions by that name.
It gets its real name when it is staged.
.PARAMETER Only
Runtime (octumbra.exe), Launcher (octumbra-launcher.exe) or All (default, also stages dist).
.PARAMETER BuildId
Text embedded as the build ID, <12 hex>-<14 digits>. By default it comes from the source files: a hash
of their names, sizes and dates, and the date of the newest one. Without a change it stays the same,
so nothing is compiled again.
.PARAMETER PgoProfdata
Another merged LLVM profile in place of pgo\octumbra.profdata, trained with rustc 1.100.1.
.PARAMETER NoPgo
Builds without a profile in target\quick. Faster to build, for work on the code.
.PARAMETER PgoGenerate
Builds only an instrumented octumbra.exe under target\pgo for training. It is slow and not for
normal play. It writes .toolchain\pgo\raw\*.profraw every 30 seconds while the game runs.
.PARAMETER Detailed
Shows the full output of every tool instead of one line per step. The log in target\logs always has it.
.PARAMETER Clean
Deletes the compiled files in target first, so everything is compiled again. With -Only, just that part.
It lists the folders and asks before it deletes. dist, the logs and recordings for the profile are kept.
.PARAMETER Reset
Like -Clean for everything, and also deletes the build tools and packages, which are then downloaded again.
.PARAMETER NoBuild
With -Clean or -Reset: only deletes.
.PARAMETER Yes
With -Clean or -Reset: does not ask.
.PARAMETER Help
Lists the options and does nothing else.
#>
[CmdletBinding(PositionalBinding = $false)]
param(
    [string]$Only = 'All',
    [ValidatePattern('^[0-9a-f]{12}-\d{14}$')][string]$BuildId,
    [string]$PgoProfdata,
    [switch]$NoPgo,
    [switch]$PgoGenerate,
    [switch]$Detailed,
    [switch]$Clean,
    [switch]$Reset,
    [switch]$NoBuild,
    [switch]$Yes,
    [switch]$Help,
    [Parameter(ValueFromRemainingArguments = $true)][string[]]$Unknown
)
$ErrorActionPreference = 'Stop'
if ($Help) {
    Write-Host @'

  Builds Octumbra into dist\octumbra-win64. The first run also downloads the build tools.

  Usage: build.cmd [options]

  Build
    -Only Launcher       Build only the launcher, without copying it to dist
    -Only Runtime        Build only Octumbra itself, without copying it to dist
    -NoPgo               Build without the recorded profile. The program is less optimized
    -Detailed            Show all output instead of one line per step

  Clean
    -Clean               Delete the compiled files, then build everything again
    -Clean -Only ...     The same for just that part
    -Reset               Also delete the build tools and packages, then download them again
    -NoBuild             With -Clean or -Reset: only delete, do not build
    -Yes                 With -Clean or -Reset: do not ask first

  Profile and releases
    -PgoGenerate         Build the slow recording version for scripts\pgo-virage.ps1
    -PgoProfdata <file>  Use another profile than the one in the pgo folder
    -BuildId <id>        Set the build ID: 12 hex digits, a dash and 14 digits

    -Help                Show this list

  Examples
    build.cmd
    build.cmd -Clean -Only Launcher
    build.cmd -Reset -NoBuild

  Cleaning never deletes your source code, dist or the logs in target\logs.

'@
    exit 0
}
if ($Only -notin 'All', 'Runtime', 'Launcher') { $Unknown = @("-Only $Only") + $Unknown }
if ($Unknown) {
    Write-Host ''
    Write-Host "  Unknown option: $($Unknown -join ' ')" -ForegroundColor Red
    Write-Host '  build.cmd -Help lists all options.'
    exit 3
}
$repo = (Get-Item -LiteralPath (Join-Path $PSScriptRoot '..')).FullName
$cargoName = [regex]::Match((Get-Content -Raw -LiteralPath "$repo\apps\larp\Cargo.toml"), '(?ms)^\[\[bin\]\].*?^name = "([^"]+)"').Groups[1].Value
if (-not $cargoName) { throw 'apps\larp\Cargo.toml names no program.' }
$tools = Join-Path $repo '.toolchain'
$sdkVersion = '10.0.26100.0'

# Two builds at once would share folders and the F: drive. Windows frees the lock if a build is killed.
$sha = [Security.Cryptography.SHA256]::Create()
$name = [BitConverter]::ToString($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes($repo.ToLowerInvariant())), 0, 8)
$lock = New-Object Threading.Mutex($false, "Octumbra-build-$name")
try { $free = $lock.WaitOne(0) } catch [Threading.AbandonedMutexException] { $free = $true }
if (-not $free) {
    Write-Host ''
    Write-Host '  Another build is already running in another window.' -ForegroundColor Red
    exit 3
}

function Get-SourceId([string[]]$From, [string[]]$Files) {
    $skip = "$repo\launcher\node_modules", "$repo\launcher\.pnpm-store", "$repo\launcher\dist", "$repo\launcher\src-tauri\gen", "$repo\launcher\src-tauri\target"
    $folders = New-Object Collections.Generic.Stack[string]
    foreach ($folder in $From) { $folders.Push("$repo\$folder") }
    $found = New-Object Collections.Generic.List[IO.FileInfo]
    foreach ($file in $Files) { $found.Add("$repo\$file") }
    while ($folders.Count) {
        $folder = New-Object IO.DirectoryInfo($folders.Pop())
        $found.AddRange($folder.GetFiles())
        foreach ($inner in $folder.GetDirectories()) { if ($inner.FullName -notin $skip) { $folders.Push($inner.FullName) } }
    }
    $lines = [string[]]@(foreach ($file in $found) { "$($file.FullName.Substring($repo.Length))|$($file.Length)|$($file.LastWriteTimeUtc.Ticks)" })
    [Array]::Sort($lines, [StringComparer]::Ordinal)
    $hash = [BitConverter]::ToString($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes($lines -join "`n")), 0, 6).Replace('-', '').ToLowerInvariant()
    $newest = ($found | Measure-Object -Property LastWriteTimeUtc -Maximum).Maximum
    "$hash-$($newest.ToString('yyyyMMddHHmmss'))"
}
$saved = @{}
$mapped = $false
if ($PgoGenerate) { $Only = 'Runtime' }

. (Join-Path $PSScriptRoot 'build-ui.ps1')
$Ui = New-Ui -LogPath "$repo\target\logs\build-$((Get-Date).ToString('yyyyMMdd-HHmmss')).log" -Steps @{ All = 5; Launcher = 3; Runtime = 2 }[$Only] -Detailed:$Detailed

function Set-Env([hashtable]$Values) {
    foreach ($name in $Values.Keys) {
        if (-not $saved.ContainsKey($name)) { $saved[$name] = [Environment]::GetEnvironmentVariable($name) }
        if ($null -eq $Values[$name]) { Remove-Item -LiteralPath "Env:$name" -ErrorAction SilentlyContinue }
        else { [Environment]::SetEnvironmentVariable($name, $Values[$name]) }
    }
}
# Cargo counts its work, also when its output goes to a pipe.
$readCargo = {
    if ($args[0] -match '^\s*Building \[.*?\]\s+(\d+)/(\d+)') { $cargoState.Done = [int]$Matches[1]; $cargoState.Total = [int]$Matches[2] }
    elseif ($args[0] -match '^warning: .* generated (\d+) warnings?\b') { $cargoState.Warnings += [int]$Matches[1] }
    elseif ($args[0] -match '^warning: .*(function control flow change detected|Profile in .* partially ignored)') { $cargoState.Profile++ }
}
$showCargo = {
    $left = $cargoState.Total - $cargoState.Done
    $note = if (-not $cargoState.Total) { 'preparing' } elseif ($cargoState.Total -gt 50 -and $left -le 5) { 'the last parts take the longest' }
    Update-Line $cargoState.Done $cargoState.Total "$($cargoState.Done)/$($cargoState.Total)" $note
}
function Invoke-Cargo([string]$Name, [string]$Folder, [string[]]$Arguments) {
    $cargoState = @{ Done = 0; Total = 0; Warnings = 0; Profile = 0 }
    if ($Ui.Live) { Set-Env @{ CARGO_TERM_PROGRESS_WHEN = 'always'; CARGO_TERM_PROGRESS_WIDTH = '100' } }
    Start-Step $Name
    Invoke-Logged $cargo $Arguments $Folder $readCargo $showCargo
    # Cargo's count includes the messages about the profile.
    $code = $cargoState.Warnings - $cargoState.Profile
    $detail = @(
        if ($code -gt 0) { "$code warning$(if ($code -ne 1) { 's' })" }
        if ($cargoState.Profile) { "profile outdated for $($cargoState.Profile) function$(if ($cargoState.Profile -ne 1) { 's' })" }
    ) -join ', '
    Stop-Line $detail
}

function Get-FolderSize([string]$Path) {
    # /L only lists. It is much faster here than Get-ChildItem, and /XJ leaves out linked folders.
    $list = & "$env:SystemRoot\System32\robocopy.exe" $Path "$Path.none" /L /S /NJH /NFL /NDL /NC /BYTES /XJ /R:0 /W:0 /MT:8
    $bytes = [regex]::Match($list -join "`n", 'Bytes\s*:\s+(\d+)').Groups[1].Value
    if ($bytes) { '{0,7:N1} GB' -f ([double]$bytes / 1GB) }
}

function Confirm-Delete {
    if ($Yes) { return $true }
    if ([Console]::IsInputRedirected) { throw 'Deleting needs your confirmation. Add -Yes to delete without a question.' }
    Write-Host '  Delete these for good?' -ForegroundColor White
    Write-Host ''
    Write-Choice 'Y', 'Yes, delete', 'N', 'No, keep them'
    Clear-Key
    # Other keys do nothing, so a slip neither deletes nor cancels.
    do { $key = Read-Key } until ($key -in 'Y', 'N', 'Escape')
    Write-Host ''
    Write-Host ''
    $key -eq 'Y'
}

# Returns whether to go on.
function Clear-Build {
    # Logs hold the output of this run. pgo has recordings that cannot be downloaded again.
    $folders = @(
        if ($Only -eq 'Launcher' -and -not $Reset) { "$repo\target\launcher" }
        elseif (Test-Path -LiteralPath "$repo\target") {
            Get-ChildItem -LiteralPath "$repo\target" -Force |
                Where-Object { $_.Name -ne 'logs' -and ($Reset -or $Only -eq 'All' -or $_.Name -ne 'launcher') } |
                ForEach-Object FullName
        }
        if ($Reset) {
            if (Test-Path -LiteralPath $tools) {
                Get-ChildItem -LiteralPath $tools -Force | Where-Object Name -NE 'pgo' | ForEach-Object FullName
            }
            'node_modules', '.pnpm-store', 'dist' | ForEach-Object { "$repo\launcher\$_" }
        }
    ) | Where-Object { Test-Path -LiteralPath $_ }
    if (-not $folders) { Write-Host '  Nothing to delete.'; Write-Host ''; return $true }

    $ours = @(Get-Process | Where-Object { $_.Path -and ($_.Path.StartsWith("$tools\", 'OrdinalIgnoreCase') -or $_.Path.StartsWith("$repo\target\", 'OrdinalIgnoreCase')) })
    $busy = @($ours | Where-Object Name -NotIn 'mspdbsrv', 'vctip')
    if ($busy) { throw "Another build or a program from it is still running ($(($busy.Name | Sort-Object -Unique) -join ', ')). Nothing was deleted." }

    Write-Host '  This deletes:'
    foreach ($folder in $folders) {
        $size = if (Test-Path -LiteralPath $folder -PathType Container) { Get-FolderSize $folder }
        Write-Host "    $($folder.Substring($repo.Length + 1).PadRight(40)) $size".TrimEnd()
    }
    Write-Host "  Kept: your source code, dist and target\logs$(if ($Reset) { ', and recordings in .toolchain\pgo' })"
    Write-Host ''
    if (-not (Confirm-Delete)) { Write-Host '  Nothing was deleted.'; return $false }
    Stop-Helper $tools
    foreach ($folder in $folders) {
        Write-Log "Deleting $folder"
        # rmdir removes a linked folder without touching what it points to.
        if (Test-Path -LiteralPath $folder -PathType Container) { & "$env:SystemRoot\System32\cmd.exe" /d /c "rmdir /s /q `"$folder`" 2>nul" }
        else { Remove-Item -LiteralPath $folder -Force }
        if (Test-Path -LiteralPath $folder) { throw "Could not delete all of '$folder'. A file in it may be in use." }
    }
    Write-Host '  Deleted.' -ForegroundColor Green
    Write-Host ''
    $true
}

$total = [Diagnostics.Stopwatch]::StartNew()
$failed = $false
try {
    if (-not $BuildId) {
        $BuildId = Get-SourceId '.cargo', 'apps', 'crates', 'launcher', 'pgo', 'shaders', 'third-party' 'Cargo.toml', 'Cargo.lock', 'scripts\toolchain.json'
    }
    $groups = (Get-Content -Raw -LiteralPath (Join-Path $PSScriptRoot 'toolchain.json') | ConvertFrom-Json).groups
    $versions = @{}
    foreach ($group in $groups) { $versions[$group.name] = $group.version }
    $version = [regex]::Match((Get-Content -Raw -LiteralPath "$repo\apps\larp\Cargo.toml"), '(?m)^version = "([^"]+)"').Groups[1].Value
    $kind = if ($PgoGenerate) { 'recording build for the profile' } elseif ($NoPgo) { 'quick build, less optimized' } else { 'optimized build' }
    Write-Host ''
    Write-Host "  OCTUMBRA $version" -ForegroundColor Cyan -NoNewline
    Write-Host "   $kind"
    Write-Log "Octumbra $version, $kind, build $BuildId, only $Only"
    if (([bool]$PgoProfdata + [bool]$NoPgo + [bool]$PgoGenerate) -gt 1) {
        throw 'Use only one of -PgoProfdata, -NoPgo and -PgoGenerate.'
    }
    if ($NoBuild -and -not ($Clean -or $Reset)) { throw 'Use -NoBuild together with -Clean or -Reset.' }
    if ($Clean -or $Reset) {
        Write-Host ''
        if (-not (Clear-Build) -or $NoBuild) { exit 0 }
        $total.Restart()
    }
    $missing = @($groups | Where-Object { -not (Test-Path -LiteralPath "$tools\$($_.name)\$($_.version)\.complete") })
    if ($missing.Count) {
        $size = [math]::Ceiling(($missing | ForEach-Object { $_.files } | Measure-Object -Property size -Sum).Sum / 1MB)
        Write-Host ''
        Write-Host "  This first downloads about $size MB of build tools. The whole build can take half an hour or more."
    }
    Write-Host ''

    Start-Step 'Build tools'
    & (Join-Path $PSScriptRoot 'setup-toolchain.ps1') -Destination $tools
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
    if (-not $PgoGenerate -and -not $PgoProfdata -and -not $NoPgo) { $PgoProfdata = "$repo\pgo\octumbra.profdata" }
    if ($PgoProfdata) { $PgoProfdata = (Resolve-Path -LiteralPath $PgoProfdata).ProviderPath.Replace('\', '/') }

    Stop-Line

    # F: is only a name for .toolchain\drive-f, so embedded registry paths equal the published ones.
    # With F: in use, the folder itself does as well.
    $drive = Join-Path $tools 'drive-f'
    New-Item -ItemType Directory -Force -Path "$drive\DevCaches\Cargo" | Out-Null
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
            OCTUMBRA_BUILD_ID = $BuildId
            CI = 'true'
        }

        if ($Only -ne 'Runtime') {
            Start-Step 'Launcher interface'
            # Writing it again would make Cargo compile the launcher again, even with the same content.
            $made = "$repo\target\launcher\interface.txt"
            $settings = Get-ChildItem -LiteralPath "$repo\launcher" -File -Force | ForEach-Object { "launcher\$($_.Name)" }
            $source = Get-SourceId 'launcher\src', 'launcher\public' (@($settings) + 'scripts\toolchain.json')
            if ((Test-Path -LiteralPath "$repo\launcher\dist\index.html") -and (Test-Path -LiteralPath $made) -and [IO.File]::ReadAllText($made) -eq $source) {
                Stop-Line 'no changes'
            } else {
                Remove-Item -LiteralPath $made -ErrorAction SilentlyContinue
                Invoke-Logged "$node\node.exe" @($pnpm, 'install', '--frozen-lockfile') "$repo\launcher"
                Invoke-Logged "$node\node.exe" @($pnpm, 'run', 'build') "$repo\launcher"
                New-Item -ItemType Directory -Force -Path "$repo\target\launcher" | Out-Null
                [IO.File]::WriteAllText($made, $source)
                Stop-Line
            }
            Set-Env @{ RUSTFLAGS = $null; CARGO_TARGET_DIR = "$repo\target\launcher" }
            Invoke-Cargo 'Launcher program' "$repo\launcher\src-tauri" @('build', '--release', '--locked')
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
                Set-Env @{ OCTUMBRA_PGO_RAW = $raw.Replace('\', '/') }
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
            Invoke-Cargo 'Octumbra' $repo @('build', '--release', '--locked', '-p', 'larp', '--target', 'x86_64-pc-windows-msvc')
        }
    } finally {
        Set-Env $saved.Clone()
        if ($mapped) { & subst F: /D }
    }

    if ($Only -eq 'All') {
        Start-Step 'Copy to dist'
        $out = Join-Path $repo 'dist\octumbra-win64'
        New-Item -ItemType Directory -Force -Path "$out\shader-replace\nvidia-od" | Out-Null
        Copy-Item -LiteralPath "$runtimeTarget\x86_64-pc-windows-msvc\release\$cargoName.exe" -Destination "$out\octumbra.exe"
        Copy-Item -LiteralPath "$repo\target\launcher\release\larp-launcher.exe" -Destination "$out\octumbra-launcher.exe"
        # Retired replacements are compiled but not shipped.
        $retiredSource = Get-Content -Raw -LiteralPath "$repo\crates\larp-gpu\src\retired_shaders.rs"
        $retired = [regex]::Matches($retiredSource, '"([0-9a-f]{16}\.\w+)"') | ForEach-Object { $_.Groups[1].Value }
        Get-ChildItem -LiteralPath "$repo\target\shader-replace" -File |
            Where-Object { $retired -notcontains $_.BaseName } |
            Copy-Item -Destination "$out\shader-replace"
        Copy-Item -Path "$repo\target\shader-replace\nvidia-od\*.dxil" -Destination "$out\shader-replace\nvidia-od"
        Stop-Line
    }

    $folder = switch ($Only) {
        'All' { $out }
        'Launcher' { "$repo\target\launcher\release" }
        'Runtime' { "$runtimeTarget\x86_64-pc-windows-msvc\release" }
    }
    $program = @{ All = 'octumbra-launcher.exe'; Launcher = 'larp-launcher.exe'; Runtime = "$cargoName.exe" }[$Only]
    Write-Host ''
    Write-Host "  Build finished in $(Format-Time $total.Elapsed)" -ForegroundColor Green
    Write-Host ''
    Write-Host "  $(if ($Only -eq 'All') { 'Start  ' } else { 'Program' })  $folder\$program"
    Write-Host "  Log      $($Ui.LogPath)"
    Write-Log "`nFinished $folder (build $BuildId)."
} catch {
    $failed = $true
    Show-Failure $_
} finally {
    $Ui.Log.Dispose()
    $lock.ReleaseMutex()
}
Wait-Key $(if (-not $failed) { $folder })
# build.cmd knows 3 as a failure that was already explained.
if ($failed) { exit 3 }
exit 0

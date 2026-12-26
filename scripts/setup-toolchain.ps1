<#
.SYNOPSIS
Downloads the pinned build tools into .toolchain. scripts/build-local.ps1 runs it first.
.DESCRIPTION
Needs only Windows 10 1803 or newer. It changes nothing outside .toolchain and needs no administrator rights.
toolchain.json lists every download with its SHA-256. A tool that is already there is skipped.
#>
[CmdletBinding()]
param([string]$Destination)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

# An absolute path keeps a tool of the same name in PATH, such as Git's tar, out of the way.
$system = Join-Path $env:SystemRoot 'System32'
$curl = Join-Path $system 'curl.exe'
$tar = Join-Path $system 'tar.exe'
if (-not [Environment]::Is64BitOperatingSystem) { throw 'Building needs 64-bit Windows.' }
foreach ($tool in $curl, $tar) {
    if (-not (Test-Path -LiteralPath $tool)) { throw "Missing '$tool'. Windows 10 1803 or newer is needed." }
}
# Windows PowerShell has no $PSScriptRoot yet in a parameter's default value.
if (-not $Destination) { $Destination = Join-Path $PSScriptRoot '..\.toolchain' }
New-Item -ItemType Directory -Force -Path $Destination | Out-Null
$Destination = (Get-Item -LiteralPath $Destination).FullName
$groups = (Get-Content -Raw -LiteralPath (Join-Path $PSScriptRoot 'toolchain.json') | ConvertFrom-Json).groups
Add-Type -AssemblyName System.IO.Compression.FileSystem

function Invoke-Tool([string]$Path, [string[]]$Arguments) {
    & $Path @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$(Split-Path -Leaf $Path) failed with exit code $LASTEXITCODE." }
}

function Get-Sha256([string]$Path) {
    $stream = [IO.File]::OpenRead($Path)
    $sha = [Security.Cryptography.SHA256]::Create()
    try { [BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-', '').ToLowerInvariant() }
    finally { $sha.Dispose(); $stream.Dispose() }
}

function Test-Download($File, [string]$Path) {
    (Test-Path -LiteralPath $Path) -and (Get-Sha256 $Path) -eq $File.sha256
}

function Receive-Group($Group, [string]$Folder) {
    New-Item -ItemType Directory -Force -Path $Folder | Out-Null
    $missing = @($Group.files | Where-Object { -not (Test-Download $_ (Join-Path $Folder $_.name)) })
    if ($missing.Count) {
        $size = [math]::Ceiling(($missing | Measure-Object -Property size -Sum).Sum / 1MB)
        Write-Host "Downloading $($Group.label) ($size MB)..."
        $config = foreach ($file in $missing) {
            "url = `"$($file.url)`""
            "output = `"$((Join-Path $Folder $file.name).Replace('\', '/'))`""
        }
        $list = Join-Path $Folder 'curl.txt'
        [IO.File]::WriteAllLines($list, [string[]]$config)
        Invoke-Tool $curl @('--fail', '--location', '--silent', '--show-error', '--retry', '8', '--retry-all-errors', '--connect-timeout', '20', '--speed-limit', '10000', '--speed-time', '20', '--parallel', '--parallel-max', '6', '--config', $list)
    }
    foreach ($file in $missing) {
        if (-not (Test-Download $file (Join-Path $Folder $file.name))) { throw "The download '$($file.name)' does not match its checksum." }
    }
}

# Extracts the files whose name in the archive starts with $Prefix, without that prefix.
function Expand-Zip([string]$Path, [string]$Target, [string]$Prefix = '') {
    $root = [IO.Path]::GetFullPath($Target).TrimEnd('\') + '\'
    $zip = [IO.Compression.ZipFile]::OpenRead($Path)
    try {
        foreach ($entry in $zip.Entries) {
            if (-not $entry.Name -or -not $entry.FullName.StartsWith($Prefix)) { continue }
            $file = [IO.Path]::GetFullPath($root + [Uri]::UnescapeDataString($entry.FullName.Substring($Prefix.Length)))
            if (-not $file.StartsWith($root)) { throw "'$Path' has a file outside its folder." }
            [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($file)) | Out-Null
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $file, $true)
        }
    } finally { $zip.Dispose() }
}

$install = @{
    msvc = {
        param($group, $files, $target)
        foreach ($file in $group.files) { Expand-Zip (Join-Path $files $file.name) $target 'Contents/' }
    }
    sdk = {
        param($group, $files, $target)
        foreach ($file in $group.files | Where-Object name -Like '*.msi') {
            # /a only unpacks. It registers nothing in Windows.
            $arguments = '/a "{0}" /qn TARGETDIR="{1}"' -f (Join-Path $files $file.name), $target
            $process = Start-Process -FilePath (Join-Path $system 'msiexec.exe') -ArgumentList $arguments -Wait -PassThru
            if ($process.ExitCode -ne 0) { throw "Unpacking '$($file.name)' failed with exit code $($process.ExitCode)." }
        }
    }
    llvm = {
        param($group, $files, $target)
        $archive = $group.files | Where-Object name -Like 'clang*'
        $zstd = $group.files | Where-Object name -Like 'zstd*'
        Expand-Zip (Join-Path $files $zstd.name) $files
        $exe = Get-ChildItem -LiteralPath $files -Recurse -Filter zstd.exe | Select-Object -First 1
        # Windows 10's tar cannot read zstd, so it is unpacked in two steps.
        $plain = Join-Path $files 'clang.tar'
        Invoke-Tool $exe.FullName @('-d', '-q', '-f', '--long=31', (Join-Path $files $archive.name), '-o', $plain)
        $top = $archive.name -replace '\.tar\.zst$'
        Invoke-Tool $tar @('-xf', $plain, '-C', $target, '--strip-components=1', "$top/bin/clang-cl.exe", "$top/bin/clang.exe", "$top/lib/clang/*/include")
    }
    node = {
        param($group, $files, $target)
        $node = $group.files | Where-Object name -Like 'node*'
        Expand-Zip (Join-Path $files $node.name) $target (($node.name -replace '\.zip$') + '/')
        $pnpm = New-Item -ItemType Directory -Force -Path (Join-Path $target 'pnpm')
        Invoke-Tool $tar @('-xf', (Join-Path $files ($group.files | Where-Object name -Like 'pnpm*').name), '-C', $pnpm.FullName, '--strip-components=1')
    }
    rust = {
        param($group, $files, $target)
        $saved = $env:RUSTUP_HOME, $env:CARGO_HOME, $env:RUSTUP_INIT_SKIP_PATH_CHECK
        try {
            $env:RUSTUP_HOME = Join-Path $target 'rustup'
            $env:CARGO_HOME = Join-Path $target 'cargo'
            $env:RUSTUP_INIT_SKIP_PATH_CHECK = 'yes'
            Invoke-Tool (Join-Path $files $group.files[0].name) @('-y', '-q', '--no-modify-path', '--profile', 'minimal', '--default-host', 'x86_64-pc-windows-msvc', '--default-toolchain', $group.version)
        } finally { $env:RUSTUP_HOME, $env:CARGO_HOME, $env:RUSTUP_INIT_SKIP_PATH_CHECK = $saved }
    }
}

foreach ($group in $groups) {
    $target = Join-Path $Destination "$($group.name)\$($group.version)"
    $done = Join-Path $target '.complete'
    if (Test-Path -LiteralPath $done) { continue }
    $files = Join-Path $Destination "download\$($group.name)"
    Receive-Group $group $files
    Write-Host "Unpacking $($group.label)..."
    if (Test-Path -LiteralPath $target) { Remove-Item -LiteralPath $target -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $target | Out-Null
    & $install[$group.name] $group $files $target
    New-Item -ItemType File -Path $done | Out-Null
    Remove-Item -LiteralPath $files -Recurse -Force
}
$downloads = Join-Path $Destination 'download'
if (Test-Path -LiteralPath $downloads) { Remove-Item -LiteralPath $downloads -Recurse -Force }

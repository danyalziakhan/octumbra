<#
.SYNOPSIS
Brings pgo\octumbra.profdata up to date with new recordings.
.DESCRIPTION
A recording lists every function of the program it was made with, also those that never ran.
Entries of the old profile are kept when their function is still there and unchanged. All others are deleted.
The new counts are added to the kept ones. The recordings are then moved to the folder "merged", so that a second run
does not count them again. That folder only holds those of the last run.
.PARAMETER Raw
The folder with the *.profraw files of one recording build.
.PARAMETER Fresh
Starts over with the recordings alone.
#>
[CmdletBinding()]
param([string]$Raw, [string]$Out, [switch]$Fresh)
$ErrorActionPreference = 'Stop'
$repo = (Get-Item -LiteralPath (Join-Path $PSScriptRoot '..')).FullName
if (-not $Raw) { $Raw = "$repo\.toolchain\pgo\raw" }
if (-not $Out) { $Out = "$repo\pgo\octumbra.profdata" }
$rust = '1.100.1'
$rustHome = "$repo\.toolchain\rust\$rust"
$profdata = "$rustHome\rustup\toolchains\$rust-x86_64-pc-windows-msvc\lib\rustlib\x86_64-pc-windows-msvc\bin\llvm-profdata.exe"
if (-not (Test-Path -LiteralPath $profdata)) {
    Write-Host 'Downloading the tool that merges profiles (once)...'
    $saved = $env:RUSTUP_HOME, $env:CARGO_HOME
    try {
        $env:RUSTUP_HOME = "$rustHome\rustup"
        $env:CARGO_HOME = "$rustHome\cargo"
        & "$rustHome\cargo\bin\rustup.exe" -q component add llvm-tools --toolchain $rust
    } finally { $env:RUSTUP_HOME, $env:CARGO_HOME = $saved }
    if (-not (Test-Path -LiteralPath $profdata)) { throw 'Could not download llvm-tools. Run .\build.cmd first.' }
}
# Those of an earlier recording build name functions that may be gone.
$built = Get-Item -Path "$repo\target\pgo\x86_64-pc-windows-msvc\release\*.exe" -ErrorAction SilentlyContinue |
    Sort-Object LastWriteTime | Select-Object -Last 1 -ExpandProperty LastWriteTime
$files = @(Get-ChildItem -LiteralPath $Raw -Filter *.profraw | Where-Object { -not $built -or $_.LastWriteTime -ge $built } |
    ForEach-Object FullName)
if (-not $files) { throw "No recordings in '$Raw'." }

$temp = Join-Path ([IO.Path]::GetTempPath()) "octumbra-pgo-$PID"
New-Item -ItemType Directory -Path $temp | Out-Null

function Invoke-Merge([string[]]$Arguments) {
    & $profdata merge --failure-mode=any @Arguments
    if ($LASTEXITCODE -ne 0) { throw 'Could not merge the profiles.' }
}

# Each flush adds all counts so far to the end of the file. Only the last complete one is used, or early play counts too much.
function Copy-LastFlush([string]$File, [string]$To) {
    $stream = [IO.File]::OpenRead($File)
    try {
        $size = [int][math]::Min($stream.Length, 64MB)
        $bytes = [byte[]]::new($size)
        $null = $stream.Seek(-$size, 'End')
        $read = 0
        while ($read -lt $size) { $read += $stream.Read($bytes, $read, $size - $read) }
    } finally { $stream.Dispose() }
    $text = [Text.Encoding]::GetEncoding(28591).GetString($bytes)
    $end = $size
    while ($end -gt 0 -and ($start = $text.LastIndexOf("$([char]0x81)rforpl$([char]0xff)", $end - 1, [StringComparison]::Ordinal)) -ge 0) {
        $out = [IO.File]::Create($To)
        try { $out.Write($bytes, $start, $end - $start) } finally { $out.Dispose() }
        & $profdata show $To *> $null
        if ($LASTEXITCODE -eq 0) { return }
        $end = $start
    }
    throw "No complete recording in '$File'."
}

# The entries of a profile as text. Each ends with an empty line and starts with the name, a comment and the hash.
function Read-Entries([string]$File, [scriptblock]$Each) {
    $reader = [IO.StreamReader]::new($File)
    try {
        $entry = [Collections.Generic.List[string]]::new()
        while ($null -ne ($line = $reader.ReadLine())) {
            if ($line) {
                if ($entry.Count -or $line -notmatch '^(:|#)') { $entry.Add($line) }
            } elseif ($entry.Count) {
                & $Each "$($entry[0])|$($entry[2])" $entry
                $entry.Clear()
            }
        }
        if ($entry.Count) { & $Each "$($entry[0])|$($entry[2])" $entry }
    } finally { $reader.Dispose() }
}

try {
    $last = @(foreach ($file in $files) {
        $to = "$temp\$(Split-Path $file -Leaf)"
        Copy-LastFlush $file $to
        $to
    })
    Invoke-Merge (@('-o', "$temp\new.profdata") + $last)
    $inputs = @("$temp\new.profdata")
    if (-not $Fresh -and (Test-Path -LiteralPath $Out)) {
        Invoke-Merge '-text', '-o', "$temp\new.txt", "$temp\new.profdata"
        Invoke-Merge '-text', '-o', "$temp\old.txt", $Out
        $script:known = [Collections.Generic.HashSet[string]]::new()
        Read-Entries "$temp\new.txt" { param($key) $null = $script:known.Add($key) }
        $script:kept = 0
        $script:deleted = 0
        $script:writer = [IO.StreamWriter]::new("$temp\kept.txt", $false, [Text.UTF8Encoding]::new($false))
        try {
            $script:writer.Write(":ir`n")
            Read-Entries "$temp\old.txt" {
                param($key, $entry)
                if ($script:known.Contains($key)) {
                    $script:kept++
                    $script:writer.Write(($entry -join "`n") + "`n`n")
                } else { $script:deleted++ }
            }
        } finally { $script:writer.Dispose() }
        Write-Host "Functions now: $($script:known.Count). Kept from before: $($script:kept). Deleted, changed or gone: $($script:deleted)."
        if ($script:kept) { $inputs += "$temp\kept.txt" }
    }
    Invoke-Merge (@('-o', "$temp\out.profdata") + $inputs)
    Copy-Item -LiteralPath "$temp\out.profdata" -Destination $Out -Force
    & $profdata show $Out
    $merged = Join-Path $Raw 'merged'
    if (Test-Path -LiteralPath $merged) { Remove-Item -LiteralPath $merged -Recurse -Force }
    New-Item -ItemType Directory -Path $merged | Out-Null
    Move-Item -LiteralPath $files -Destination $merged
} finally {
    Remove-Item -LiteralPath $temp -Recurse -Force
}

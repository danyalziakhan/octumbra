<#
.SYNOPSIS
Trains the PGO profile for octumbra.exe with VIrage, or compares two builds on the same routes.
.DESCRIPTION
The legs follow those of upstream, with the same resolutions,
upscaler, preset and frame cap, apart from the routes marked `own`.
Console and graphics options are the player's own, so the runs use
the pipelines already in the cache. A new executable has no startup pipeline list yet, so
LARP_LAZY_PIPELINES loads pipelines on demand.

fast-drive is upstream's own route, flown twice at two speeds. Upstream's two city tracks are not published. Both city legs
fly VIrage's downtown zone instead, one of them at night.

Nothing in the player's installation, settings, saves or cache is written. The runtimes are read
from -Install, the cache is a private copy and VIrage starts a new game in its own folder.
Do not use the PC during a run: the game needs the foreground.
.EXAMPLE
.\scripts\pgo-virage.ps1 -Train
.EXAMPLE
.\scripts\pgo-virage.ps1 -Compare ..\octumbra\octumbra.exe, .\dist\octumbra-win64\octumbra.exe
.PARAMETER Minutes
Hard limit for a whole training run. A route starts only if it is expected to finish in time.
One still running at the limit is stopped, and what it recorded is kept.
.PARAMETER Check
Prepares everything and prints the runs without starting the game.
#>
[CmdletBinding(DefaultParameterSetName = 'Train')]
param(
    [Parameter(ParameterSetName = 'Train')][switch]$Train,
    [Parameter(ParameterSetName = 'Train')][ValidateRange(5, 240)][double]$Minutes = 45,
    [Parameter(ParameterSetName = 'Compare', Mandatory)][ValidateCount(2, 2)][string[]]$Compare,
    [Parameter(ParameterSetName = 'Compare')][ValidateRange(1, 5)][int]$Repeats = 2,
    [string]$Install,
    [string]$Game,
    [string]$SettingsIni,
    [string]$Virage,
    [string]$WorkDir,
    [string]$CacheSeed = "$env:APPDATA\octumbra\cache",
    [switch]$Check
)
$ErrorActionPreference = 'Stop'
$started = Get-Date
$repo = (Get-Item -LiteralPath (Join-Path $PSScriptRoot '..')).FullName
$cargoName = [regex]::Match((Get-Content -Raw -LiteralPath "$repo\apps\larp\Cargo.toml"), '(?ms)^\[\[bin\]\].*?^name = "([^"]+)"').Groups[1].Value
if (-not $cargoName) { throw 'apps\larp\Cargo.toml names no program.' }
$gameRoot = Split-Path $repo
# Windows PowerShell leaves $PSScriptRoot empty in the defaults above.
if (-not $Virage) { $Virage = Join-Path $repo 'virage' }
if (-not $WorkDir) { $WorkDir = Join-Path ([IO.Path]::GetPathRoot($repo)) 'octumbra-work' }
if (-not $Install) { $Install = Join-Path $gameRoot 'octumbra' }
if (-not $Game) { $Game = Join-Path $gameRoot 'game_scarlett_master.exe' }
if (-not $SettingsIni) { $SettingsIni = Join-Path $gameRoot 'data\7952987A\settings.ini' }
$work = Join-Path $repo '.toolchain\pgo'
$raw = Join-Path $work 'raw'
$cache = Join-Path $WorkDir 'cache'
$tracks = Join-Path $work 'tracks'
# The title reads its settings from a folder of this name only.
$settings = Join-Path $work '7952987A'
$mods = Join-Path $work 'mods'
# Cache and results stay outside this checkout. Octumbra refuses a cache inside its source tree,
# and VIrage refuses results below the game's folder.
$results = Join-Path $WorkDir 'virage'

foreach ($path in "$Virage\virage.exe", "$Virage\tools\VIrage-App.exe", $Game, "$Install\D3D12\D3D12Core.dll", "$Install\dlss\nvngx_dlss.dll") {
    if (-not (Test-Path -LiteralPath $path)) { throw "Missing '$path'." }
}
if (-not $Check -and (Get-Process 'octumbra*', 'vodka*', 'larp*', 'virage*' -ErrorAction SilentlyContinue)) {
    throw 'Close the game and the launcher first.'
}

# VIrage's own zones, camera only. The stick tap keeps the game from cutting to its idle camera.
New-Item -ItemType Directory -Force -Path "$tracks\zones", $raw, $settings, $mods | Out-Null
Copy-Item -Path "$Virage\tracks\zones\*.toml" -Destination "$tracks\zones"
$downtown = Get-Content -Raw -LiteralPath "$tracks\zones\vice-city-downtown-1.toml"
$night = ($downtown -replace '(?m)^hour_after_half\s*=.*\r?\n', '') -replace '(?m)^hour\s*=\s*12\s*$', 'hour = 22'
$night = $night -replace '(?m)^speed_mps\s*=\s*5\.0', 'speed_mps = 2.5'
if ($night -notmatch '(?m)^hour = 22' -or $night -notmatch 'speed_mps = 2\.5') { throw 'Unexpected downtown track.' }
Set-Content -LiteralPath "$tracks\zones\city-night.toml" -Value $night -NoNewline
foreach ($zone in 'city-night', 'vice-city-downtown-1', 'fast-drive') {
    Set-Content -LiteralPath "$tracks\leg-$zone.toml" -Value @"
[override]
motion = "camera"
camera_nudge_s = 25

[[include]]
track = "zones/$zone"
"@
}
# One long flight over the other areas, at half their speed, without loading in between.
# The drive is a leg of its own, so only its slower pass is part of this one.
$areas = 'port-gellhorn-road', 'jason-house', 'abismo-key-road', 'atlantic-coast', 'emerald-spring', 'vice-city-downtown-1', 'fast-drive'
$tour = "[override]`nmotion = `"camera`"`ncamera_nudge_s = 25`n"
foreach ($area in $areas) {
    $zone = Get-Content -Raw -LiteralPath "$tracks\zones\$area.toml"
    Set-Content -LiteralPath "$tracks\zones\tour-$area.toml" -Value ($zone -replace '(?m)^speed_mps\s*=\s*5\.0', 'speed_mps = 2.5') -NoNewline
    $tour += "`n[[include]]`ntrack = `"zones/tour-$area`"`n"
    if ($area -eq 'fast-drive') { $tour += "passes = [`"150kmh-day-night`"]`n" }
}
Set-Content -LiteralPath "$tracks\leg-tour.toml" -Value $tour
# A copy of the player's settings, so the runs use the pipelines already in the cache.
Copy-Item -LiteralPath $SettingsIni -Destination "$settings\settings.ini"

# `own` keeps the upscaler, frame generation and frame rate of settings.ini, so that frame generation is trained too.
$legs = @(
    @{ tag = 'city'; track = 'city-night'; resolution = '1280x720'; scale = '0.333333' }
    @{ tag = 'downtown'; track = 'vice-city-downtown-1'; resolution = '1920x1080'; own = $true }
    @{ tag = 'fastdrive'; track = 'fast-drive'; resolution = '1920x1080'; own = $true }
)
$trainOnly = @{ tag = 'tour'; track = 'tour'; resolution = '1920x1080'; own = $true }

# The executable with what it looks for beside itself.
function New-Stage([string]$Name, [string]$Exe, [string]$Shaders) {
    $stage = Join-Path $work "stage-$Name"
    if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
    New-Item -ItemType Directory -Path "$stage\D3D12" -Force | Out-Null
    Copy-Item -LiteralPath $Exe -Destination "$stage\octumbra.exe"
    Copy-Item -LiteralPath "$Install\D3D12\D3D12Core.dll" -Destination "$stage\D3D12"
    if (Test-Path -LiteralPath "$Install\SDL3.dll") { Copy-Item -LiteralPath "$Install\SDL3.dll" -Destination $stage }
    Copy-Item -LiteralPath $Shaders -Destination "$stage\shader-replace" -Recurse
    $stage
}

# A stopped run leaves these, and VIrage then refuses the mods folder. A game that is just ending still holds the DLL.
function Clear-Mods {
    $until = (Get-Date).AddSeconds(30)
    while ($left = 'virage.dll', 'virage-track', 'VIrage', 'virage.ini' | ForEach-Object { "$mods\$_" } | Where-Object { Test-Path -LiteralPath $_ }) {
        Remove-Item -LiteralPath $left -Recurse -Force -ErrorAction SilentlyContinue
        if ((Get-Date) -gt $until) { throw "Cannot empty '$mods'." }
        Start-Sleep -Milliseconds 200
    }
}

function Invoke-Leg([string]$Stage, [hashtable]$Leg, [string]$Runs, [string]$ProfileFile, [datetime]$Deadline = [datetime]::MaxValue) {
    New-Item -ItemType Directory -Force -Path $Runs | Out-Null
    $environment = @{
        LARP_GAME_DIR = Split-Path $Game
        LARP_CACHE_DIR = $cache
        LARP_SHADER_REPLACE = "$Stage\shader-replace"
        LARP_DLSS_PATH = "$Install\dlss"
        LARP_FSR_PATH = "$Install\fsr"
        LARP_XESS_PATH = "$Install\xess"
        LARP_STREAMLINE_DIR = "$Install\streamline"
        LARP_MODS_DIR = $mods
        LARP_MODS_DIR_ONLY = '1'
        LARP_RT = 'hardware'
        LARP_RESOLUTION = $Leg.resolution
        LARP_UPSCALER = 'dlss'
        LARP_UPSCALER_SCALE = $Leg.scale
        LARP_DLSS_PRESET = 'K'
        LARP_FRAME_GENERATION = 'off'
        LARP_XESS_FG = '0'
        LARP_FRAME_RATE = '1000'
        LARP_FRAME_PACING = 'off'
        LARP_NO_TEARING = '1'
        LARP_LAZY_PIPELINES = '1'
        LARP_AUDIO_BUFFER_MS = '150'
        LARP_AUDIO_MMCSS = '1'
    }
    if ($Leg.own) {
        foreach ($name in 'UPSCALER', 'UPSCALER_SCALE', 'DLSS_PRESET', 'FRAME_GENERATION', 'XESS_FG', 'FRAME_RATE', 'FRAME_PACING') {
            $environment.Remove("LARP_$name")
        }
    }
    if ($ProfileFile) { $environment.LLVM_PROFILE_FILE = $ProfileFile }
    $arguments = @(
        '--track', "$tracks\leg-$($Leg.track).toml", '--executable', "$Stage\octumbra.exe", '--game', $Game,
        '--title-settings', $settings, '--runs', $Runs, '--cache', $cache, '--mods-dir', $mods,
        '--env-prefix', 'LARP_', '--startup-timeout', '1800', '--arg=--console', '--arg=series-x'
    )
    # Other programs' load matters for a comparison, not for a training run.
    if ($ProfileFile) { $arguments += '--max-background-cpu', '100', '--max-background-gpu', '100' }
    if ($Check) {
        Write-Host "virage.exe $($arguments -join ' ')"
        return $null
    }
    Clear-Mods
    # The recording build is slow. By default one loading pause over two seconds ends the whole run.
    if ($ProfileFile) { Set-Content -LiteralPath "$mods\virage.ini" -Value "[VIrage]`r`nmax_streaming_pause_ms = 0" -Encoding ASCII }
    $before = Get-Date
    $old = @{}
    # No setting of the player's own may leak into a run.
    foreach ($name in @(Get-ChildItem Env: | Where-Object Name -Match '^(LARP_|LLVM_PROFILE)' | ForEach-Object Name)) {
        $old[$name] = [Environment]::GetEnvironmentVariable($name)
        Remove-Item -LiteralPath "Env:$name"
    }
    try {
        foreach ($name in $environment.Keys) { [Environment]::SetEnvironmentVariable($name, $environment[$name]) }
        Push-Location -LiteralPath $Virage
        $quoted = $arguments | ForEach-Object { '"' + $_ + '"' }
        $process = Start-Process -FilePath "$Virage\virage.exe" -ArgumentList $quoted -NoNewWindow -PassThru
        $null = $process.Handle
        while (-not $process.WaitForExit(1000)) {
            if ((Get-Date) -lt $Deadline) { continue }
            # Not in the middle of a 30-second flush, which would leave half a profile.
            $age = Get-ChildItem -LiteralPath $raw -Filter "$($Leg.tag)-*.profraw" |
                ForEach-Object { ((Get-Date) - $_.LastWriteTime).TotalSeconds } | Sort-Object | Select-Object -First 1
            if ($age -and ($age -lt 3 -or $age -gt 25) -and (Get-Date) -lt $Deadline.AddSeconds(15)) { continue }
            Write-Host "$($Leg.tag): time limit reached, stopping."
            & taskkill.exe /PID $process.Id /T /F | Out-Null
            Get-Process octumbra -ErrorAction SilentlyContinue | Where-Object Path -EQ "$Stage\octumbra.exe" | Stop-Process -Force
            $process.WaitForExit()
        }
        $code = $process.ExitCode
    } finally {
        Pop-Location
        foreach ($name in $environment.Keys) { Remove-Item -LiteralPath "Env:$name" -ErrorAction SilentlyContinue }
        foreach ($name in $old.Keys) { [Environment]::SetEnvironmentVariable($name, $old[$name]) }
        # VIrage logs every 10 seconds of a flight. The log lies in the mods folder until the run has ended.
        $flew = [bool](Get-ChildItem -LiteralPath $mods, $Runs -Filter VIrage.log -Recurse -File |
            Where-Object LastWriteTime -GT $before | Select-String -Pattern 'run_\d+: 10 / ')
        Clear-Mods
    }
    $report = Get-ChildItem -LiteralPath $Runs -Filter run.json -Recurse | Sort-Object LastWriteTime | Select-Object -Last 1
    if (-not $report) { throw "VIrage wrote no report (exit $code)." }
    $result = Get-Content -Raw -LiteralPath $report.FullName | ConvertFrom-Json
    $made = foreach ($folder in 'pipelines\blobs', 'shaders') {
        @([IO.DirectoryInfo]::new("$cache\$folder").GetFiles('*', 'AllDirectories') |
            Where-Object { $_.LastWriteTime -gt $before -and $_.Name -notmatch '^warm' }).Count
    }
    Write-Host "$($Leg.tag): new pipelines compiled $($made[0]), new shaders translated $($made[1])"
    Write-Host "$($Leg.tag): $($result.status) (exit $code) $($result.reason)"
    $result | Add-Member -NotePropertyName flew -NotePropertyValue $flew -PassThru
}

if (-not $Check -and -not (Test-Path -LiteralPath "$cache\.seeded")) {
    Write-Host 'Copying the shader and asset cache (once)...'
    & robocopy $CacheSeed $cache /E /MT:8 /NFL /NDL /NJH /NJS /NP | Out-Null
    if ($LASTEXITCODE -ge 8) { throw 'Could not copy the cache.' }
    New-Item -ItemType File -Path "$cache\.seeded" | Out-Null
}

if ($PSCmdlet.ParameterSetName -eq 'Compare') {
    $stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
    $names = 'A', 'B'
    $stages = foreach ($i in 0, 1) {
        $exe = (Resolve-Path -LiteralPath $Compare[$i]).ProviderPath
        New-Stage "compare-$($names[$i])" $exe (Join-Path (Split-Path $exe) 'shader-replace')
    }
    $rows = foreach ($repeat in 1..$Repeats) {
        # A B, then B A, so warming up favors neither build.
        foreach ($i in $(if ($repeat % 2) { 0, 1 } else { 1, 0 })) {
            foreach ($leg in $legs) {
                $result = Invoke-Leg $stages[$i] $leg "$results\compare\$stamp\$($names[$i])-$repeat-$($leg.tag)"
                foreach ($pass in $result.passes) {
                    [pscustomobject]@{ leg = $leg.tag; build = $names[$i]; repeat = $repeat; status = $result.status; summary = $pass.summary }
                }
            }
        }
    }
    if ($Check) { return }
    ConvertTo-Json -InputObject @($rows) -Depth 8 | Set-Content -LiteralPath "$results\compare\$stamp\summary.json"
    Write-Host "A = $($Compare[0])`nB = $($Compare[1])`nWrote $results\compare\$stamp\summary.json"
    return
}

$exe = "$repo\target\pgo\x86_64-pc-windows-msvc\release\$cargoName.exe"
if (-not (Test-Path -LiteralPath $exe)) { throw 'Build the recording version first: .\scripts\build-local.ps1 -PgoGenerate' }
$stage = New-Stage 'train' $exe "$repo\target\shader-replace"
# play-*.profraw is the same build recorded in normal play. It is merged as well.
if (-not $Check) {
    $built = (Get-Item -LiteralPath $exe).LastWriteTime
    Get-ChildItem -LiteralPath $raw -Filter *.profraw |
        Where-Object { $_.Name -notlike 'play-*' -or $_.LastWriteTime -lt $built } | Remove-Item
}
# A minute is kept for stopping and merging. The most varied route goes first.
$deadline = $started.AddMinutes($Minutes - 1)
$longest = [timespan]::Zero
foreach ($leg in $legs[2], $legs[1], $legs[0], $trainOnly) {
    if (-not $Check -and (Get-Date) + $longest -gt $deadline) {
        Write-Host "$($leg.tag): skipped, not enough time left."
        continue
    }
    $legStarted = Get-Date
    # %p gives one file per process. Each 30-second flush adds all counts so far to its end, and merge-pgo.ps1 uses the last.
    $result = Invoke-Leg $stage $leg "$results\train\$($leg.tag)" "$raw\$($leg.tag)-%p.profraw" $deadline
    if ($Check) { continue }
    $took = (Get-Date) - $legStarted
    if ($took -gt $longest) { $longest = $took }
    Write-Host ('{0}: took {1:N1} minutes' -f $leg.tag, $took.TotalMinutes)
    # A flight cut off by the limit counts too. Anything else recorded only the loading.
    if (-not $result.flew) {
        Write-Host "$($leg.tag): not used, the flight never ran."
        Get-ChildItem -LiteralPath $raw -Filter "$($leg.tag)-*.profraw" | Remove-Item
    }
}
if (-not $Check -and -not (Get-ChildItem -LiteralPath $raw -Filter *.profraw | Where-Object Name -NotLike 'play-*')) { throw 'No route recorded a profile.' }
if ($Check) { return }

& "$PSScriptRoot\merge-pgo.ps1" -Raw $raw
Write-Host "Wrote $repo\pgo\octumbra.profdata. Next: .\build.cmd"

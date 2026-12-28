# What build-local.ps1 and setup-toolchain.ps1 show on screen: one line per step. The full output of
# every tool goes to a log file. Both scripts load this file and keep its state in $Ui.
# This file stays ASCII, because Windows PowerShell reads scripts without a BOM in the system code page.

function New-Ui([string]$LogPath, [int]$Steps, [switch]$Detailed) {
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $LogPath) | Out-Null
    $log = New-Object IO.StreamWriter($LogPath, $false, (New-Object Text.UTF8Encoding($false)))
    $log.AutoFlush = $true
    $width = 0
    try { $width = [Console]::WindowWidth } catch { }
    @{
        Log = $log; LogPath = $LogPath; Steps = $Steps; Step = 0; Detailed = [bool]$Detailed
        # Without a real console, such as in a pipe, only whole lines are written.
        Live = -not $Detailed -and -not [Console]::IsOutputRedirected -and $width -ge 60
        Label = ''; Clock = $null; Open = $false; Listed = $false; Shown = 0; Drawn = $null
        Output = New-Object Collections.Generic.List[string]
    }
}

function Write-Log([string]$Text) { $Ui.Log.WriteLine($Text) }

function Format-Time([timespan]$Time) {
    if ($Time.TotalHours -ge 1) { return '{0}h {1:00}m' -f [math]::Floor($Time.TotalHours), $Time.Minutes }
    if ($Time.TotalMinutes -ge 1) { return '{0}m {1:00}s' -f $Time.Minutes, $Time.Seconds }
    '{0}s' -f $Time.Seconds
}

# Replaces the line the cursor is on. It never wraps, since a wrapped line cannot be replaced.
function Write-Live([string]$Text) {
    $width = 100
    try { $width = [Console]::WindowWidth - 1 } catch { }
    if ($Text.Length -gt $width) { $Text = $Text.Substring(0, $width) }
    Write-Host ("`r" + $Text.PadRight([math]::Min($Ui.Shown, $width))) -NoNewline
    $Ui.Shown = $Text.Length
}

function Start-Line([string]$Label) {
    $Ui.Label = $Label
    $Ui.Clock = [Diagnostics.Stopwatch]::StartNew()
    $Ui.Drawn = $null
    $Ui.Open = $true
    Write-Log "`n=== $($Label.Trim()) ==="
    if ($Ui.Live) { Update-Line } else { Write-Host "$Label..." }
}

# Total 0 means that the amount of work is unknown.
function Update-Line([long]$Done = 0, [long]$Total = 0, [string]$Count, [string]$Note) {
    if (-not $Ui.Live -or -not $Ui.Open) { return }
    if ($null -ne $Ui.Drawn -and $Ui.Clock.ElapsedMilliseconds - $Ui.Drawn -lt 150) { return }
    $Ui.Drawn = $Ui.Clock.ElapsedMilliseconds
    $text = $Ui.Label.PadRight(36)
    if ($Total -gt 0) {
        $full = [int][math]::Floor(16 * [math]::Min($Done, $Total) / $Total)
        $text += ([string][char]0x2588) * $full + ([string][char]0x2591) * (16 - $full) + "  $Count  "
    }
    $text += Format-Time $Ui.Clock.Elapsed
    if ($Note) { $text += "  $Note" }
    Write-Live $text
}

function Stop-Line([string]$Detail, [switch]$Failed) {
    if (-not $Ui.Open) { return }
    $Ui.Open = $false
    $time = Format-Time $Ui.Clock.Elapsed
    if ($Ui.Live) { Write-Live ''; Write-Host "`r" -NoNewline }
    $Ui.Shown = 0
    Write-Host $Ui.Label.PadRight(36) -NoNewline
    $mark = if ($Failed) { 'failed' } elseif ($Ui.Live) { [string][char]0x221A } else { 'done' }
    Write-Host $mark.PadRight(3) -ForegroundColor $(if ($Failed) { 'Red' } else { 'Green' }) -NoNewline
    Write-Host " $($time.PadRight(9)) $Detail".TrimEnd()
    Write-Log "=== $($Ui.Label.Trim()): $(if ($Failed) { 'failed' } else { 'done' }) after $time. $Detail"
}

function Start-Step([string]$Name) {
    $Ui.Step++
    $Ui.Listed = $false
    Start-Line "  [$($Ui.Step)/$($Ui.Steps)] $Name"
}

# Turns the open step into a heading for lines of its own.
function Open-List {
    if ($Ui.Live) { Write-Live $Ui.Label; Write-Host '' }
    $Ui.Shown = 0
    $Ui.Open = $false
    $Ui.Listed = $true
}

function ConvertTo-Argument([string]$Text) {
    if ($Text -and $Text -notmatch '[\s"]') { return $Text }
    '"' + ($Text -replace '(\\*)"', '$1$1\"' -replace '(\\+)$', '$1$1') + '"'
}

# Runs a program, writes its output to the log and keeps the screen up to date.
# $OnLine gets each line in $args[0], also lines that the program itself replaces, such as Cargo's progress.
# $OnTick runs a few times per second.
function Invoke-Logged([string]$Path, [string[]]$Arguments, [string]$Folder, [scriptblock]$OnLine, [scriptblock]$OnTick) {
    $start = New-Object Diagnostics.ProcessStartInfo
    $start.FileName = $Path
    $start.Arguments = ($Arguments | ForEach-Object { ConvertTo-Argument $_ }) -join ' '
    $start.WorkingDirectory = if ($Folder) { $Folder } else { (Get-Location -PSProvider FileSystem).ProviderPath }
    $start.UseShellExecute = $false
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $Ui.Output.Clear()
    Write-Log "> $Path $($start.Arguments)"
    $process = [Diagnostics.Process]::Start($start)
    try {
        $pipes = @(foreach ($stream in $process.StandardOutput.BaseStream, $process.StandardError.BaseStream) {
            @{ Stream = $stream; Bytes = New-Object byte[] 16384; Chars = New-Object char[] 16385
               Decoder = (New-Object Text.UTF8Encoding($false)).GetDecoder(); Rest = ''; Task = $null; Open = $true }
        })
        $quiet = [Diagnostics.Stopwatch]::StartNew()
        while ($true) {
            $waiting = @(foreach ($pipe in $pipes) {
                if (-not $pipe.Open) { continue }
                if (-not $pipe.Task) { $pipe.Task = $pipe.Stream.ReadAsync($pipe.Bytes, 0, $pipe.Bytes.Length) }
                $pipe.Task
            })
            if (-not $waiting.Count) { break }
            [void][Threading.Tasks.Task]::WaitAny([Threading.Tasks.Task[]]$waiting, 100)
            foreach ($pipe in $pipes) {
                if (-not $pipe.Task -or -not $pipe.Task.IsCompleted) { continue }
                $quiet.Restart()
                $read = $pipe.Task.Result
                $pipe.Task = $null
                if ($read) {
                    $length = $pipe.Decoder.GetChars($pipe.Bytes, 0, $read, $pipe.Chars, 0)
                    $pipe.Rest += New-Object string($pipe.Chars, 0, $length)
                } else {
                    $pipe.Open = $false
                    if ($pipe.Rest) { $pipe.Rest += "`n" }
                }
                $lines = $pipe.Rest.Split("`n")
                $pipe.Rest = $lines[-1]
                for ($i = 0; $i -lt $lines.Count - 1; $i++) {
                    # Only the text after the last carriage return stayed visible.
                    $parts = $lines[$i].TrimEnd("`r").Split("`r")
                    if ($OnLine) { foreach ($part in $parts) { & $OnLine $part } }
                    $line = $parts[-1] -replace '\x1b\[[0-9;?]*[A-Za-z]'
                    $Ui.Output.Add($line)
                    Write-Log $line
                    if ($Ui.Detailed) { Write-Host $line }
                }
                $at = $pipe.Rest.LastIndexOf("`r")
                if ($at -gt 0) {
                    if ($OnLine) { & $OnLine $pipe.Rest.Substring(0, $at).Split("`r")[-1] }
                    # Only the last state is needed if a line break follows.
                    $before = $pipe.Rest.LastIndexOf("`r", $at - 1)
                    $pipe.Rest = $pipe.Rest.Substring($before + 1)
                }
            }
            if ($OnTick) { & $OnTick } else { Update-Line }
            # A helper that keeps running, such as the linker's PDB server, can hold the pipes open.
            if ($process.HasExited -and $quiet.ElapsedMilliseconds -gt 3000) { break }
        }
        $process.WaitForExit()
        if ($process.ExitCode -ne 0) { throw "$(Split-Path -Leaf $Path) failed with exit code $($process.ExitCode)." }
    } finally {
        if (-not $process.HasExited) { try { $process.Kill() } catch { } }
        $process.Dispose()
    }
}

# Microsoft's compiler and linker leave these running for a while after a build. They keep their files in use.
function Stop-Helper([string]$Folder) {
    $running = @(Get-Process -Name mspdbsrv, vctip -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -and $_.Path.StartsWith("$Folder\", 'OrdinalIgnoreCase') })
    foreach ($process in $running) {
        Write-Log "Stopping $($process.Path)"
        try { $process.Kill(); [void]$process.WaitForExit(5000) } catch { }
    }
}

# The part of the last program's output that explains why it failed.
function Get-Reason {
    $lines = $Ui.Output.ToArray()
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i] -match '^\s*(error|fatal)\b|: error |ERR_|^curl: ') {
            $last = [math]::Min($i + 19, $lines.Count - 1)
            # Cargo can still report warnings of other parts after this line.
            for ($j = $i; $j -lt $last; $j++) { if ($lines[$j] -match '^error: could not compile') { $last = $j } }
            return $lines[$i..$last]
        }
    }
    $lines | Where-Object { $_.Trim() } | Select-Object -Last 15
}

function Show-Failure([Management.Automation.ErrorRecord]$Record) {
    $message = $Record.Exception.Message
    $failed = $message -match 'failed with exit code'
    $reason = @(if ($failed) { Get-Reason })
    $step = if ($Ui.Label) { " at: $($Ui.Label.Trim())" }
    Stop-Line -Failed
    Write-Log "`n$message`n$($Record.ScriptStackTrace)"
    $hint = switch -Regex ((@($message) + $reason) -join "`n") {
        'os error 112|not enough space|No space left' { 'The drive is full. Free some space first.'; break }
        '(?m)^curl: |Could not resolve|os error 1005\d|os error 1006\d|os error 11001|ENOTFOUND|ETIMEDOUT|ECONNRESET|spurious network' {
            'The download did not work. Check your internet connection.'; break }
        'used by another process|os error 32\b|Access is denied|Access to the path' {
            'A file is in use. Close Octumbra, its launcher and other build windows.'; break }
    }
    Write-Host ''
    Write-Host "  The build stopped$step" -ForegroundColor Red
    Write-Host ''
    Write-Host "  $message"
    foreach ($line in $reason) { Write-Host "    $line" }
    Write-Host ''
    if ($hint) { Write-Host "  $hint" -ForegroundColor Yellow }
    # Before the first step, only the options can be wrong.
    if ($step) { Write-Host '  Run build.cmd again to continue. Finished parts are kept.' }
    else { Write-Host '  build.cmd -Help lists all options.' }
    Write-Host "  Log      $($Ui.LogPath)"
}

# Shows choices such as "[Y] Yes" with the key in color. $Choices alternates keys and texts.
function Write-Choice([string[]]$Choices) {
    for ($i = 0; $i -lt $Choices.Count; $i += 2) {
        Write-Host "  [$($Choices[$i])]" -ForegroundColor Yellow -NoNewline
        Write-Host " $($Choices[$i + 1]) " -NoNewline
    }
}

# Keys pressed before the question do not count.
function Clear-Key { while ([Console]::KeyAvailable) { [void][Console]::ReadKey($true) } }
function Read-Key { [Console]::ReadKey($true).Key }

# build.cmd asks for this, so a window opened by a double-click stays open.
function Wait-Key([string]$Folder) {
    if ($env:OCTUMBRA_MENU -ne '1' -or [Console]::IsInputRedirected -or [Console]::IsOutputRedirected) { return }
    Write-Host ''
    Write-Choice (@(if ($Folder) { 'O', 'Open folder' }) + 'L', 'Open log', 'Enter', 'Close')
    Write-Host ''
    Clear-Key
    while ($true) {
        switch (Read-Key) {
            'O' { if ($Folder) { Start-Process explorer.exe -ArgumentList "`"$Folder`"" } }
            'L' { Start-Process notepad.exe -ArgumentList "`"$($Ui.LogPath)`"" }
            { $_ -in 'Enter', 'Escape' } { return }
        }
    }
}

<#
.SYNOPSIS
Packs dist\octumbra-win64 into dist\octumbra-win64.zip and writes dist\SHA256SUMS.txt beside it.
.DESCRIPTION
Only the two programs, the compiled shaders, the documents and the license texts go in. DLSS and the other runtimes stay
out, as the launcher downloads them. It stops when a program still names a folder of this PC.
#>
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$repo = (Get-Item -LiteralPath (Join-Path $PSScriptRoot '..')).FullName
$build = Join-Path $repo 'dist\octumbra-win64'
$zip = Join-Path $repo 'dist\octumbra-win64.zip'

$files = [ordered]@{}
foreach ($name in 'octumbra-launcher.exe', 'octumbra.exe') { $files[$name] = "$build\$name" }
foreach ($name in 'README.md', 'CHANGELOG.md', 'LICENSE') { $files[$name] = "$repo\$name" }
$files['licenses/Outfit-OFL.txt'] = "$repo\launcher\src\fonts\OFL.txt"
$files['licenses/D3D12MA-LICENSE.txt'] = "$repo\crates\larp-gpu\d3d12ma\LICENSE.txt"
$files['licenses/D3D12MA-NOTICES.txt'] = "$repo\crates\larp-gpu\d3d12ma\NOTICES.txt"
$files['licenses/NIS-LICENSE.txt'] = "$repo\crates\larp-gpu\src\nis\LICENSE.txt"
$files['licenses/Ultrawide-CREDITS.txt'] = "$repo\crates\larp-ultrawide\CREDITS.txt"
$files['licenses/libdeflate-COPYING.txt'] = "$repo\third-party\libdeflate-1.27\COPYING"
$files['licenses/opus-COPYING.txt'] = "$repo\third-party\opus-1.5.2\COPYING"
$files['licenses/fast-bcpack-LICENSE.txt'] = "$repo\third-party\fast-bcpack-0.2.1\LICENSE-MIT"
$files['licenses/fast-bcpack-NOTICES.txt'] = "$repo\third-party\fast-bcpack-0.2.1\THIRD_PARTY_NOTICES.md"
$shaders = Get-ChildItem -LiteralPath "$build\shader-replace" -File -Recurse | Sort-Object FullName
if (-not $shaders) { throw 'dist holds no shaders. Run .\build.cmd first.' }
foreach ($file in $shaders) {
    if ($file.Extension -notin '.dxil', '.interface', '.views', '.srvs', '.tsrvs', '.tuavs', '.cbvs') { throw "Unexpected file '$($file.FullName)'." }
    $files[$file.FullName.Substring($build.Length + 1).Replace('\', '/')] = $file.FullName
}
foreach ($path in $files.Values) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Missing '$path'." }
}

# Latin-1 keeps every byte, so plain text in a program can be searched.
$latin = [Text.Encoding]::GetEncoding(28591)
$private = @($repo, (Split-Path $repo), $env:USERPROFILE, "\$env:USERNAME\") | ForEach-Object { $_; $_.Replace('\', '/') }
foreach ($name in 'octumbra-launcher.exe', 'octumbra.exe') {
    $text = $latin.GetString([IO.File]::ReadAllBytes($files[$name]))
    $wide = $text.Replace("`0", '')
    foreach ($part in $private) {
        if ($text.IndexOf($part, [StringComparison]::OrdinalIgnoreCase) -ge 0 -or
            $wide.IndexOf($part, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
            throw "'$name' names a folder of this PC: '$part'."
        }
    }
}

if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip }
$archive = [IO.Compression.ZipFile]::Open($zip, [IO.Compression.ZipArchiveMode]::Create)
try {
    foreach ($entry in $files.GetEnumerator()) {
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $entry.Value, $entry.Key, 'Optimal')
    }
} finally { $archive.Dispose() }

# Read everything back before the checksum is written.
$archive = [IO.Compression.ZipFile]::OpenRead($zip)
$sha = [Security.Cryptography.SHA256]::Create()
try {
    if ($archive.Entries.Count -ne $files.Count) { throw 'The zip holds another number of files.' }
    foreach ($entry in $archive.Entries) {
        $stream = $entry.Open()
        try { $packed = [BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-', '') } finally { $stream.Dispose() }
        if ($packed -ne (Get-FileHash -LiteralPath $files[$entry.FullName] -Algorithm SHA256).Hash) { throw "'$($entry.FullName)' differs." }
    }
} finally { $archive.Dispose(); $sha.Dispose() }

$hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
[IO.File]::WriteAllText("$repo\dist\SHA256SUMS.txt", "$hash  octumbra-win64.zip`n")
Write-Host ("Wrote {0} ({1:N1} MB, {2} files) and SHA256SUMS.txt." -f $zip, ((Get-Item -LiteralPath $zip).Length / 1MB), $files.Count)
Write-Host $hash

# Compiles shaders/forms/*.hlsl beside their sources, with the options of apps/larp/build.rs.
# Prints the digest of each bundled file a form stands for (FORMS, BOUNCED_LIGHT and SECOND_LOOK in crates/larp-gpu/src/shader_replace.rs).
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$dxc = $env:DXC
if (-not $dxc) {
    & "$PSScriptRoot\setup-toolchain.ps1"
    $dxc = (Get-Item "$PSScriptRoot\..\.toolchain\sdk\*\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe").FullName
}
$flags = '-nologo', '-T', 'cs_6_6', '-E', 'main', '-HV', '2021', '-O3', '-Qstrip_reflect'
foreach ($form in Get-ChildItem "$root\shaders\forms\*.hlsl") {
    $to = [IO.Path]::ChangeExtension($form.FullName, 'dxil')
    & $dxc @flags $form.FullName -Fo $to
    if ($LASTEXITCODE) { throw "$($form.Name) did not compile" }
    $base = Join-Path ([IO.Path]::GetTempPath()) "$($form.BaseName).base.dxil"
    & $dxc @flags "$root\shaders\replace\$($form.Name -replace '\.(raw|look)\.', '.')" -Fo $base
    if ($LASTEXITCODE) { throw "The bundled $($form.Name) did not compile" }
    $digest = [BitConverter]::ToString([IO.File]::ReadAllBytes($base)[4..19]).Replace("-", "").ToLower()
    Remove-Item $base
    "$($form.BaseName): $((Get-Item $to).Length) bytes, stands for $digest"
}

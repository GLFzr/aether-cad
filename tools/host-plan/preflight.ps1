# PowerShell 5.1+ (x64). Probe only. No CAD process, registration or installation.
param([switch]$CompileProbe)
$ErrorActionPreference='Stop'
if (-not [Environment]::Is64BitProcess) {throw "Use 64-bit PowerShell"}
function Find-CadHost([string]$id) {
    $cls = [Microsoft.Win32.Registry]::ClassesRoot.OpenSubKey("$id\CLSID")
    if (-not $cls) {return @{state="unregistered"}}
    $server = [Microsoft.Win32.Registry]::ClassesRoot.OpenSubKey("CLSID\$($cls.GetValue(''))\LocalServer32")
    if (-not $server) {return @{state="server_missing"}}
    $path = ([string]$server.GetValue('') -replace '(?i)^"?(.+?\.exe)"?(?:\s.*)?$','$1')
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {return @{state="stale_registration"}}
    $file=Get-Item -LiteralPath $path
    return @{state="file_present"; version=$file.VersionInfo.FileVersion; dir=$file.DirectoryName}
}
$data=[ordered]@{host_started=$false; runtime_tested=$false}
foreach($id in @("SldWorks.Application.30","SldWorks.Application.33","CATIA.Application")) {
    $h=Find-CadHost $id
    if ($id -eq "SldWorks.Application.30") {$sw=$h.dir}
    if ($id -eq "CATIA.Application" -and $h.dir) {
        $level=Join-Path $h.dir '..\..\LevelSPK.txt'
        if (Test-Path -LiteralPath $level) {$h['level']=(Get-Content -LiteralPath $level -TotalCount 1)}
    }
    $h.Remove('dir')
    $data[$id]=$h
}
$pia=@()
if ($sw) {
    foreach ($name in @("sldworks","swconst","swpublished")) {
        $lib=Join-Path $sw "api\redist\SolidWorks.Interop.$name.dll"
        if (Test-Path -LiteralPath $lib) {
            $data["pia_$name"]=[Reflection.AssemblyName]::GetAssemblyName($lib).Version.ToString()
            $pia+="/reference:$lib"
        }
    }
}
$pf=[Environment]::GetFolderPath('ProgramFilesX86')
$vs=Join-Path $pf 'Microsoft Visual Studio\Installer\vswhere.exe'
$compiler=$null
if (Test-Path -LiteralPath $vs) {
    $compiler=& $vs -latest -products '*' -find 'MSBuild\**\Bin\Roslyn\csc.exe' | Select-Object -First 1
    $data['msbuild_found']=[bool](& $vs -latest -products '*' -find 'MSBuild\**\Bin\MSBuild.exe' | Select-Object -First 1)
}
$data['roslyn_found']=[bool]$compiler
$data['net48_default_reference_path']=Test-Path -LiteralPath (Join-Path $pf 'Reference Assemblies\Microsoft\Framework\.NETFramework\v4.8\mscorlib.dll')
$data['dotnet_sdks']=@()
if (Get-Command dotnet -ErrorAction SilentlyContinue) {
    $data['dotnet_sdks']=@(& dotnet --list-sdks | ForEach-Object {($_ -split ' ')[0]})
}
$data['pia_compile']='not_requested'
if ($CompileProbe) {
    $data['pia_compile']='missing_dependency'
    if ($compiler -and $pia.Count -eq 3) {
        $dest=Join-Path ([IO.Path]::GetTempPath()) ("aether-reference-"+[guid]::NewGuid().ToString('N')+".dll")
        try {
            $output=& $compiler /nologo /target:library /platform:x64 /warnaserror "/out:$dest" @pia (Join-Path $PSScriptRoot 'InteropProbe.cs')
            if ($LASTEXITCODE -ne 0) {throw ($output -join [Environment]::NewLine)}
            $data['pia_compile']='pass_compile_only'
        } finally {
            if (Test-Path -LiteralPath $dest -PathType Leaf) {Remove-Item -LiteralPath $dest}
        }
    }
}
$data | ConvertTo-Json -Depth 4

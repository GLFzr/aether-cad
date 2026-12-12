# AETHER-CAD per-user installer (no admin rights, no registry service, no network).
#
# Installs the release tree beside this script into
#   %LOCALAPPDATA%\AetherCAD\<version>\
# adds a Start Menu shortcut and (optionally) that folder to the *user* PATH so `aether` works.
#
# Usage:
#   pwsh -File install.ps1                       # install + Start Menu shortcut
#   pwsh -File install.ps1 -NoPath               # do not touch PATH
#   pwsh -File install.ps1 -TargetDir D:\Apps\AetherCAD   # install somewhere else
#   pwsh -File install.ps1 -Uninstall            # same as running uninstall.ps1
param(
    [switch]$NoPath,
    [switch]$Uninstall,
    [string]$TargetDir
)
$ErrorActionPreference = "Stop"
$here = (Resolve-Path -LiteralPath (Split-Path -Parent $MyInvocation.MyCommand.Path)).Path

if ($Uninstall) {
    & (Join-Path $here "uninstall.ps1")
    exit $LASTEXITCODE
}

$versionFile = Join-Path $here "VERSION"
$version = if (Test-Path $versionFile) { (Get-Content $versionFile -Raw).Trim() } else { "0.0.0" }
$target = if ($TargetDir) { $TargetDir } else { Join-Path $env:LOCALAPPDATA "AetherCAD\$version" }
$target = [System.IO.Path]::GetFullPath($target)

# A destination inside the extracted release folder would copy the release into itself (the copy
# would then contain a copy, and so on). Refuse instead of walking into that recursion.
$hereNorm = $here.TrimEnd('\') + '\'
if ($target.StartsWith($hereNorm, [StringComparison]::OrdinalIgnoreCase)) {
    throw "install target '$target' is inside the release folder '$here'; pass -TargetDir with a path outside it"
}
if (-not (Test-Path (Join-Path $here "aether-app.exe"))) {
    throw "aether-app.exe is missing next to install.ps1; extract the release archive first"
}

Write-Host "== AETHER-CAD $version per-user install =="
New-Item -ItemType Directory -Path $target -Force | Out-Null

# Copy an explicit list (never `*`): a wildcard copy is what makes a self-referential target recurse.
$files = @(
    "aether-app.exe", "aether.exe", "aether-workbench.bat",
    "README.md", "LICENSE", "CLI.md", "VERSION"
)
foreach ($name in $files) {
    $source = Join-Path $here $name
    if (Test-Path $source) {
        Copy-Item -LiteralPath $source -Destination (Join-Path $target $name) -Force
    }
}
"install.ps1", "uninstall.ps1" | ForEach-Object {
    Copy-Item -LiteralPath (Join-Path $here $_) -Destination (Join-Path $target $_) -Force
}
Write-Host "  installed to : $target"

$shell = New-Object -ComObject WScript.Shell
$shortcutDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
if (-not (Test-Path $shortcutDir)) { New-Item -ItemType Directory -Path $shortcutDir -Force | Out-Null }
$shortcut = Join-Path $shortcutDir "AETHER-CAD Workbench.lnk"
$link = $shell.CreateShortcut($shortcut)
$link.TargetPath = Join-Path $target "aether-workbench.bat"
$link.WorkingDirectory = $target
$link.Description = "AETHER-CAD Workbench ($version)"
$link.Save()
Write-Host "  shortcut     : $shortcut"

if (-not $NoPath) {
    $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
    $entries = @()
    if ($userPath) { $entries = $userPath -split ";" | Where-Object { $_ } }
    if ($entries -notcontains $target) {
        [Environment]::SetEnvironmentVariable("Path", ((@($entries) + $target) -join ";"), "User")
        Write-Host "  PATH         : added $target (open a new terminal to pick it up)"
    } else {
        Write-Host "  PATH         : already contains $target"
    }
}

Write-Host ""
Write-Host "Try it:"
Write-Host "  `"$target\aether-app.exe`" help --json"
Write-Host "  `"$target\aether-workbench.bat`"        (opens the GUI on http://127.0.0.1:7878/)"
Write-Host "Uninstall: pwsh -File `"$target\uninstall.ps1`""

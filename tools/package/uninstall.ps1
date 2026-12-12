# AETHER-CAD per-user uninstaller.
#
# Removes the installed copy, the Start Menu shortcut, and the PATH entry the installer added.
# It never touches anything outside those places.
#
# Usage:
#   pwsh -File uninstall.ps1                     # remove %LOCALAPPDATA%\AetherCAD\* + shortcut + PATH entry
#   pwsh -File uninstall.ps1 -TargetDir D:\Apps\AetherCAD   # remove a custom install location
#   pwsh -File uninstall.ps1 -KeepFiles          # only remove shortcut + PATH entry
param(
    [switch]$KeepFiles,
    [string]$TargetDir
)
$ErrorActionPreference = "Stop"
$shortcut = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\AETHER-CAD Workbench.lnk"

Write-Host "== AETHER-CAD uninstall =="

$targets = @()
if ($TargetDir) {
    $targets = @([System.IO.Path]::GetFullPath($TargetDir))
} else {
    $root = Join-Path $env:LOCALAPPDATA "AetherCAD"
    if (Test-Path $root) { $targets = @($root) }
}

if (Test-Path $shortcut) {
    Remove-Item -LiteralPath $shortcut -Force
    Write-Host "  shortcut removed"
}

foreach ($dir in $targets) {
    if ($KeepFiles) {
        Write-Host "  files kept ( -KeepFiles ): $dir"
        continue
    }
    if (Test-Path $dir) {
        Remove-Item -LiteralPath $dir -Recurse -Force
        Write-Host "  files removed: $dir"
    }
}

$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ($userPath) {
    $entries = $userPath -split ";" | Where-Object { $_ }
    $kept = $entries | Where-Object {
        $entry = $_
        -not ($targets | Where-Object { $entry -like "$_*" })
    }
    if ($kept.Count -ne $entries.Count) {
        [Environment]::SetEnvironmentVariable("Path", ($kept -join ";"), "User")
        Write-Host "  PATH entry removed (open a new terminal to pick it up)"
    }
}

Write-Host "Done. Nothing outside the install folder, the Start Menu shortcut and the user PATH was touched."

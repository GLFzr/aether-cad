# AETHER-CAD · W9 real-pointer click helper
# Moves the OS cursor and injects a physical left click at physical screen
# coordinates, optionally bringing a window to the foreground first.
#
#   pwsh -NoProfile -File tools/ui_audit/os_click.ps1 -X 2362 -Y 63
#   pwsh -NoProfile -File tools/ui_audit/os_click.ps1 -X .. -Y .. -TitleMatch 'AETHER-CAD'
#
# Prints a single JSON line describing what happened (foreground window, cursor pos).
param(
  [Parameter(Mandatory = $true)][int]$X,
  [Parameter(Mandatory = $true)][int]$Y,
  [string]$TitleMatch = 'AETHER-CAD',
  [int]$HoldMs = 60,
  [switch]$MoveOnly,
  [switch]$Maximize,
  [switch]$MeasureOnly,
  [switch]$NoFocus
)

$ErrorActionPreference = 'Stop'

$sig = @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public class OsClick {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
  [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
  [DllImport("user32.dll")] public static extern int GetWindowTextLength(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int max);
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int n);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
}
'@
if (-not ('OsClick' -as [type])) { Add-Type -TypeDefinition $sig }
[OsClick]::SetProcessDPIAware() | Out-Null

function Get-Title([IntPtr]$h) {
  if ($h -eq [IntPtr]::Zero) { return '' }
  $len = [OsClick]::GetWindowTextLength($h)
  if ($len -le 0) { return '' }
  $sb = New-Object System.Text.StringBuilder ($len + 2)
  [void][OsClick]::GetWindowText($h, $sb, $sb.Capacity)
  return $sb.ToString()
}

$fgBefore = [OsClick]::GetForegroundWindow()
$target = [IntPtr]::Zero
if ($TitleMatch) {
  $p = Get-Process chrome -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle -like "*$TitleMatch*" } | Select-Object -First 1
  if ($p) {
    $target = $p.MainWindowHandle
    if ($Maximize) { [void][OsClick]::ShowWindow($target, 3) }   # SW_MAXIMIZE (only on request)
    if (-not $NoFocus) {
      [void][OsClick]::BringWindowToTop($target)
      [void][OsClick]::SetForegroundWindow($target)
    }
  }
}
Start-Sleep -Milliseconds 250

$winRect = New-Object OsClick+RECT
$hasRect = $false
if ($target -ne [IntPtr]::Zero) { $hasRect = [OsClick]::GetWindowRect($target, [ref]$winRect) }

if ($MeasureOnly) {
  $pt0 = New-Object OsClick+POINT
  [void][OsClick]::GetCursorPos([ref]$pt0)
  [ordered]@{
    mode = 'measure'
    screen = @{ w = [OsClick]::GetSystemMetrics(0); h = [OsClick]::GetSystemMetrics(1) }
    window = $(if ($hasRect) { @{ x = $winRect.Left; y = $winRect.Top; w = ($winRect.Right - $winRect.Left); h = ($winRect.Bottom - $winRect.Top) } } else { $null })
    cursor = @{ x = $pt0.X; y = $pt0.Y }
    foreground = (Get-Title ([OsClick]::GetForegroundWindow()))
    targetTitle = (Get-Title $target)
    targetFound = ($target -ne [IntPtr]::Zero)
  } | ConvertTo-Json -Compress
  exit 0
}

$moved = [OsClick]::SetCursorPos($X, $Y)
Start-Sleep -Milliseconds 120
if (-not $MoveOnly) {
  [OsClick]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)   # LEFTDOWN
  Start-Sleep -Milliseconds $HoldMs
  [OsClick]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)   # LEFTUP
}
Start-Sleep -Milliseconds 120

$fgAfter = [OsClick]::GetForegroundWindow()
$pt = New-Object OsClick+POINT
[void][OsClick]::GetCursorPos([ref]$pt)

[ordered]@{
  requested     = @{ x = $X; y = $Y }
  moved         = $moved
  cursor        = @{ x = $pt.X; y = $pt.Y }
  screen        = @{ w = [OsClick]::GetSystemMetrics(0); h = [OsClick]::GetSystemMetrics(1) }
  foregroundBefore = (Get-Title $fgBefore)
  foregroundAfter  = (Get-Title $fgAfter)
  targetTitle      = (Get-Title $target)
  targetFound      = ($target -ne [IntPtr]::Zero)
  moveOnly         = [bool]$MoveOnly
} | ConvertTo-Json -Compress

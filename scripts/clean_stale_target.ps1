# 清理 target/ 下历史多代理波次遗留的 CARGO_TARGET_DIR。
#
# 背景：并行 sub-agent 的门禁波次各自用了一个独立 CARGO_TARGET_DIR（target/WP-K9、
# target/t3b-gates …），每个还有几十 GB 的依赖产物。这些目录只服务于已经合并的历史
# 分支，合计曾占到 460+ GB。保留 debug / release / occt-prebuilt 即可正常工作。
#
# 用法：
#   pwsh -File scripts/clean_stale_target.ps1 -DryRun   # 只列出将删除的条目
#   pwsh -File scripts/clean_stale_target.ps1           # 真正删除
param([switch]$DryRun)

$ErrorActionPreference = 'Continue'
$target = Join-Path (Split-Path -Parent $PSScriptRoot) 'target'
# 唯一必须保留的：日常构建缓存、release 产物、OCCT 预编译包（NURBS 桥依赖它）。
$keep = @('debug', 'release', 'occt-prebuilt', 'package', 'doc', 'tmp')

if (-not (Test-Path -LiteralPath $target)) {
  Write-Output "no target directory at $target"
  exit 0
}

$removed = 0
$failed = 0
Get-ChildItem -LiteralPath $target -Force |
  Where-Object { $keep -notcontains $_.Name -and $_.Name -ne 'debug-incremental-marker' } |
  ForEach-Object {
    $name = $_.Name
    if ($DryRun) {
      Write-Output ("WOULD REMOVE " + $name)
      $script:removed++
      return
    }
    try {
      Remove-Item -LiteralPath $_.FullName -Recurse -Force -ErrorAction Stop
      $script:removed++
      Write-Output ("OK   " + $name)
    } catch {
      $script:failed++
      Write-Output ("FAIL " + $name + " :: " + $_.Exception.Message)
    }
  }

# Incremental cache: never shared across waves, always safe to drop.
$inc = Join-Path $target 'debug\incremental'
if (Test-Path -LiteralPath $inc) {
  if ($DryRun) {
    Write-Output 'WOULD REMOVE debug/incremental'
  } else {
    try {
      Remove-Item -LiteralPath $inc -Recurse -Force -ErrorAction Stop
      Write-Output 'OK   debug/incremental'
    } catch {
      Write-Output ('FAIL debug/incremental :: ' + $_.Exception.Message)
    }
  }
}

Write-Output ("DONE removed=" + $removed + " failed=" + $failed)
$d = Get-PSDrive G -ErrorAction SilentlyContinue
if ($d) { Write-Output ("FREE_GB=" + [math]::Round($d.Free / 1GB, 2)) }

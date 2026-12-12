# AETHER-CAD v0.1.0 release builder (Windows).
#
# What it produces (all inside -OutDir, default `dist`):
#   aether-cad-<version>-win64/             the portable tree
#     aether-app.exe                        the product binary (embedded Workbench UI)
#     aether.exe                            same bytes, so `aether eval …` works
#     aether-workbench.bat                  double-click launcher (serve 7878 + chromeless window)
#     install.ps1 / uninstall.ps1           per-user install / removal
#     README.md  LICENSE  VERSION  CLI.md   the documents a user needs offline
#   aether-cad-<version>-win64.zip          the portable archive
#   SHA256SUMS.txt                          digests of the archive and of every shipped file
#
# Signing: Authenticode is *wired but off* — pass -SignPfx <path> (and optionally
# -SignPassword / -TimestampUrl) and the script signs aether-app.exe before hashing, using signtool
# from the Windows SDK. Without a certificate it prints an explicit warning and the archive ships
# unsigned; it never pretends to be signed.
#
# Usage:
#   pwsh -File tools/package/make_release.ps1                  # build + package
#   pwsh -File tools/package/make_release.ps1 -SkipBuild       # package an existing release exe
#   pwsh -File tools/package/make_release.ps1 -SignPfx cert.pfx -SignPassword (Read-Host -AsSecureString)
param(
    [string]$Version,
    [string]$OutDir = "dist",
    [switch]$SkipBuild,
    [string]$SignPfx,
    [securestring]$SignPassword,
    [string]$TimestampUrl = "http://timestamp.digicert.com"
)

$ErrorActionPreference = "Stop"
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
Set-Location $repo

if (-not $Version) {
    $Version = (Select-String -Path "Cargo.toml" -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value
}
$dist = Join-Path $repo $OutDir
$stage = Join-Path $dist "aether-cad-$Version-win64"
$exe = Join-Path $repo "target\release\aether-app.exe"

Write-Host "== AETHER-CAD release $Version =="

if (-not $SkipBuild) {
    Write-Host "-- cargo build --release -p aether-app (needs OCCT_ROOT for the NURBS bridge)"
    if (-not $env:OCCT_ROOT) {
        $default = Join-Path $repo "target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD"
        if (Test-Path $default) { $env:OCCT_ROOT = $default } else {
            throw "OCCT_ROOT is not set and $default does not exist; the NURBS bridge would be dropped silently."
        }
    }
    & cargo build --release -p aether-app
    if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed ($LASTEXITCODE)" }
}
if (-not (Test-Path $exe)) { throw "missing $exe (run without -SkipBuild)" }

if ($SignPfx) {
    $signtool = (Get-Command signtool.exe -ErrorAction SilentlyContinue)
    if (-not $signtool) { throw "-SignPfx was given but signtool.exe is not on PATH (install the Windows SDK signing tools)" }
    Write-Host "-- signing $exe with $SignPfx"
    $signArgs = @("sign", "/fd", "SHA256", "/td", "SHA256", "/tr", $TimestampUrl, "/f", $SignPfx)
    if ($SignPassword) {
        $plain = [Runtime.InteropServices.Marshal]::PtrToStringAuto(
            [Runtime.InteropServices.Marshal]::SecureStringToBSTR($SignPassword))
        $signArgs += @("/p", $plain)
    }
    $signArgs += $exe
    & $signtool.Source @signArgs
    if ($LASTEXITCODE -ne 0) { throw "signtool failed ($LASTEXITCODE)" }
} else {
    Write-Warning "no -SignPfx given: the shipped exe is UNSIGNED (SmartScreen will warn). The hook is wired; pass a certificate to turn it on."
}

if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Path $stage | Out-Null

$files = @(
    @{ From = $exe;                        To = "aether-app.exe" },
    @{ From = $exe;                        To = "aether.exe" },
    @{ From = "tools\package\launcher.bat"; To = "aether-workbench.bat" },
    @{ From = "tools\package\install.ps1";  To = "install.ps1" },
    @{ From = "tools\package\uninstall.ps1";To = "uninstall.ps1" },
    @{ From = "README.md";                  To = "README.md" },
    @{ From = "LICENSE";                    To = "LICENSE" },
    @{ From = "docs\CLI.md";                To = "CLI.md" }
)
foreach ($f in $files) {
    if (-not (Test-Path $f.From)) { throw "missing release input: $($f.From)" }
    Copy-Item -LiteralPath $f.From -Destination (Join-Path $stage $f.To) -Force
}
Set-Content -LiteralPath (Join-Path $stage "VERSION") -Value $Version -Encoding ASCII

$archive = Join-Path $dist "aether-cad-$Version-win64.zip"
if (Test-Path $archive) { Remove-Item -Force $archive }
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $archive -CompressionLevel Optimal

$lines = @()
$lines += ("{0}  {1}" -f (Get-FileHash -Algorithm SHA256 -LiteralPath $archive).Hash.ToLower(),
                            (Split-Path -Leaf $archive))
Get-ChildItem -LiteralPath $stage -File | Sort-Object Name | ForEach-Object {
    $lines += ("{0}  {1}" -f (Get-FileHash -Algorithm SHA256 -LiteralPath $_.FullName).Hash.ToLower(), $_.Name)
}
$sums = Join-Path $dist "SHA256SUMS.txt"
Set-Content -LiteralPath $sums -Value ($lines -join "`n") -Encoding ASCII

$size = [math]::Round((Get-Item $archive).Length / 1MB, 2)
Write-Host "== done =="
Write-Host "  archive : $archive ($size MB)"
Write-Host "  tree    : $stage"
Write-Host "  digests : $sums"
if (-not $SignPfx) { Write-Host "  signing : NOT SIGNED (see the warning above)" }

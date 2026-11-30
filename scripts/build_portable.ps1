param(
    [string]$OutDir = "$PSScriptRoot\..\dist"
)

$ErrorActionPreference = "Stop"
$root = Resolve-Path "$PSScriptRoot\.."
$releaseDir = Join-Path $root "target\release"
$coreExe = Join-Path $releaseDir "theme68-core.exe"
$uiExe = Join-Path $releaseDir "theme68-ui.exe"

if (!(Test-Path $coreExe) -or !(Test-Path $uiExe)) {
    throw "Release binaries missing. Run: cargo build --release --bin theme68-core --bin theme68-ui"
}

$staging = Join-Path $OutDir "theme68-portable-win64"
if (Test-Path $staging) { Remove-Item $staging -Recurse -Force }
New-Item -ItemType Directory -Force -Path $staging | Out-Null

Copy-Item $coreExe $staging
Copy-Item $uiExe $staging
Copy-Item (Join-Path $root "README.md") $staging
Copy-Item (Join-Path $root "LICENSE") $staging
Copy-Item (Join-Path $root "assets") (Join-Path $staging "assets") -Recurse

$zipPath = Join-Path $OutDir "theme68-0.1.0-portable-win64.zip"
if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
Compress-Archive -Path "$staging\*" -DestinationPath $zipPath -CompressionLevel Optimal

Write-Host "Created portable package: $zipPath ($([math]::Round((Get-Item $zipPath).Length / 1MB, 2)) MB)"

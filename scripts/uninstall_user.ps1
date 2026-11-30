param(
    [string]$InstallDir = "$env:LOCALAPPDATA\Programs\theme68",
    [switch]$RemoveUserData
)

$ErrorActionPreference = "Stop"

$regInstall = (Get-ItemProperty -Path "HKCU:\Software\theme68" -Name "InstallDir" -ErrorAction SilentlyContinue).InstallDir
if ($regInstall) {
    $InstallDir = $regInstall
}

$coreExe = Join-Path $InstallDir "theme68-core.exe"

# Stop UI and cleanly restore Windows defaults if installed binaries exist.
Get-Process -Name "theme68-ui" -ErrorAction SilentlyContinue | Stop-Process -Force
$runningCore = Get-Process -Name "theme68-core" -ErrorAction SilentlyContinue
if ($runningCore) {
    $runningCore | Stop-Process -Force
    Start-Sleep -Milliseconds 400
}
if (Test-Path -LiteralPath $coreExe) {
    & $coreExe --restore-defaults-and-exit 2>$null
    Start-Sleep -Milliseconds 300
}
Get-Process -Name "theme68-core" -ErrorAction SilentlyContinue | Stop-Process -Force

# Remove startup registration only if it points inside this install directory.
$runKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
$runVal = (Get-ItemProperty -Path $runKey -Name "theme68" -ErrorAction SilentlyContinue).theme68
if ($runVal -and $runVal.StartsWith("`"$InstallDir\", [StringComparison]::OrdinalIgnoreCase)) {
    Remove-ItemProperty -Path $runKey -Name "theme68" -ErrorAction SilentlyContinue
}

# Remove shortcuts.
$startMenuDir = Join-Path ([Environment]::GetFolderPath("Programs")) "theme68"
if (Test-Path -LiteralPath $startMenuDir) {
    Remove-Item -LiteralPath $startMenuDir -Recurse -Force -ErrorAction SilentlyContinue
}
$desktopLink = Join-Path ([Environment]::GetFolderPath("Desktop")) "theme68.lnk"
if (Test-Path -LiteralPath $desktopLink) {
    Remove-Item -LiteralPath $desktopLink -Force -ErrorAction SilentlyContinue
}

# Remove registry uninstall metadata.
Remove-Item -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\theme68" -Recurse -Force -ErrorAction SilentlyContinue
Remove-Item -Path "HKCU:\Software\theme68" -Recurse -Force -ErrorAction SilentlyContinue

if ($RemoveUserData) {
    $userData = Join-Path $env:LOCALAPPDATA "theme68"
    if (Test-Path -LiteralPath $userData) {
        Remove-Item -LiteralPath $userData -Recurse -Force -ErrorAction SilentlyContinue
    }
}

# Safely remove installed binaries & assets only when the folder ends cleanly with 'theme68'.
if ((Test-Path -LiteralPath $InstallDir) -and ([IO.Path]::GetFileName($InstallDir) -eq "theme68")) {
    Remove-Item -LiteralPath $InstallDir -Recurse -Force -ErrorAction SilentlyContinue
    if (Test-Path -LiteralPath $InstallDir) {
        Start-Process -FilePath "cmd.exe" -ArgumentList "/c timeout /t 2 /nobreak >nul & rmdir /s /q `"$InstallDir`"" -WindowStyle Hidden
    }
}

Write-Host "Uninstalled theme68 and restored journaled Windows defaults."

param(
    [string]$ReleaseDir = "$PSScriptRoot\..\target\release",
    [string]$InstallDir = "$env:LOCALAPPDATA\Programs\theme68",
    [switch]$NoDesktopShortcut,
    [switch]$StartWithWindows,
    [switch]$Launch
)

$ErrorActionPreference = "Stop"

$root = (Resolve-Path "$PSScriptRoot\..").Path
$coreExe = Join-Path $ReleaseDir "theme68-core.exe"
$uiExe = Join-Path $ReleaseDir "theme68-ui.exe"
$uninstallSrc = Join-Path $PSScriptRoot "uninstall_user.ps1"

if (!(Test-Path -LiteralPath $coreExe) -or !(Test-Path -LiteralPath $uiExe)) {
    throw "Release binaries missing in '$ReleaseDir'. Run: cargo build --release --workspace --features theme68-ui/custom-protocol"
}

if ([string]::IsNullOrWhiteSpace($InstallDir) -or $InstallDir.Length -lt 10) {
    throw "Refusing unsafe InstallDir: '$InstallDir'"
}

# Stop running theme68 processes before overwriting binaries.
foreach ($procName in @("theme68-ui", "theme68-core")) {
    $running = Get-Process -Name $procName -ErrorAction SilentlyContinue
    if ($running) {
        if ($procName -eq "theme68-core") {
            & $coreExe --restore-defaults-and-exit 2>$null
            Start-Sleep -Milliseconds 300
        }
        Get-Process -Name $procName -ErrorAction SilentlyContinue | Stop-Process -Force
        Start-Sleep -Milliseconds 300
    }
}

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
$resolvedInstall = (Resolve-Path -LiteralPath $InstallDir).Path

Copy-Item -LiteralPath $coreExe -Destination (Join-Path $resolvedInstall "theme68-core.exe") -Force
Copy-Item -LiteralPath $uiExe -Destination (Join-Path $resolvedInstall "theme68-ui.exe") -Force
Copy-Item -LiteralPath (Join-Path $root "README.md") -Destination (Join-Path $resolvedInstall "README.md") -Force
Copy-Item -LiteralPath (Join-Path $root "LICENSE") -Destination (Join-Path $resolvedInstall "LICENSE") -Force
Copy-Item -LiteralPath $uninstallSrc -Destination (Join-Path $resolvedInstall "uninstall.ps1") -Force

$assetsDest = Join-Path $resolvedInstall "assets"
if (Test-Path -LiteralPath $assetsDest) {
    Remove-Item -LiteralPath $assetsDest -Recurse -Force
}
Copy-Item -LiteralPath (Join-Path $root "assets") -Destination $assetsDest -Recurse -Force

$installedCore = Join-Path $resolvedInstall "theme68-core.exe"
$installedUi = Join-Path $resolvedInstall "theme68-ui.exe"
$installedIcon = Join-Path $resolvedInstall "assets\icons\theme68.ico"
$installedUninstall = Join-Path $resolvedInstall "uninstall.ps1"

function New-Shortcut {
    param(
        [string]$ShortcutPath,
        [string]$TargetPath,
        [string]$Arguments = "",
        [string]$IconPath = "",
        [string]$WorkingDirectory = ""
    )
    $shell = New-Object -ComObject WScript.Shell
    $sc = $shell.CreateShortcut($ShortcutPath)
    $sc.TargetPath = $TargetPath
    if ($Arguments) { $sc.Arguments = $Arguments }
    if ($IconPath -and (Test-Path -LiteralPath $IconPath)) { $sc.IconLocation = $IconPath }
    if ($WorkingDirectory) { $sc.WorkingDirectory = $WorkingDirectory }
    $sc.Save()
}

$programsDir = [Environment]::GetFolderPath("Programs")
$startMenuDir = Join-Path $programsDir "theme68"
New-Item -ItemType Directory -Force -Path $startMenuDir | Out-Null

New-Shortcut -ShortcutPath (Join-Path $startMenuDir "theme68 Dashboard.lnk") `
    -TargetPath $installedUi -IconPath $installedIcon -WorkingDirectory $resolvedInstall
New-Shortcut -ShortcutPath (Join-Path $startMenuDir "theme68 Background Engine.lnk") `
    -TargetPath $installedCore -IconPath $installedIcon -WorkingDirectory $resolvedInstall
New-Shortcut -ShortcutPath (Join-Path $startMenuDir "Uninstall theme68.lnk") `
    -TargetPath "powershell.exe" `
    -Arguments "-ExecutionPolicy Bypass -File `"$installedUninstall`"" `
    -IconPath $installedIcon -WorkingDirectory $resolvedInstall

if (-not $NoDesktopShortcut) {
    $desktopDir = [Environment]::GetFolderPath("Desktop")
    if ($desktopDir -and (Test-Path -LiteralPath $desktopDir)) {
        New-Shortcut -ShortcutPath (Join-Path $desktopDir "theme68.lnk") `
            -TargetPath $installedUi -IconPath $installedIcon -WorkingDirectory $resolvedInstall
    }
}

# Register per-user Windows Installed Apps entry & optional Run key.
$appKey = "HKCU:\Software\theme68"
$uninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\theme68"
New-Item -Path $appKey -Force | Out-Null
New-ItemProperty -Path $appKey -Name "InstallDir" -Value $resolvedInstall -PropertyType String -Force | Out-Null

$sizeKb = [int]([math]::Round(
    ((Get-ChildItem -LiteralPath $resolvedInstall -Recurse -File | Measure-Object -Property Length -Sum).Sum / 1KB)
))
New-Item -Path $uninstallKey -Force | Out-Null
New-ItemProperty -Path $uninstallKey -Name "DisplayName" -Value "theme68 — Windows Personalization Engine" -PropertyType String -Force | Out-Null
New-ItemProperty -Path $uninstallKey -Name "DisplayVersion" -Value "0.1.0" -PropertyType String -Force | Out-Null
New-ItemProperty -Path $uninstallKey -Name "Publisher" -Value "theme68 Contributors" -PropertyType String -Force | Out-Null
New-ItemProperty -Path $uninstallKey -Name "URLInfoAbout" -Value "https://github.com/PRN-6/theme68" -PropertyType String -Force | Out-Null
New-ItemProperty -Path $uninstallKey -Name "DisplayIcon" -Value $installedIcon -PropertyType String -Force | Out-Null
New-ItemProperty -Path $uninstallKey -Name "InstallLocation" -Value $resolvedInstall -PropertyType String -Force | Out-Null
New-ItemProperty -Path $uninstallKey -Name "UninstallString" -Value "powershell.exe -ExecutionPolicy Bypass -File `"$installedUninstall`"" -PropertyType String -Force | Out-Null
New-ItemProperty -Path $uninstallKey -Name "NoModify" -Value 1 -PropertyType DWord -Force | Out-Null
New-ItemProperty -Path $uninstallKey -Name "NoRepair" -Value 1 -PropertyType DWord -Force | Out-Null
New-ItemProperty -Path $uninstallKey -Name "EstimatedSize" -Value $sizeKb -PropertyType DWord -Force | Out-Null

if ($StartWithWindows) {
    New-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name "theme68" `
        -Value "`"$installedCore`" --startup" -PropertyType String -Force | Out-Null
}

Write-Host "Installed theme68 cleanly to: $resolvedInstall"
Write-Host "Start Menu shortcuts created under: $startMenuDir"

if ($Launch) {
    Start-Process -FilePath $installedCore -ArgumentList "--open-dashboard" -WorkingDirectory $resolvedInstall
}

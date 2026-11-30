param(
    [string]$ReleaseDir = "$PSScriptRoot\..\target\release"
)

$ErrorActionPreference = "Stop"
$coreExe = Join-Path $ReleaseDir "theme68-core.exe"
$uiExe = Join-Path $ReleaseDir "theme68-ui.exe"

if (!(Test-Path $coreExe)) {
    throw "Missing release binary: $coreExe"
}

$coreSizeKb = [math]::Round((Get-Item $coreExe).Length / 1KB, 1)
$uiSizeKb = if (Test-Path $uiExe) { [math]::Round((Get-Item $uiExe).Length / 1KB, 1) } else { 0 }

$sw = [System.Diagnostics.Stopwatch]::StartNew()
$coreProc = Start-Process -FilePath $coreExe -PassThru
Start-Sleep -Milliseconds 150
$startupMs = $sw.ElapsedMilliseconds

# Measure idle tray-only footprint and CPU over 4s.
Start-Sleep -Seconds 1
$p0 = Get-Process -Id $coreProc.Id
$cpu0 = $p0.TotalProcessorTime
$t0 = Get-Date
Start-Sleep -Seconds 4
$p1 = Get-Process -Id $coreProc.Id
$cpu1 = $p1.TotalProcessorTime
$t1 = Get-Date

$elapsedSecs = ($t1 - $t0).TotalSeconds
$logicalCpus = [Environment]::ProcessorCount
$cpuPct = [math]::Round((($cpu1 - $cpu0).TotalSeconds / ($elapsedSecs * $logicalCpus)) * 100.0, 3)
$idleWsMb = [math]::Round($p1.WorkingSet64 / 1MB, 2)
$idlePrivMb = [math]::Round($p1.PrivateMemorySize64 / 1MB, 2)

# Measure dashboard + child WebView2 working set if UI binary exists.
$dashTotalWsMb = 0
$webviewCount = 0
if (Test-Path $uiExe) {
    $uiProc = Start-Process -FilePath $uiExe -ArgumentList "--smoke-exit-ms", "2200" -PassThru
    Start-Sleep -Milliseconds 1300
    $uiP = Get-Process -Id $uiProc.Id -ErrorAction SilentlyContinue
    $wvProcs = Get-CimInstance Win32_Process -Filter "ParentProcessId = $($uiProc.Id) AND Name = 'msedgewebview2.exe'" -ErrorAction SilentlyContinue
    $sumBytes = 0
    if ($uiP) { $sumBytes += $uiP.WorkingSet64 }
    foreach ($wv in $wvProcs) {
        $webviewCount++
        $child = Get-Process -Id $wv.ProcessId -ErrorAction SilentlyContinue
        if ($child) { $sumBytes += $child.WorkingSet64 }
    }
    $dashTotalWsMb = [math]::Round($sumBytes / 1MB, 2)
    $null = $uiProc.WaitForExit(5000)
    Start-Sleep -Milliseconds 400
}

$pAfterUi = Get-Process -Id $coreProc.Id
$afterUiWsMb = [math]::Round($pAfterUi.WorkingSet64 / 1MB, 2)

# Cleanly stop core.
Stop-Process -Id $coreProc.Id -Force

[PSCustomObject]@{
    CoreExeKB = $coreSizeKb
    UiExeKB = $uiSizeKb
    StartupSampleMs = $startupMs
    CoreIdleWorkingSetMB = $idleWsMb
    CoreIdlePrivateMB = $idlePrivMb
    CoreIdleCpuPercent = $cpuPct
    DashboardPlusWebView2MB = $dashTotalWsMb
    WebView2ChildCount = $webviewCount
    CoreAfterUiCloseWorkingSetMB = $afterUiWsMb
    LogicalCPUs = $logicalCpus
} | Format-List

$ErrorActionPreference = "Stop"
$root = Resolve-Path "$PSScriptRoot\.."
$releaseDir = Join-Path $root "target\release"
$coreExe = Join-Path $releaseDir "theme68-core.exe"
$uiExe = Join-Path $releaseDir "theme68-ui.exe"

if (!(Test-Path $coreExe)) {
    throw "Release binaries missing. Build with: cargo build --release --bin theme68-core --bin theme68-ui"
}

Write-Host "=== theme68 Release Benchmark Harness ==="
Write-Host "OS: $([System.Environment]::OSVersion.VersionString)"
Write-Host "Logical CPUs: $([Environment]::ProcessorCount)"

# 1. Measure cold startup + tray idle working set and CPU over 5 seconds
$sw = [System.Diagnostics.Stopwatch]::StartNew()
$core = Start-Process -FilePath $coreExe -PassThru
Start-Sleep -Milliseconds 120
$startupSampleMs = $sw.ElapsedMilliseconds

Start-Sleep -Seconds 1
$p0 = Get-Process -Id $core.Id
$cpu0 = $p0.TotalProcessorTime
$t0 = Get-Date
Start-Sleep -Seconds 5
$p1 = Get-Process -Id $core.Id
$cpu1 = $p1.TotalProcessorTime
$t1 = Get-Date

$idleCpu = [math]::Round((($cpu1 - $cpu0).TotalSeconds / (($t1 - $t0).TotalSeconds * [Environment]::ProcessorCount)) * 100.0, 3)
$idleWs = [math]::Round($p1.WorkingSet64 / 1MB, 2)
$idlePriv = [math]::Round($p1.PrivateMemorySize64 / 1MB, 2)

# 2. Measure dashboard open + WebView2 overhead + post-close core footprint
$dashWs = 0
$wvTotal = 0
$beforeWvPids = @(Get-Process -Name "msedgewebview2" -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Id)
if (Test-Path $uiExe) {
    $ui = Start-Process -FilePath $uiExe -ArgumentList "--smoke-exit-ms", "2000" -PassThru
    Start-Sleep -Milliseconds 1300
    $uiProc = Get-Process -Id $ui.Id -ErrorAction SilentlyContinue
    if ($uiProc) { $dashWs = $uiProc.WorkingSet64 }
    $afterWv = Get-Process -Name "msedgewebview2" -ErrorAction SilentlyContinue | Where-Object { $beforeWvPids -notcontains $_.Id }
    foreach ($wv in $afterWv) {
        $wvTotal += $wv.WorkingSet64
    }
    $null = $ui.WaitForExit(6000)
    Start-Sleep -Milliseconds 500
}
$remainingWv = @(Get-Process -Name "msedgewebview2" -ErrorAction SilentlyContinue | Where-Object { $beforeWvPids -notcontains $_.Id }).Count
$afterCoreWs = [math]::Round((Get-Process -Id $core.Id).WorkingSet64 / 1MB, 2)

Stop-Process -Id $core.Id -Force

[PSCustomObject]@{
    CoreBinaryMB = [math]::Round((Get-Item $coreExe).Length / 1MB, 2)
    UiBinaryMB = if (Test-Path $uiExe) { [math]::Round((Get-Item $uiExe).Length / 1MB, 2) } else { 0 }
    CoreStartupProbeMs = $startupSampleMs
    CoreIdleWorkingSetMB = $idleWs
    CoreIdlePrivateMB = $idlePriv
    CoreIdleCpuPct5s = $idleCpu
    DashboardHostMB = [math]::Round($dashWs / 1MB, 2)
    NewWebView2ChildrenMB = [math]::Round($wvTotal / 1MB, 2)
    RemainingNewWebView2AfterClose = $remainingWv
    CoreAfterUiCloseWorkingSetMB = $afterCoreWs
} | Format-List

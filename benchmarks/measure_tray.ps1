param(
    [string]$CoreExe = "$PSScriptRoot\..\target\release\theme68-core.exe",
    [ValidateRange(5,3600)][int]$Seconds = 30,
    [switch]$Dashboard,
    [ValidateSet("balanced","eco","gaming","ultra")][string]$Profile = "balanced"
)
$ErrorActionPreference = 'Stop'
if (Get-Process -Name theme68-core -ErrorAction SilentlyContinue) {
    throw 'Exit the running core before measuring a fresh tray session.'
}
$profileDir = Join-Path ([IO.Path]::GetTempPath()) ("theme68-bench-" + [guid]::NewGuid())
$info = New-Object Diagnostics.ProcessStartInfo
$info.FileName = (Resolve-Path -LiteralPath $CoreExe).Path
$info.UseShellExecute = $false
$info.EnvironmentVariables['LOCALAPPDATA'] = $profileDir
$configDir = [IO.Directory]::CreateDirectory((Join-Path $profileDir 'theme68\config'))
[IO.File]::WriteAllText((Join-Path $configDir.FullName 'config.toml'), "[performance]
profile = `"$Profile`"
")
$margin = if ($Dashboard) { 35 } else { 15 }
$info.Arguments = "--smoke-exit-ms " + (($Seconds + $margin) * 1000)
$clock = [Diagnostics.Stopwatch]::StartNew()
$core = [Diagnostics.Process]::Start($info)
try {
    $sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    $pipe = New-Object IO.Pipes.NamedPipeClientStream('.', "theme68-core-$sid", [IO.Pipes.PipeDirection]::InOut)
    try {
        $pipe.Connect(10000)
        $bytes = [Text.Encoding]::UTF8.GetBytes('{"protocol_version":1,"request_id":1,"command":{"type":"ping"}}')
        $writer = New-Object IO.BinaryWriter($pipe)
        $writer.Write([int]$bytes.Length)
        $writer.Write($bytes)
        $writer.Flush()
        $reader = New-Object IO.BinaryReader($pipe)
        $size = $reader.ReadInt32()
        if ($size -lt 1 -or $size -gt 1048576) { throw 'Invalid response length' }
        $response = [Text.Encoding]::UTF8.GetString($reader.ReadBytes($size)) | ConvertFrom-Json
        if ($response.payload.core_pid -ne $core.Id) { throw 'Unexpected core PID' }
        $readyMs = $clock.ElapsedMilliseconds
    } finally { $pipe.Dispose() }
    Start-Sleep -Seconds 1
    $core.Refresh()
    $cpuStart = $core.TotalProcessorTime.TotalSeconds
    $clock.Restart()
    Start-Sleep -Seconds $Seconds
    $core.Refresh()
    $cpu = ($core.TotalProcessorTime.TotalSeconds - $cpuStart) / $clock.Elapsed.TotalSeconds
    $result = [ordered]@{
        Profile = $Profile
        OsBuild = [Environment]::OSVersion.Version.ToString()
        Cpu = $env:PROCESSOR_IDENTIFIER
        LogicalCPUs = [Environment]::ProcessorCount
        SampleSeconds = $Seconds
        PingReadyMs = $readyMs
        WorkingSetMiB = [math]::Round($core.WorkingSet64 / 1MB, 2)
        PrivateMiB = [math]::Round($core.PrivateMemorySize64 / 1MB, 2)
        MachineCpuPercent = [math]::Round(100 * $cpu / [Environment]::ProcessorCount, 3)
        Threads = $core.Threads.Count
        Handles = $core.HandleCount
    }
    if ($Dashboard) {
        $uiInfo = New-Object Diagnostics.ProcessStartInfo
        $uiInfo.FileName = Join-Path ([IO.Path]::GetDirectoryName($info.FileName)) 'theme68-ui.exe'
        $uiInfo.UseShellExecute = $false
        $uiInfo.EnvironmentVariables['LOCALAPPDATA'] = $profileDir
        $uiInfo.EnvironmentVariables['WEBVIEW2_USER_DATA_FOLDER'] = (Join-Path $profileDir 'webview')
        $uiInfo.Arguments = '--smoke-exit-ms 9000'
        $ui = [Diagnostics.Process]::Start($uiInfo)
        try {
            Start-Sleep -Seconds 4
            $rows = @(Get-CimInstance Win32_Process -Property ProcessId,ParentProcessId,Name,WorkingSetSize,PrivatePageCount,CreationDate)
            $owned = @($ui.Id, $core.Id)
            do {
                $children = @($rows | Where-Object { $owned -contains $_.ParentProcessId -and $owned -notcontains $_.ProcessId })
                $owned += @($children | ForEach-Object { $_.ProcessId })
            } while ($children.Count)
            $tree = @($rows | Where-Object { $owned -contains $_.ProcessId })
            $webviews = @($tree | Where-Object Name -eq 'msedgewebview2.exe')
            if (!$webviews.Count -or $ui.HasExited) { throw 'Dashboard sample missed the active WebView2 tree.' }
            $result.OpenTreeWorkingSetMiB = [math]::Round(($tree | Measure-Object WorkingSetSize -Sum).Sum / 1MB, 2)
            $result.OpenTreePrivateMiB = [math]::Round(($tree | Measure-Object PrivatePageCount -Sum).Sum / 1MB, 2)
            $result.ObservedWebView2Processes = $webviews.Count
            if (!$ui.WaitForExit(14000)) { throw 'Dashboard timed exit did not complete.' }
            Start-Sleep -Seconds 2
            $live = @(Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'")
            $result.ObservedWebViewsStillAlive = @(
                foreach ($wv in $webviews) {
                    $live | Where-Object { $_.ProcessId -eq $wv.ProcessId -and $_.CreationDate -eq $wv.CreationDate }
                }
            ).Count
            $core.Refresh()
            $result.PostCloseCoreWorkingSetMiB = [math]::Round($core.WorkingSet64 / 1MB, 2)
        } finally {
            if (!$ui.HasExited) { $ui.Kill(); $ui.WaitForExit() }
            $ui.Dispose()
        }
    }
    [pscustomobject]$result
} finally {
    if (!$core.WaitForExit(($margin + 1) * 1000)) { $core.Kill(); $core.WaitForExit() }
    $core.Dispose()
    if (Test-Path -LiteralPath $profileDir) {
        $actual = (Resolve-Path -LiteralPath $profileDir).Path
        if ([IO.Path]::GetDirectoryName($actual) -eq [IO.Path]::GetTempPath().TrimEnd('\') -and
            [IO.Path]::GetFileName($actual) -match '^theme68-bench-[a-f0-9-]{36}$') {
            Remove-Item -LiteralPath $actual -Recurse -Force
        }
    }
}

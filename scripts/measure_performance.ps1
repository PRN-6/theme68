param([string]$ReleaseDir = "$PSScriptRoot\..\target\release")
& "$PSScriptRoot\..\benchmarks\measure_tray.ps1" -CoreExe (Join-Path $ReleaseDir "theme68-core.exe") -Dashboard

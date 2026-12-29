[CmdletBinding()]
param(
    [ValidateRange(1, 3600)][int]$Seconds = 30,
    [ValidateRange(1, 120)][int]$Interval = 1
)
$ErrorActionPreference = 'Stop'
$previous = @{}
$timer = [Diagnostics.Stopwatch]::StartNew()
do {
    $now = $timer.Elapsed.TotalSeconds
    $processes = @(Get-Process -Name diff-desktop,diff-service,diff-overlay -ErrorAction SilentlyContinue)
    if (!$processes.Count) { throw 'No diff processes found. Start the application first.' }
    $private = @{}
    $filter = ($processes | ForEach-Object { "IDProcess = $($_.Id)" }) -join ' OR '
    foreach ($sample in (Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter $filter)) {
        $private[[int]$sample.IDProcess] = $sample.WorkingSetPrivate
    }
    foreach ($process in $processes) {
        $key = "$($process.Id)-$($process.StartTime.Ticks)"
        $cpu = $process.CPU
        $last = $previous[$key]
        $percent = if ($last -and $now -gt $last.Time) {
            [math]::Round(100 * ($cpu - $last.Cpu) / ($now - $last.Time) / [Environment]::ProcessorCount, 2)
        }
        $previous[$key] = @{ Time = $now; Cpu = $cpu }
        [pscustomobject]@{
            ElapsedSeconds = [math]::Round($now, 2)
            Process = $process.ProcessName
            ProcessId = $process.Id
            CpuPercent = $percent
            WorkingSetMiB = [math]::Round($process.WorkingSet64 / 1MB, 2)
            PrivateWorkingSetMiB = $(if ($private.ContainsKey($process.Id)) {
                [math]::Round($private[$process.Id] / 1MB, 2)
            })
            PrivateBytesMiB = [math]::Round($process.PrivateMemorySize64 / 1MB, 2)
        }
    }
    if ($now -ge $Seconds) { break }
    Start-Sleep -Milliseconds ([math]::Min($Interval * 1000, [math]::Ceiling(($Seconds - $now) * 1000)))
} while ($true)

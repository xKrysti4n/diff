[CmdletBinding()]
param(
    [ValidateRange(1, 3600)][int]$Seconds = 30,
    [ValidateRange(1, 120)][int]$Interval = 1,
    [string]$PathContains = '',
    [string[]]$ProcessNames = @('diff-desktop', 'diff-service', 'diff-overlay')
)
$ErrorActionPreference = 'Stop'
$previous = @{}
$timer = [Diagnostics.Stopwatch]::StartNew()
do {
    $now = $timer.Elapsed.TotalSeconds
    $processes = @(Get-Process -Name $ProcessNames -ErrorAction SilentlyContinue)
    if ($PathContains) {
        $processes = @($processes | Where-Object {
            try { $_.Path -and $_.Path.IndexOf($PathContains, [StringComparison]::OrdinalIgnoreCase) -ge 0 }
            catch { $false }
        })
    }
    if (!$processes.Count) { throw 'No diff processes found. Start the application first.' }

    $pidSet = @{}
    foreach ($p in $processes) { $pidSet[$p.Id] = $true }

    $private = @{}
    $filter = ($processes | ForEach-Object { "IDProcess = $($_.Id)" }) -join ' OR '
    foreach ($sample in (Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter $filter -ErrorAction SilentlyContinue)) {
        $private[[int]$sample.IDProcess] = $sample.WorkingSetPrivate
    }

    $gpuDedicated = @{}
    $gpuShared = @{}
    foreach ($gpuMem in (Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory -ErrorAction SilentlyContinue)) {
        if ($gpuMem.Name -match '^pid_(\d+)_') {
            $gpid = [int]$Matches[1]
            if ($pidSet.ContainsKey($gpid)) {
                $gpuDedicated[$gpid] = ($gpuDedicated[$gpid] + [int64]$gpuMem.DedicatedUsage)
                $gpuShared[$gpid] = ($gpuShared[$gpid] + [int64]$gpuMem.SharedUsage)
            }
        }
    }

    $gpuUtil = @{}
    foreach ($gpuEng in (Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine -ErrorAction SilentlyContinue)) {
        if ($gpuEng.UtilizationPercentage -gt 0 -and $gpuEng.Name -match '^pid_(\d+)_') {
            $gpid = [int]$Matches[1]
            if ($pidSet.ContainsKey($gpid)) {
                $gpuUtil[$gpid] = ($gpuUtil[$gpid] + [double]$gpuEng.UtilizationPercentage)
            }
        }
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
            ThreadCount = $process.Threads.Count
            HandleCount = $process.HandleCount
            GpuDedicatedMiB = [math]::Round(($gpuDedicated[$process.Id] -as [double]) / 1MB, 2)
            GpuSharedMiB = [math]::Round(($gpuShared[$process.Id] -as [double]) / 1MB, 2)
            GpuPercent = [math]::Round(($gpuUtil[$process.Id] -as [double]), 2)
        }
    }
    if ($now -ge $Seconds) { break }
    Start-Sleep -Milliseconds ([math]::Min($Interval * 1000, [math]::Ceiling(($Seconds - $now) * 1000)))
} while ($true)

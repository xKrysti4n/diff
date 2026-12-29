<#
.SYNOPSIS
    Runs reproducible multi-trial release performance measurements for diff across
    service, overlay, and desktop scenarios.

.DESCRIPTION
    Launches isolated release binaries from target\release using unique mutex/pipe names
    so measurements never interfere with an installed diff instance. Records median, p95,
    and peak Private Working Set, Private Bytes, Working Set, Dedicated GPU memory, CPU %,
    thread count, and handle count per scenario.
#>
[CmdletBinding()]
param(
    [ValidateRange(1, 20)][int]$Trials = 5,
    [string]$OutCsv = ''
)

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$releaseDir = Join-Path $root 'target\release'
$serviceExe = Join-Path $releaseDir 'diff-service.exe'
$desktopExe = Join-Path $releaseDir 'diff-desktop.exe'
$overlayExe = Join-Path $releaseDir 'diff-overlay.exe'

foreach ($bin in @($serviceExe, $desktopExe, $overlayExe)) {
    if (!(Test-Path -LiteralPath $bin -PathType Leaf)) {
        throw "Missing release binary $bin. Run `cargo build-bundle` first."
    }
}

function Get-Stats($vals) {
    $sorted = @($vals | Where-Object { $null -ne $_ } | Sort-Object)
    if (!$sorted.Count) { return @{ Median = 0; P95 = 0; Peak = 0 } }
    $mid = [math]::Floor($sorted.Count / 2)
    $median = if ($sorted.Count % 2 -eq 1) { $sorted[$mid] } else { ($sorted[$mid - 1] + $sorted[$mid]) / 2.0 }
    $p95Idx = [math]::Min($sorted.Count - 1, [math]::Ceiling($sorted.Count * 0.95) - 1)
    @{
        Median = [math]::Round($median, 2)
        P95    = [math]::Round($sorted[$p95Idx], 2)
        Peak   = [math]::Round($sorted[$sorted.Count - 1], 2)
    }
}

function Sample-Pids([int[]]$Pids, [int]$Seconds = 3, [int]$Interval = 1) {
    $previous = @{}
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $rows = New-Object System.Collections.Generic.List[object]
    do {
        $now = $timer.Elapsed.TotalSeconds
        $procs = @($Pids | ForEach-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue } | Where-Object { $_ })
        if (!$procs.Count) { break }
        $pidSet = @{}
        foreach ($p in $procs) { $pidSet[$p.Id] = $true }
        $private = @{}
        $filter = ($procs | ForEach-Object { "IDProcess = $($_.Id)" }) -join ' OR '
        foreach ($s in (Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter $filter -ErrorAction SilentlyContinue)) {
            $private[[int]$s.IDProcess] = $s.WorkingSetPrivate
        }
        $gpuDed = @{}
        foreach ($gm in (Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory -ErrorAction SilentlyContinue)) {
            if ($gm.Name -match '^pid_(\d+)_' -and $pidSet.ContainsKey([int]$Matches[1])) {
                $gp = [int]$Matches[1]
                $gpuDed[$gp] = $gpuDed[$gp] + [int64]$gm.DedicatedUsage
            }
        }
        $totPws = 0.0; $totPb = 0.0; $totWs = 0.0; $totGpu = 0.0; $totThreads = 0; $totHandles = 0; $totCpu = 0.0
        $hasCpu = $false
        foreach ($p in $procs) {
            $key = "$($p.Id)"
            $cpu = $p.CPU
            $last = $previous[$key]
            if ($last -and $now -gt $last.Time) {
                $totCpu += 100.0 * ($cpu - $last.Cpu) / ($now - $last.Time) / [Environment]::ProcessorCount
                $hasCpu = $true
            }
            $previous[$key] = @{ Time = $now; Cpu = $cpu }
            $totPws += ($private[$p.Id] / 1MB)
            $totPb += ($p.PrivateMemorySize64 / 1MB)
            $totWs += ($p.WorkingSet64 / 1MB)
            $totGpu += (($gpuDed[$p.Id] -as [double]) / 1MB)
            $totThreads += $p.Threads.Count
            $totHandles += $p.HandleCount
        }
        $rows.Add([pscustomobject]@{
            PwsMiB    = [math]::Round($totPws, 2)
            PbMiB     = [math]::Round($totPb, 2)
            WsMiB     = [math]::Round($totWs, 2)
            GpuDedMiB = [math]::Round($totGpu, 2)
            CpuPct    = if ($hasCpu) { [math]::Round($totCpu, 2) } else { $null }
            Threads   = $totThreads
            Handles   = $totHandles
        })
        if ($now -ge $Seconds) { break }
        Start-Sleep -Milliseconds ($Interval * 1000)
    } while ($true)
    return $rows
}

$results = New-Object System.Collections.Generic.List[object]

function Run-Trials($Name, [int]$Count, [scriptblock]$StartFn) {
    $pws = @(); $pb = @(); $ws = @(); $gpu = @(); $cpu = @(); $thr = @(); $hnd = @()
    for ($t = 1; $t -le $Count; $t++) {
        $procs = & $StartFn $t
        try {
            Start-Sleep -Milliseconds 1500
            $pids = @($procs | ForEach-Object { $_.Id })
            $samples = Sample-Pids -Pids $pids -Seconds 3 -Interval 1
            $last = $samples | Select-Object -Last 1
            if ($last) {
                $pws += $last.PwsMiB
                $pb += $last.PbMiB
                $ws += $last.WsMiB
                $gpu += $last.GpuDedMiB
                $thr += $last.Threads
                $hnd += $last.Handles
            }
            $cpuSamples = @($samples | Where-Object { $null -ne $_.CpuPct } | ForEach-Object { $_.CpuPct })
            if ($cpuSamples.Count) { $cpu += ($cpuSamples | Measure-Object -Average).Average }
        } finally {
            foreach ($p in $procs) {
                if ($p -and !$p.HasExited) { try { $p.Kill() } catch {} }
            }
            Start-Sleep -Milliseconds 300
        }
    }
    $sPws = Get-Stats $pws
    $sPb = Get-Stats $pb
    $sWs = Get-Stats $ws
    $sGpu = Get-Stats $gpu
    $sCpu = Get-Stats $cpu
    $sThr = Get-Stats $thr
    $sHnd = Get-Stats $hnd
    $obj = [pscustomobject]@{
        Scenario     = $Name
        Trials       = $Count
        PwsMedMiB    = $sPws.Median
        PwsP95MiB    = $sPws.P95
        PwsPeakMiB   = $sPws.Peak
        PbMedMiB     = $sPb.Median
        WsMedMiB     = $sWs.Median
        GpuDedMedMiB = $sGpu.Median
        CpuMedPct    = $sCpu.Median
        ThreadsMed   = $sThr.Median
        HandlesMed   = $sHnd.Median
    }
    $results.Add($obj)
    Write-Output ($obj | Format-Table -AutoSize | Out-String).Trim()
}

$env:DIFF_SERVICE_NO_TRAY = '1'
$env:DIFF_WINDOW_SIZE = '1360x860'

Run-Trials 'ServiceOnly' $Trials {
    param($t)
    $gid = [Guid]::NewGuid().ToString('N')
    $env:DIFF_SERVICE_MUTEX = "Local\diff-prof-svc-$gid"
    $env:DIFF_UI_PIPE = "\\.\pipe\diff-prof-ui-$gid"
    $env:DIFF_OVERLAY_PIPE = "\\.\pipe\diff-prof-ov-$gid"
    @(Start-Process -FilePath $serviceExe -PassThru -WindowStyle Hidden)
}

Run-Trials 'OverlayHidden' $Trials {
    param($t)
    $env:DIFF_OVERLAY_PIPE = "\\.\pipe\diff-prof-none-$t"
    $env:DIFF_OVERLAY_START_PINNED = '0'
    @(Start-Process -FilePath $overlayExe -PassThru)
}

Run-Trials 'OverlayPinned' $Trials {
    param($t)
    $env:DIFF_OVERLAY_PIPE = "\\.\pipe\diff-prof-none-$t"
    $env:DIFF_OVERLAY_START_PINNED = '1'
    @(Start-Process -FilePath $overlayExe -PassThru)
}

Run-Trials 'InGame_ServiceAndOverlay_Hidden' $Trials {
    param($t)
    $gid = [Guid]::NewGuid().ToString('N')
    $env:DIFF_SERVICE_MUTEX = "Local\diff-prof-svc-$gid"
    $env:DIFF_UI_PIPE = "\\.\pipe\diff-prof-ui-$gid"
    $env:DIFF_OVERLAY_PIPE = "\\.\pipe\diff-prof-ov-$gid"
    $env:DIFF_OVERLAY_START_PINNED = '0'
    $s = Start-Process -FilePath $serviceExe -PassThru -WindowStyle Hidden
    Start-Sleep -Milliseconds 250
    $o = Start-Process -FilePath $overlayExe -PassThru
    @($s, $o)
}

Run-Trials 'InGame_ServiceAndOverlay_Visible' $Trials {
    param($t)
    $gid = [Guid]::NewGuid().ToString('N')
    $env:DIFF_SERVICE_MUTEX = "Local\diff-prof-svc-$gid"
    $env:DIFF_UI_PIPE = "\\.\pipe\diff-prof-ui-$gid"
    $env:DIFF_OVERLAY_PIPE = "\\.\pipe\diff-prof-ov-$gid"
    $env:DIFF_OVERLAY_START_PINNED = '1'
    $s = Start-Process -FilePath $serviceExe -PassThru -WindowStyle Hidden
    Start-Sleep -Milliseconds 250
    $o = Start-Process -FilePath $overlayExe -PassThru
    @($s, $o)
}

$views = @(
    @{ Name = 'TierListBoard'; Tab = 'tierlist'; View = 'board'; Champ = '' },
    @{ Name = 'TierListTable'; Tab = 'tierlist'; View = 'table'; Champ = '' },
    @{ Name = 'ChampionBuilds_Ahri'; Tab = 'champion'; View = 'board'; Champ = '103' },
    @{ Name = 'Draft'; Tab = 'draft'; View = 'board'; Champ = '' },
    @{ Name = 'Augments'; Tab = 'augments'; View = 'board'; Champ = '' },
    @{ Name = 'Settings'; Tab = 'settings'; View = 'board'; Champ = '' }
)

foreach ($v in $views) {
    Run-Trials $v.Name $Trials {
        param($t)
        $gid = [Guid]::NewGuid().ToString('N')
        $env:DIFF_SERVICE_MUTEX = "Local\diff-prof-svc-$gid"
        $env:DIFF_DESKTOP_MUTEX = "Local\diff-prof-ui-$gid"
        $env:DIFF_UI_PIPE = "\\.\pipe\diff-prof-pipe-$gid"
        $env:DIFF_OVERLAY_PIPE = "\\.\pipe\diff-prof-ov-$gid"
        $env:DIFF_INITIAL_TAB = $v.Tab
        $env:DIFF_INITIAL_VIEW = $v.View
        $env:DIFF_INITIAL_CHAMPION = $v.Champ
        $s = Start-Process -FilePath $serviceExe -PassThru -WindowStyle Hidden
        Start-Sleep -Milliseconds 300
        $d = Start-Process -FilePath $desktopExe -PassThru
        @($s, $d)
    }
}

# Repeated desktop open/close memory-stability check (8 cycles against 1 persistent service)
Write-Output '=== REPEATED DESKTOP OPEN/CLOSE (8 CYCLES) ==='
$gid = [Guid]::NewGuid().ToString('N')
$env:DIFF_SERVICE_MUTEX = "Local\diff-prof-rep-$gid"
$env:DIFF_DESKTOP_MUTEX = "Local\diff-prof-rep-ui-$gid"
$env:DIFF_UI_PIPE = "\\.\pipe\diff-prof-rep-pipe-$gid"
$env:DIFF_OVERLAY_PIPE = "\\.\pipe\diff-prof-rep-ov-$gid"
$env:DIFF_INITIAL_TAB = 'tierlist'
$env:DIFF_INITIAL_VIEW = 'board'
$env:DIFF_INITIAL_CHAMPION = ''
$svc = Start-Process -FilePath $serviceExe -PassThru -WindowStyle Hidden
try {
    Start-Sleep -Milliseconds 600
    $svcStart = (Sample-Pids -Pids @($svc.Id) -Seconds 1 -Interval 1 | Select-Object -Last 1)
    for ($c = 1; $c -le 8; $c++) {
        $d = Start-Process -FilePath $desktopExe -PassThru
        Start-Sleep -Milliseconds 1200
        if (!$d.HasExited) { try { $d.Kill() } catch {} }
        Start-Sleep -Milliseconds 250
    }
    Start-Sleep -Milliseconds 500
    $svcEnd = (Sample-Pids -Pids @($svc.Id) -Seconds 1 -Interval 1 | Select-Object -Last 1)
    Write-Output "Service before 8 open/close cycles: PWS=$($svcStart.PwsMiB) MiB, Handles=$($svcStart.Handles), Threads=$($svcStart.Threads)"
    Write-Output "Service after  8 open/close cycles: PWS=$($svcEnd.PwsMiB) MiB, Handles=$($svcEnd.Handles), Threads=$($svcEnd.Threads)"
} finally {
    if ($svc -and !$svc.HasExited) { try { $svc.Kill() } catch {} }
}

if ($OutCsv) {
    $results | Export-Csv -Path $OutCsv -NoTypeInformation -Encoding UTF8
}
Write-Output '=== FULL SUMMARY ==='
$results | Format-Table -AutoSize

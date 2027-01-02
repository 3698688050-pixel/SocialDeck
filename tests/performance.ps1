param(
    [string]$Exe = 'src-tauri/target/release/socialdeck.exe',
    [ValidateRange(1,10)][int]$Runs=1,
    [int]$SampleProcess=0,
    [switch]$Extended,
    [switch]$IncludeMuse,
    [switch]$MeasureRelease,
    [string]$ReportPath = '.build/perf-report.json'
)
$ErrorActionPreference='Stop'
$siteCount = if ($IncludeMuse) { 5 } else { 4 }
$lastSite = if ($IncludeMuse) { 'muse' } else { 'telegram' }
function Test-AllReady([string]$ListText) {
    $items = @($ListText -split ',' | ForEach-Object { $_.Trim() })
    return $items.Count -eq $siteCount -and (@($items | Where-Object { $_ -eq 'Some(Ready)' }).Count -eq $siteCount)
}
function Measure-SocialDeckTree([int]$RootId) {
    $ids = [Collections.Generic.HashSet[int]]::new()
    [void]$ids.Add($RootId)
    $children = Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" -Property ProcessId,ParentProcessId
    do {
        $previous=$ids.Count
        foreach($child in $children) {
            if ($ids.Contains($child.ParentProcessId)) { [void]$ids.Add($child.ProcessId) }
        }
    } while ($previous -ne $ids.Count)
    $samples = @(Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Property IDProcess,WorkingSet,WorkingSetPrivate,PrivateBytes | Where-Object {$ids.Contains($_.IDProcess)})
    if($ids.Count -lt 6 -or $samples.Count -ne $ids.Count){throw "Incomplete process sample $($samples.Count)/$($ids.Count)"}
    $totals=foreach($key in 'WorkingSet','WorkingSetPrivate','PrivateBytes') { [math]::Round(($samples | Measure-Object -Property $key -Sum).Sum/1MB,1) }
    Write-Output "PERF processes=$($ids.Count) ws_MiB=$($totals[0]) private_ws_MiB=$($totals[1]) commit_MiB=$($totals[2])"
}
if ($SampleProcess -gt 0) {
    Measure-SocialDeckTree $SampleProcess
    return
}
$expectedSamples = if ($Extended) { 4 } else { 3 }
$runReports = [System.Collections.Generic.List[object]]::new()
foreach($iteration in 1..$Runs){
    $start=[Diagnostics.ProcessStartInfo]::new((Resolve-Path -LiteralPath $Exe).Path)
    $start.UseShellExecute=$false
    $start.RedirectStandardInput=$true
    $start.RedirectStandardOutput=$true
    $id=[datetime]::UtcNow.Ticks.ToString()
    $root=Join-Path ([IO.Path]::GetTempPath()) "SocialDeck-smoke-$id"
    if (Test-Path -LiteralPath $root) {throw 'Expected a new benchmark directory'}
    New-Item -ItemType Directory -Path $root | Out-Null
    $start.Environment['SOCIALDECK_TEST_ID']=$id
    $start.Environment['SOCIALDECK_PERF_MUSE']=[string][int][bool]$IncludeMuse
    if ($MeasureRelease) { $start.Environment['SOCIALDECK_MEASURE_RELEASE']='1' }
    else { [void]$start.Environment.Remove('SOCIALDECK_MEASURE_RELEASE') }
    $afterRelease = $null
    Write-Output "PERF run=$iteration"
    $start.Environment['SOCIALDECK_PERF']=[DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds().ToString()
    $app=[Diagnostics.Process]::Start($start)
    $lines = [System.Collections.Generic.List[string]]::new()
    $memorySamples = [System.Collections.Generic.List[object]]::new()
    $failures = [System.Collections.Generic.List[string]]::new()
    $exitCode = -1
    $idle=$false
    try {
        while ($true) {
            $line=$app.StandardOutput.ReadLineAsync()
            if (!$line.Wait(145000)) {throw 'Benchmark timeout'}
            if ($null -eq $line.Result) {break}
            $lines.Add($line.Result)
            Write-Output $line.Result
            if ($MeasureRelease -and $line.Result -eq "PERF released=$($siteCount - 1)") {
                Start-Sleep -Seconds 8
                $sample = Measure-SocialDeckTree $app.Id
                Write-Output "After release $sample"
                if ($sample -match '^PERF processes=(\d+) ws_MiB=([0-9.]+) private_ws_MiB=([0-9.]+) commit_MiB=([0-9.]+)$') {
                    $afterRelease = [pscustomobject]@{ processes=[int]$Matches[1]; ws_MiB=[double]$Matches[2]; private_ws_MiB=[double]$Matches[3]; commit_MiB=[double]$Matches[4] }
                }
                $app.StandardInput.WriteLine('sampled')
            }
            if ($line.Result -eq 'PERF idle') {
                $idle=$true
                $clock=[Diagnostics.Stopwatch]::StartNew()
                $delays=@(5,5,5)
                if ($Extended) { $delays+=30 }
                foreach($delay in $delays) {
                    Start-Sleep -Seconds $delay
                    if ($app.HasExited) { break }
                    # A helper process can exit while the two WMI queries are in flight.
                    $sample = $null
                    try { $sample=Measure-SocialDeckTree $app.Id }
                    catch {
                        try { Start-Sleep -Milliseconds 350; $sample=Measure-SocialDeckTree $app.Id }
                        catch { $failures.Add($_.Exception.Message) }
                    }
                    if ($sample) {
                        Write-Output "$sample idle_ms=$($clock.ElapsedMilliseconds)"
                        if ($sample -match '^PERF processes=(\d+) ws_MiB=([0-9.]+) private_ws_MiB=([0-9.]+) commit_MiB=([0-9.]+)$') {
                            $memorySamples.Add([pscustomobject]@{
                                processes = [int]$Matches[1]
                                ws_MiB = [double]$Matches[2]
                                private_ws_MiB = [double]$Matches[3]
                                commit_MiB = [double]$Matches[4]
                                idle_ms = [int64]$clock.ElapsedMilliseconds
                            })
                        } else {
                            $failures.Add("Malformed memory sample: $sample")
                        }
                    }
                }
                if (!$app.HasExited) { $app.StandardInput.WriteLine('done') }
            }
        }
        if (!$app.WaitForExit(12000)) { $failures.Add('Process did not exit within 12s') }
        else { $exitCode = $app.ExitCode; if ($exitCode -ne 0) { $failures.Add("Non-zero exit code: $exitCode") } }
        if (!$idle) { $failures.Add('Idle sampling stage was not reached') }
        $lastSitePath = Join-Path $root 'last-site'
        if (!(Test-Path -LiteralPath $lastSitePath) -or [IO.File]::ReadAllText($lastSitePath).Trim() -ne $lastSite) {
            $failures.Add("Selection was not persisted to last-site as $lastSite")
        }
    } finally {
        if (!$app.HasExited){$app.Kill($true); $app.WaitForExit()}
        $app.Dispose()
        # A WebView2 child can still be flushing its cache after host exit.
        # Keep the benchmark result even when cleanup ultimately fails.
        $cleanup = [Diagnostics.Stopwatch]::StartNew()
        while (Test-Path -LiteralPath $root) {
            $item = Get-Item -LiteralPath $root
            if ($item.FullName -ne $root -or $item.LinkType -or $item.Name -ne "SocialDeck-smoke-$id") {
                $failures.Add('Unexpected test profile path during cleanup')
                break
            }
            try { Remove-Item -LiteralPath $item.FullName -Recurse -Force -ErrorAction Stop; break }
            catch {
                if ($cleanup.Elapsed.TotalSeconds -ge 15) {
                    $failures.Add("Test profile cleanup timed out: $root")
                    break
                }
                Start-Sleep -Milliseconds 250
            }
        }
    }
    $joined = $lines -join "`n"
    $frameMs = if ($joined -match '(?m)^PERF frame_ms=(\d+)$') { [int64]$Matches[1] } else { $failures.Add('Missing PERF frame_ms'); $null }
    $shellMs = if ($joined -match '(?m)^PERF shell_ms=(\d+)$') { [int64]$Matches[1] } else { $failures.Add('Missing PERF shell_ms'); $null }
    if ($null -ne $shellMs -and $shellMs -gt 2000) { $failures.Add("Cold start shell_ms=$shellMs exceeded 2000 ms") }
    if ($joined -match '(?m)^PERF phases=\[(.*?)\] size=(\d+) scale=([0-9.]+)$') {
        $phasesRaw = $Matches[1]
        if (!(Test-AllReady $phasesRaw)) { $failures.Add("Not all sites Ready in phases: [$phasesRaw]") }
    } else {
        $phasesRaw = $null
        $failures.Add('Missing PERF phases line')
    }
    $nativeMetrics = $null
    if ($joined -match '(?m)^PERF native_us median=(\d+) p95=(\d+) max=(\d+)$') {
        $nativeMetrics = [pscustomobject]@{ median_us=[int64]$Matches[1]; p95_us=[int64]$Matches[2]; max_us=[int64]$Matches[3] }
    }
    if ($IncludeMuse -and !$nativeMetrics) {
        $failures.Add('Missing native manager timings')
    }
    $switchMetrics = $null
    if ($joined -match '(?m)^PERF n=(\d+) median_ms=([0-9.]+) p95_ms=([0-9.]+) max_ms=([0-9.]+) over_200=(\d+)$') {
        $switchMetrics = [pscustomobject]@{
            n = [int]$Matches[1]
            median_ms = [double]$Matches[2]
            p95_ms = [double]$Matches[3]
            max_ms = [double]$Matches[4]
            over_200 = [int]$Matches[5]
        }
        if ($switchMetrics.n -ne 200) { $failures.Add("Expected 200 switch samples, got $($switchMetrics.n)") }
        if ($switchMetrics.over_200 -ne 0 -or $switchMetrics.max_ms -gt 200) {
            $failures.Add("Switch latency exceeded 200 ms: over_200=$($switchMetrics.over_200) max_ms=$($switchMetrics.max_ms)")
        }
    } else {
        $failures.Add('Missing PERF switch summary line')
    }
    if ($memorySamples.Count -ne $expectedSamples) {
        $failures.Add("Expected $expectedSamples memory samples, got $($memorySamples.Count)")
    }
    if ($joined -match '(?m)^PERF final=\[(.*?)\] low_memory=\[(.*?)\]$') {
        $finalRaw = $Matches[1]
        if (!(Test-AllReady $finalRaw)) { $failures.Add("Not all sites Ready in final state: [$finalRaw]") }
    } else {
        $finalRaw = $null
        $failures.Add('Missing PERF final line')
    }
    $resumeValues = @()
    if ($joined -match '(?m)^PERF resume_ms=\[(.*?)\]$') {
        $resumeValues = @($Matches[1] -split ',' | ForEach-Object { [double]$_.Trim() })
        if ($resumeValues.Count -ne $siteCount) { $failures.Add("Expected $siteCount resume_ms samples, got $($resumeValues.Count)") }
        elseif (@($resumeValues | Where-Object { $_ -gt 200 }).Count -gt 0) {
            $failures.Add("Resume latency exceeded 200 ms: [$($Matches[1])]")
        }
    } else {
        $failures.Add('Missing PERF resume_ms line')
    }
    $lastMem = if ($memorySamples.Count -gt 0) { $memorySamples[$memorySamples.Count - 1] } else { $null }
    if ($MeasureRelease -and (!$afterRelease -or !$lastMem -or $afterRelease.processes -ge $lastMem.processes -or $afterRelease.commit_MiB -ge $lastMem.commit_MiB -or $lines -notcontains 'PERF reopened=whatsapp')) {
        $failures.Add('Release did not reduce process count and commit, or reopening failed')
    }
    $runReports.Add([pscustomobject]@{
        after_release = $afterRelease
        run = $iteration
        passed = ($failures.Count -eq 0)
        failures = @($failures)
        frame_ms = $frameMs
        shell_ms = $shellMs
        phases = $phasesRaw
        switch = $switchMetrics
        native = $nativeMetrics
        final_phases = $finalRaw
        resume_ms = $resumeValues
        memory_samples = @($memorySamples)
        within_ws_1200_mib_target = if ($lastMem) { $lastMem.ws_MiB -le 1228.8 } else { $false }
        within_private_ws_1200_mib_target = if ($lastMem) { $lastMem.private_ws_MiB -le 1228.8 } else { $false }
        raw_lines = @($lines)
    })
}
$overallPassed = (@($runReports | Where-Object { !$_.passed }).Count -eq 0)
$report = [pscustomobject]@{
    timestamp = (Get-Date).ToString('o')
    exe = (Resolve-Path -LiteralPath $Exe).Path
    sites = $siteCount
    environment = if ($env:SOCIALDECK_ENV_MODE -eq "shared") { "shared" } else { "isolated" }
    runs_requested = $Runs
    extended = [bool]$Extended
    passed = $overallPassed
    runs = @($runReports)
}
if ($ReportPath) {
    $parent = Split-Path -Parent $ReportPath
    if ($parent) { New-Item -ItemType Directory -Path $parent -Force | Out-Null }
    $report | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $ReportPath -Encoding UTF8
}
$failedRuns = @($runReports | Where-Object { !$_.passed })
Write-Output ("PERF report passed={0} runs={1} report={2}" -f $overallPassed, $runReports.Count, $ReportPath)
if (!$overallPassed) {
    $summary = ($failedRuns | ForEach-Object { "run $($_.run): $($_.failures -join '; ')" }) -join ' | '
    throw "Performance check failed: $summary"
}

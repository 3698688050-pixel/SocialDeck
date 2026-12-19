param(
    [string]$Exe = 'src-tauri/target/release/socialdeck.exe',
    [ValidateRange(1,10)][int]$Runs=1,
    [switch]$Extended
)
$ErrorActionPreference='Stop'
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
    Write-Output "PERF run=$iteration"
    $start.Environment['SOCIALDECK_PERF']=[DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds().ToString()
    $app=[Diagnostics.Process]::Start($start)
    try {
        $idle=$false
        while ($true) {
            $line=$app.StandardOutput.ReadLineAsync()
            if (!$line.Wait(145000)) {throw 'Benchmark timeout'}
            if ($null -eq $line.Result) {break}
            Write-Output $line.Result
            if ($line.Result -eq 'PERF idle') {
                $idle=$true
                $clock=[Diagnostics.Stopwatch]::StartNew()
                $delays=@(5,5,5)
                if ($Extended) { $delays+=30 }
                foreach($delay in $delays) {
                    Start-Sleep -Seconds $delay
                    # A helper process can exit while the two WMI queries are in flight.
                    try { $sample=Measure-SocialDeckTree $app.Id }
                    catch { Start-Sleep -Milliseconds 350; $sample=Measure-SocialDeckTree $app.Id }
                    Write-Output "$sample idle_ms=$($clock.ElapsedMilliseconds)"
                }
                $app.StandardInput.WriteLine('done')
            }
        }
        if (!$app.WaitForExit(12000) -or $app.ExitCode -ne 0 -or !$idle) {throw 'Benchmark failed'}
        if ([IO.File]::ReadAllText((Join-Path $root 'last-site')).Trim() -ne 'telegram') {throw 'Selection was not persisted'}
    } finally {
        if (!$app.HasExited){$app.Kill($true); $app.WaitForExit()}
        $app.Dispose()
        $item=Get-Item -LiteralPath $root
        if($item.FullName -eq $root -and !$item.LinkType -and $item.Name -eq "SocialDeck-smoke-$id") {
            Remove-Item -LiteralPath $item.FullName -Recurse -Force
        }
    }
}

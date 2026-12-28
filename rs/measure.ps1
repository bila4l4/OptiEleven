# Time to open and private memory of a program with a window: rs\measure.ps1 -Program <exe> [-Times 5]. It counts every process that
# the program starts, and closes only those. OptiEleven looks at Windows when it opens, so it only runs on a GitHub runner.
param([Parameter(Mandatory)][string]$Program, [int]$Times = 5, [int]$Rest = 8)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'only on a GitHub runner' }
$Program = (Resolve-Path $Program).Path

# the program and all that came from it, also what a process that already ended started
$script:Family = @{}
function Update-Family([datetime]$Since) {
    $all = @(Get-CimInstance Win32_Process | Where-Object { $_.CreationDate -ge $Since })
    do {
        $new = @($all | Where-Object { -not $Family.ContainsKey([int]$_.ProcessId) -and ($Family.ContainsKey([int]$_.ParentProcessId) -or $_.ExecutablePath -like "$(Split-Path $Program)\*") })
        foreach ($p in $new) { $Family[[int]$p.ProcessId] = $p.Name }
    } while ($new)
}
function Get-Median($Numbers) { $s = @($Numbers | Sort-Object); $s[[int][Math]::Floor($s.Count / 2)] }

$opened = @(); $memory = @(); $names = ''
foreach ($turn in 1..$Times) {
    $Family.Clear(); $since = (Get-Date).AddSeconds(-1); $clock = [Diagnostics.Stopwatch]::StartNew()
    $first = Start-Process $Program -PassThru
    $Family[$first.Id] = $first.Name
    $window = $null; $look = 0
    while (-not $window -and $clock.Elapsed.TotalSeconds -lt 60) {
        # most of the time only the ones already known: looking for new ones is slow
        if ($look++ % 10 -eq 9) { Update-Family $since }
        $window = Get-Process -Id @($Family.Keys) -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
        Start-Sleep -Milliseconds 20
    }
    if (-not $window) { throw "$Program did not open a window" }
    $opened += [int]$clock.ElapsedMilliseconds
    Start-Sleep $Rest
    Update-Family $since
    $alive = @(Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $Family.ContainsKey([int]$_.IDProcess) -and $_.IDProcess -ne 0 })
    $memory += [Math]::Round(($alive | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB, 1)
    $names = ($alive | ForEach-Object { "$($_.Name -replace '#\d+$') $([Math]::Round($_.WorkingSetPrivate / 1MB)) MB" }) -join ', '
    Get-Process -Id @($Family.Keys) -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep 2
}
"{0}: window in {1} ms ({2}); private memory {3} MB ({4}); last: {5}" -f (Get-Item $Program).VersionInfo.ProductVersion, (Get-Median $opened), ($opened -join ', '), (Get-Median $memory), ($memory -join ', '), $names

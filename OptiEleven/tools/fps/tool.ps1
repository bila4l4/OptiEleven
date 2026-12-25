# "Measure FPS" tool: records the game in front for a minute with PresentMon (Intel, MIT) and compares it with the time before.
# PresentMon reads the frame events Windows already emits; it does not touch the game. It is downloaded once, when the user agrees.

$FpsPm = @{
    Url  = 'https://github.com/GameTechDev/PresentMon/releases/download/v2.6.1/PresentMon-2.6.1-x64.exe'
    Hash = '809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a'
    File = 'PresentMon-2.6.1-x64.exe'
}
$FpsDelay = 10; $FpsSeconds = 60

# ---------- numbers (no window, tested in tests\Fps.Tests.ps1)
# frame times in ms of each process and swap chain. Columns are found by name: they change with the PresentMon version.
function Read-FrameCsv([string]$File) {
    $groups = @{}
    $sr = [IO.StreamReader]::new($File)
    try {
        $head = @(([string]$sr.ReadLine()).Split(','))
        $col = @{}; for ($i = 0; $i -lt $head.Count; $i++) { $col[$head[$i].Trim()] = $i }   # hashtable keys ignore case
        foreach ($n in 'Application', 'ProcessID', 'SwapChainAddress', 'MsBetweenPresents') { if (-not $col.ContainsKey($n)) { throw "PresentMon: no column $n" } }
        $a = $col['Application']; $p = $col['ProcessID']; $s = $col['SwapChainAddress']; $m = $col['MsBetweenPresents']; $u = $col['msGPUActive']   # $u: not every recording has it
        $inv = [Globalization.CultureInfo]::InvariantCulture; $ms = 0.0; $busy = 0.0
        while ($null -ne ($line = $sr.ReadLine())) {
            $f = $line.Split(',')
            if ($f.Count -ne $head.Count -or -not [double]::TryParse($f[$m], 'Float', $inv, [ref]$ms) -or $ms -le 0) { continue }
            $k = "$($f[$p])|$($f[$s])"
            $g = $groups[$k]
            if (-not $g) { $g = [pscustomobject]@{ Name = $f[$a]; ProcessId = [int]$f[$p]; Times = [Collections.Generic.List[double]]::new(); Gpu = 0.0 }; $groups[$k] = $g }
            $g.Times.Add($ms)
            if ($null -ne $u -and [double]::TryParse($f[$u], 'Float', $inv, [ref]$busy) -and $busy -gt 0) { $g.Gpu += $busy }
        }
    }
    finally { $sr.Dispose() }
    @($groups.Values)
}

# the game: what was in front most of the time. $Front: process id -> times seen in front. $Own: the panel, never the answer.
function Select-FrameApp($Groups, [hashtable]$Front, [int]$Own) {
    $top = $Front.GetEnumerator() | Sort-Object Value -Descending | Select-Object -First 1
    if ($top -and $top.Key -eq $Own) { return $null }
    $c = @($Groups | Where-Object { $_.ProcessId -ne $Own -and $_.Name -notin 'dwm.exe', 'explorer.exe' } | Sort-Object { $_.Times.Count } -Descending)
    $g = if ($top) { $c | Where-Object { $_.ProcessId -eq $top.Key } | Select-Object -First 1 }
    # Store apps draw in one process and their window belongs to another: then, the one that drew the most
    if ($g) { $g } else { $c | Select-Object -First 1 }
}

# average FPS, and the 1% low: the average of the slowest 1% of the frames, as FPS
function Get-FrameStats([double[]]$Times) {
    $sorted = [double[]]$Times.Clone(); [Array]::Sort($sorted); [Array]::Reverse($sorted)
    $n = [int][math]::Ceiling($sorted.Length * 0.01)
    $sum = 0.0; foreach ($t in $sorted) { $sum += $t }
    $slow = 0.0; for ($i = 0; $i -lt $n; $i++) { $slow += $sorted[$i] }
    [pscustomobject]@{ Fps = [math]::Round(1000 * $sorted.Length / $sum, 1); Low = [math]::Round(1000 * $n / $slow, 1); Seconds = [math]::Round($sum / 1000, 1); Frames = $sorted.Length }
}

# what holds the FPS back. $Gpu: % of the time the card was working on the game (0 = no data); $Hz: the refresh rates of the screens
function Get-FpsLimit([double]$Gpu, [double]$Fps, [double[]]$Hz) {
    if ($Gpu -le 0) { return '' }
    if ($Gpu -ge 90) { return 'gpu' }
    if (@($Hz | Where-Object { $_ -gt 1 -and [math]::Abs($Fps - $_) -le $_ * 0.02 }).Count) { return 'cap' }
    if ($Gpu -lt 80) { return 'cpu' }
    'even'
}
# with $Tip, also what to do about it
function Get-FpsLimitText([string]$Limit, $Gpu, [switch]$Tip) {
    $say = switch ($Limit) {
        'gpu' { 'Lo frena la gráfica: trabaja el {0}% del tiempo.', 'Para más FPS baja la resolución o las sombras, o activa DLSS, FSR o XeSS si el juego lo tiene.' }
        'cap' { 'Va a los Hz de tu pantalla: la gráfica trabaja el {0}% del tiempo.', 'El tope lo pone V-Sync o un límite de FPS. Para ver más hace falta una pantalla con más Hz.' }
        'cpu' { 'La gráfica va sobrada: trabaja el {0}% del tiempo.', 'Lo frena el procesador, la memoria o un límite de FPS del juego. Bajar los gráficos casi no ayudará: cierra programas y baja lo que carga al procesador, como la distancia de visión o la cantidad de gente.' }
        'even' { 'Gráfica y procesador van parejos: la gráfica trabaja el {0}% del tiempo.', 'No hay un freno claro.' }
        default { return '' }
    }
    $text = (T $say[0]) -f [int]$Gpu
    if ($Tip) { $text += ' ' + (T $say[1]) }
    $text
}

# processor time each program has used so far, in seconds. WMI also sees the protected ones, such as the antivirus.
function Get-CpuTimes {
    $t = @{}
    foreach ($p in Get-CimInstance Win32_Process -Property ProcessId, Name, KernelModeTime, UserModeTime -ErrorAction Stop) { $t["$($p.ProcessId)|$($p.Name)"] = ($p.KernelModeTime + $p.UserModeTime) / 1e7 }
    $t
}
# the three programs that used the most processor between two of those, in % of the whole processor. Not the game, nor what Windows needs to draw it.
function Get-BusyApps([hashtable]$Before, [hashtable]$After, [double]$Seconds, [int]$Cores, [string]$Game, [int]$Own) {
    $sum = @{}
    foreach ($k in $After.Keys) {
        $id, $name = $k -split '\|', 2
        if ($name -eq $Game -or [int]$id -eq $Own -or $name -in 'System Idle Process', 'System', 'dwm.exe', 'csrss.exe', 'audiodg.exe', 'WmiPrvSE.exe') { continue }
        $sum[$name] += [math]::Max(0, $After[$k] - [double]$Before[$k])   # not there before: it opened in between
    }
    @($sum.GetEnumerator() | ForEach-Object { [pscustomobject]@{ Name = $_.Key; Percent = [int][math]::Round(100 * $_.Value / ($Seconds * $Cores)) } } | Where-Object Percent -ge 2 | Sort-Object Percent -Descending | Select-Object -First 3)
}
function Get-BusyText($Busy) {
    $list = foreach ($b in $Busy) {
        if (-not $b.Name) { continue }
        $name = switch ($b.Name) { 'MsMpEng.exe' { T 'antivirus de Windows' } 'svchost.exe' { T 'servicios de Windows' } 'SearchIndexer.exe' { T 'búsqueda de Windows' } 'TiWorker.exe' { 'Windows Update' } default { $_ -replace '\.exe$', '' } }
        "$name $([int]$b.Percent)%"
    }
    if ($list) { (T 'Mientras jugabas, otros programas gastaban procesador: {0}.') -f ($list -join ', ') } else { '' }
}

# the worst seen so far of what makes a game stutter: how full the memory of its card is, how hot the card got and how little RAM was left.
# The card's memory only counts in a card of its own: the graphics inside the processor use the RAM, and theirs is always full
function Add-LoadSample([hashtable]$L) {
    $cards = @([GP.Gpu]::Read() | Sort-Object Memory -Descending)
    $hot = $cards | Where-Object Temperature | Select-Object -First 1
    if ($hot) { $L.Temp = [math]::Max([double]$L.Temp, $hot.Temperature) }
    $own = $cards | Where-Object { $_.Memory -and (Test-OwnCard $_.Name) } | Select-Object -First 1
    if ($own) {
        $used = (Get-CimInstance Win32_PerfRawData_GPUPerformanceCounters_GPUAdapterMemory -Filter "Name LIKE '$($own.Luid)%'" -Property DedicatedUsage | Measure-Object DedicatedUsage -Sum).Sum
        $L.Vram = [math]::Max([double]$L.Vram, [math]::Round(100 * $used / $own.Memory)); $L.VramGb = [math]::Round($own.Memory / 1GB)
    }
    $free = Get-FreeRam
    if ($free -gt 0 -and (-not $L.FreeGb -or $free / 1GB -lt $L.FreeGb)) { $L.FreeGb = [math]::Round($free / 1GB, 1) }
}
function Get-LoadText($M) {
    @(if ($M.Vram -ge 95) { (T 'La memoria de la gráfica se llenó ({0}% de {1} GB), y eso puede dar tirones: baja la calidad de las texturas.') -f [int]$M.Vram, [int]$M.VramGb }
      if ($null -ne $M.FreeGb -and $M.FreeGb -lt 1) { (T 'Casi no quedó memoria RAM libre ({0:N1} GB), y eso da tirones: cierra otros programas antes de jugar.') -f [double]$M.FreeGb }
      if ($M.Temp -ge 85) { (T 'La gráfica llegó a {0} °C, y tan caliente puede bajar su velocidad: quita el polvo y deja que le entre aire.') -f [int]$M.Temp }) -join "`n"
}

# change against the measurement before of the same game, in %. Under 3% it is called equal: two runs of the same thing differ by that much.
function Get-FpsChange([double]$Now, [double]$Before) {
    if ($Before -le 0) { return $null }
    $pct = [math]::Round(100 * ($Now - $Before) / $Before, 1)
    [pscustomobject]@{ Percent = $pct; Verdict = $(if ([math]::Abs($pct) -lt 3) { 'same' } elseif ($pct -gt 0) { 'better' } else { 'worse' }) }
}

function Read-FpsList([string]$File) {
    if (-not (Test-Path -LiteralPath $File -PathType Leaf)) { return @() }
    $raw = [IO.File]::ReadAllText($File) | ConvertFrom-Json
    @(@($raw) | Where-Object { $_ -and $_.Game -and $_.Fps -gt 0 })
}
function Save-FpsList([string]$File, [object[]]$List) {
    $json = if (@($List).Count) { ConvertTo-Json @($List | Select-Object Time, Game, Fps, Low, Seconds, Tweaks, Gpu, Limit, Busy, Vram, VramGb, FreeGb, Temp) -Depth 4 } else { '[]' }
    [IO.File]::WriteAllText("$File.tmp", $json, [Text.UTF8Encoding]::new($false))
    if (Test-Path -LiteralPath $File) { [IO.File]::Replace("$File.tmp", $File, [NullString]::Value) } else { [IO.File]::Move("$File.tmp", $File) }
}

# ---------- the recording (runs in the background; $P is shared with the window: Stage, Left, Cancel)
function Invoke-FpsCapture($A, $P) {
    $ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'
    $ok = { (Test-Path -LiteralPath $A.Exe) -and (Get-FileHash -LiteralPath $A.Exe -Algorithm SHA256).Hash -eq $A.Hash }
    if (-not (& $ok)) {
        $P.Stage = 'download'
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
        $new = "$($A.Exe).new"
        Invoke-WebRequest -Uri $A.Url -OutFile $new -UseBasicParsing -TimeoutSec 60
        if ((Get-FileHash -LiteralPath $new -Algorithm SHA256).Hash -ne $A.Hash) { Remove-Item -LiteralPath $new -Force; return @{ Error = 'hash' } }
        Move-Item -LiteralPath $new -Destination $A.Exe -Force
    }
    if ($P.Cancel) { return @{ Error = 'cancel' } }
    if (Test-Path -LiteralPath $A.Csv) { Remove-Item -LiteralPath $A.Csv -Force }
    $run = { param($Arguments)
        $si = [Diagnostics.ProcessStartInfo]::new($A.Exe, $Arguments)
        $si.UseShellExecute = $false; $si.CreateNoWindow = $true; $si.RedirectStandardError = $true; $si.WorkingDirectory = [Environment]::SystemDirectory
        [Diagnostics.Process]::Start($si) }
    $front = @{}; $cpu = $null; $load = @{}; $next = 0
    $proc = & $run "--output_file `"$($A.Csv)`" --v1_metrics --no_track_input --no_console_stats --session_name OptiEleven --stop_existing_session --delay $($A.Delay) --timed $($A.Seconds) --terminate_after_timed"
    try {
        $err = $proc.StandardError.ReadToEndAsync()
        $sw = [Diagnostics.Stopwatch]::StartNew(); $P.Stage = 'wait'; $end = $A.Delay + $A.Seconds
        while (-not $proc.WaitForExit(500)) {
            $t = $sw.Elapsed.TotalSeconds
            if ($P.Cancel -or $t -gt $end + 45) { break }
            # before the recording starts, so that reading it is not part of what is measured
            if (-not $cpu -and $t -ge $A.Delay - 2) { try { $cpu = Get-CpuTimes; $cpuAt = $sw.Elapsed.TotalSeconds } catch { $cpu = @{} } }
            if ($t -lt $A.Delay) { $P.Left = [math]::Ceiling($A.Delay - $t); continue }
            if ($P.Stage -eq 'wait') { $P.Stage = 'record'; [System.Media.SystemSounds]::Asterisk.Play() }
            $P.Left = [math]::Max(0, [math]::Ceiling($end - $t))
            if ($t -lt $end) { $id = [GP.Front]::ProcessId(); if ($id) { $front[$id] = 1 + $front[$id] } }
            if ($t -lt $end -and $t -ge $next) { $next = $t + 5; try { Add-LoadSample $load } catch {} }   # not more often: it costs ~30 ms of processor
        }
        if (-not $proc.HasExited) {
            # killed, it would leave its trace session open in Windows: it is asked to close it
            $stop = & $run '--session_name OptiEleven --terminate_existing_session'; [void]$stop.WaitForExit(10000); $stop.Dispose()
            if (-not $proc.WaitForExit(5000)) { $proc.Kill(); $proc.WaitForExit() }
            return @{ Error = $(if ($P.Cancel) { 'cancel' } else { 'timeout' }) }
        }
        [System.Media.SystemSounds]::Asterisk.Play()
        $P.Stage = 'read'
        $after = $null; if ($cpu.Count) { try { $after = Get-CpuTimes; $cpuSec = $sw.Elapsed.TotalSeconds - $cpuAt } catch {} }
        if ($proc.ExitCode) { return @{ Error = 'run'; Detail = "PresentMon $($proc.ExitCode): $($err.Result.Trim())" } }
        if (-not (Test-Path -LiteralPath $A.Csv)) { return @{ Error = 'nogame' } }   # it only writes the file when something draws
        $g = Select-FrameApp (Read-FrameCsv $A.Csv) $front $A.Own
        if (-not $g -or $g.Times.Count -lt 100) { return @{ Error = 'nogame' } }
        $s = Get-FrameStats $g.Times.ToArray()
        $gpu = [math]::Min(100, [math]::Round(100 * $g.Gpu / (1000 * $s.Seconds)))
        $hz = @(); try { $hz = @([GP.Display]::Read() | ForEach-Object Hz) } catch {}
        return @{ Game = $g.Name; Fps = $s.Fps; Low = $s.Low; Seconds = $s.Seconds; Gpu = $gpu; Limit = (Get-FpsLimit $gpu $s.Fps $hz)
            Busy = @(if ($after) { Get-BusyApps $cpu $after $cpuSec ([Environment]::ProcessorCount) $g.Name $A.Own })
            Vram = $load.Vram; VramGb = $load.VramGb; FreeGb = $load.FreeGb; Temp = $load.Temp }
    }
    finally { $proc.Dispose(); if (Test-Path -LiteralPath $A.Csv) { Remove-Item -LiteralPath $A.Csv -Force -ErrorAction SilentlyContinue } }
}

# ---------- the page
function Start-FpsCapture {
    if ($script:FpsRun) { $script:FpsRun.Cancel = $true; $script:FpsMeasure.IsEnabled = $false; return }   # the same button cancels
    if (-not (Confirm-Admin)) { return }
    if (-not $script:SecureOk) { Set-FpsNote 'La carpeta segura no se pudo proteger: no se puede medir ahora. Mira Actividad.' 'Red'; return }
    $exe = Join-Path $script:Secure $FpsPm.File
    if (-not (Test-Path -LiteralPath $exe)) {
        $msg = "Para medir hace falta PresentMon, un programa gratuito de Intel (1 MB). Se descarga una sola vez de github.com y se comprueba antes de usarlo.`n`n¿Descargarlo?"
        if ([Windows.MessageBox]::Show($window, (T $msg), 'OptiEleven', 'OKCancel', 'Question') -ne 'OK') { return }
    }
    $script:FpsRun = [hashtable]::Synchronized(@{ Stage = ''; Left = 0; Cancel = $false })
    $script:FpsMeasure.Content = T 'Cancelar'
    $fns = 'Read-FrameCsv', 'Select-FrameApp', 'Get-FrameStats', 'Get-FpsLimit', 'Get-CpuTimes', 'Get-BusyApps', 'Test-OwnCard', 'Get-FreeRam', 'Add-LoadSample', 'Invoke-FpsCapture' | ForEach-Object { "function $_ {`n$((Get-Item "function:$_").Definition)`n}" }
    $work = [scriptblock]::Create("param(`$A, `$P)`n$($fns -join "`n")`nInvoke-FpsCapture `$A `$P")
    $a = @{ Exe = $exe; Url = $FpsPm.Url; Hash = $FpsPm.Hash; Csv = (Join-Path $script:Secure 'fps.csv'); Delay = $FpsDelay; Seconds = $FpsSeconds; Own = $PID }
    Start-Bg $work @($a) -Progress $script:FpsRun -OnTick { param($P)
        switch ($P.Stage) {
            'download' { Set-FpsNote 'Descargando PresentMon...' }
            'wait' { Set-FpsNote ((T 'Cambia al juego. Empieza en {0} s y sonará un aviso.') -f $P.Left) 'Accent' }
            'record' { Set-FpsNote ((T 'Midiendo: quedan {0} s. Sigue jugando con normalidad.') -f $P.Left) 'Accent' }
            'read' { Set-FpsNote 'Calculando...' }
        }
    } -Done { param($r)
        $script:FpsRun = $null; $script:FpsMeasure.IsEnabled = $true; $script:FpsMeasure.Content = T 'Medir'
        Complete-FpsCapture $(if ($r) { $r[-1] })
    }
}

function Get-FpsError([string]$Code) {
    switch ($Code) {
        'cancel' { 'Medición cancelada.' }
        'nogame' { 'No se ha visto ningún juego en marcha. Pulsa Medir, cambia al juego y quédate en él hasta que suene el segundo aviso.' }
        'hash' { 'El archivo descargado no es el esperado: se ha borrado y no se ha usado.' }
        default { 'No se pudo medir. Mira Actividad para ver el motivo.' }
    }
}
# keeps it in the list and returns it
function Add-FpsResult($R) {
    $new = [pscustomobject]@{ Time = (Get-Date).ToString('s'); Game = $R.Game; Fps = $R.Fps; Low = $R.Low; Seconds = $R.Seconds; Tweaks = $script:AppliedCount; Gpu = $R.Gpu; Limit = $R.Limit; Busy = @($R.Busy); Vram = $R.Vram; VramGb = $R.VramGb; FreeGb = $R.FreeGb; Temp = $R.Temp }
    try { $list = @(@($new) + @(Read-FpsList $script:FpsFile) | Select-Object -First 50); Save-FpsList $script:FpsFile $list }
    catch { Write-Log "Medir FPS: $($_.Exception.Message)" 'WARN' }
    Write-Log "Medir FPS: $($R.Game), $($R.Fps) FPS de media y $($R.Low) en el 1% más lento." 'OK'
    $new
}
function Complete-FpsCapture($R) {
    if (-not $R) { Set-FpsNote 'No se pudo medir. Mira Actividad para ver el motivo.' 'Red'; return }
    if ($R.Error) {
        if ($R.Detail) { Write-Log $R.Detail 'WARN' }
        Set-FpsNote (Get-FpsError $R.Error) $(if ($R.Error -eq 'cancel') { 'Muted' } else { 'Red' }); return
    }
    [void](Add-FpsResult $R)
    Set-FpsNote ((T 'Medido: {0}.') -f $R.Game) 'Green'
    Update-FpsList
}

function Set-FpsNote([string]$Text, [string]$Brush = 'Muted') { $script:FpsNote.Text = (T $Text); $script:FpsNote.SetResourceReference($FgProp, $Brush); $script:FpsNote.Visibility = 'Visible' }

function New-FpsRow($M, $Before, [bool]$Newest) {
    $row = [Windows.Controls.Border]::new(); $row.Style = $window.FindResource('RuleRow')
    $g = New-Cols @('*', '110', '110', '150')
    $tx = [Windows.Controls.StackPanel]::new(); $tx.VerticalAlignment = 'Center'
    [void]$tx.Children.Add((New-Text ($M.Game -replace '\.exe$', '') 14.5 'Ink' 'SemiBold'))
    $when = try { ([datetime]$M.Time).ToString('g') } catch { '' }
    if ($null -ne $M.Tweaks) { $when += ' · ' + ((T '{0} ajustes') -f $M.Tweaks) }   # how many were on: tells which change made the difference
    if ($M.Temp) { $when += ' · ' + ((T 'gráfica a {0} °C') -f [int]$M.Temp) }
    [void]$tx.Children.Add((New-Text $when 13 'Muted'))
    $more = @((Get-FpsLimitText ([string]$M.Limit) $M.Gpu -Tip:$Newest), (Get-LoadText $M), (Get-BusyText $M.Busy) | Where-Object { $_ }) -join "`n"
    if ($more) {   # on a line of its own, as wide as the row
        foreach ($h in 1, 2) { $rd = [Windows.Controls.RowDefinition]::new(); $rd.Height = [Windows.GridLength]::Auto; $g.RowDefinitions.Add($rd) }
        $lt = New-Text $more 13 'Ink2'; $lt.Margin = '0,8,0,0'
        [Windows.Controls.Grid]::SetRow($lt, 1); [Windows.Controls.Grid]::SetColumnSpan($lt, 4); [void]$g.Children.Add($lt)
    }
    [void](Add-At $g $tx 0)
    $i = 1
    foreach ($v in @(@($M.Fps, 'FPS de media'), @($M.Low, '1% más lento'))) {
        $c = [Windows.Controls.StackPanel]::new(); $c.VerticalAlignment = 'Center'
        [void]$c.Children.Add((New-Text ('{0:N0}' -f [double]$v[0]) 20 'Ink' 'SemiBold')); [void]$c.Children.Add((New-Text $v[1] 12 'Muted'))
        [void](Add-At $g $c $i); $i++
    }
    $ch = if ($Before) { Get-FpsChange $M.Fps $Before.Fps }
    if ($ch) {
        $chip = switch ($ch.Verdict) {
            'better' { New-Chip ((T '{0:+0.#;-0.#}% que antes') -f $ch.Percent) 'GreenSoft' 'Green' }
            'worse' { New-Chip ((T '{0:+0.#;-0.#}% que antes') -f $ch.Percent) 'AmberSoft' 'Amber' }
            default { New-Chip 'Igual que antes' 'Paper3' 'Ink2' }
        }
        $chip.HorizontalAlignment = 'Right'
        [void](Add-At $g $chip 3)
    }
    $row.Child = $g
    $row
}

function Update-FpsList {
    $script:FpsList.Children.Clear()
    $list = @(); try { $list = @(Read-FpsList $script:FpsFile) } catch { Write-Log "Medir FPS: $($_.Exception.Message)" 'WARN' }
    $script:FpsClear.Visibility = if ($list.Count) { 'Visible' } else { 'Collapsed' }
    if (-not $list.Count) { [void]$script:FpsList.Children.Add((New-Text 'Aún no hay medidas.' 14 'Muted')); return }
    for ($i = 0; $i -lt $list.Count; $i++) {   # newest first: the one before is further down
        $before = $list | Select-Object -Skip ($i + 1) | Where-Object { $_.Game -eq $list[$i].Game } | Select-Object -First 1
        [void]$script:FpsList.Children.Add((New-FpsRow $list[$i] $before ($i -eq 0)))
    }
}

function New-FpsPage {
    $script:FpsFile = Join-Path $script:Secure 'fps.json'
    $root = [Windows.Controls.StackPanel]::new()
    $script:FpsMeasure = New-Btn $(if ($script:FpsRun) { 'Cancelar' } else { 'Medir' }) -Primary; $script:FpsMeasure.MinWidth = 96
    $script:FpsMeasure.Add_Click({ Start-FpsCapture })
    [void]$root.Children.Add((New-ActionRow 'pulse' 'Medir un juego' 'Abre el juego, pulsa Medir y vuelve a él. Se mide un minuto, sin tocar el juego.' $script:FpsMeasure))
    $script:FpsNote = New-Text '' 14 'Muted'; $script:FpsNote.Margin = '0,10,0,0'; $script:FpsNote.Visibility = 'Collapsed'
    try { [Windows.Automation.AutomationProperties]::SetLiveSetting($script:FpsNote, 'Polite') } catch {}   # .NET 4.7.1 and later
    [void]$root.Children.Add($script:FpsNote)
    $tip = New-Text 'Para comparar, mide la misma escena antes y después del cambio, con los mismos ajustes gráficos. Dos medidas iguales ya varían un poco, así que menos de un 3% cuenta como igual. Si un juego tiene antitrampas estricto, consulta antes sus normas.' 13.5 'Muted'
    $tip.Margin = '0,10,0,0'; [void]$root.Children.Add($tip)
    $head = New-Cols @('*', 'Auto'); [void](Add-At $head (New-Section 'Medidas') 0)
    $script:FpsClear = New-Btn 'Borrar medidas'; $script:FpsClear.VerticalAlignment = 'Bottom'; $script:FpsClear.Margin = '0,0,0,8'
    $script:FpsClear.Add_Click({
        if (-not (Confirm-Admin) -or -not $script:SecureOk) { return }
        if ([Windows.MessageBox]::Show($window, (T '¿Borrar todas las medidas? No se pueden recuperar.'), 'OptiEleven', 'OKCancel', 'Question') -ne 'OK') { return }
        try { Save-FpsList $script:FpsFile @() } catch { Write-Log "Medir FPS: $($_.Exception.Message)" 'WARN' }
        Update-FpsList
    })
    [void](Add-At $head $script:FpsClear 1)
    [void]$root.Children.Add($head)
    $script:FpsList = [Windows.Controls.StackPanel]::new(); [void]$root.Children.Add($script:FpsList)
    Update-FpsList
    $root
}

# "Network" module: DNS, latency and DNS cache (like Optimizer's DNS changer and ping)

$DnsPresets = @(
    @{ Id = 'auto'; Icon = 'house-line';       Name = 'Automático';  Note = 'Los del router o tu operador';       Servers = @() }
    @{ Id = 'cloudflare'; Icon = 'brand-cloudflare'; Name = 'Cloudflare';  Note = 'Rápido y sin registro de consultas'; Servers = @('1.1.1.1', '1.0.0.1', '2606:4700:4700::1111', '2606:4700:4700::1001') }
    @{ Id = 'google'; Icon = 'brand-google';     Name = 'Google';      Note = 'Estable en casi cualquier país';     Servers = @('8.8.8.8', '8.8.4.4', '2001:4860:4860::8888', '2001:4860:4860::8844') }
    @{ Id = 'quad9'; Icon = 'shield-check';      Name = 'Quad9';       Note = 'Bloquea dominios de malware';        Servers = @('9.9.9.9', '149.112.112.112', '2620:fe::fe', '2620:fe::9') }
)

function Get-ActiveAdapters {
    Get-NetAdapter -Physical -ErrorAction SilentlyContinue | Where-Object Status -eq 'Up' | ForEach-Object {
        $cfg = Get-NetIPConfiguration -InterfaceIndex $_.ifIndex -ErrorAction SilentlyContinue
        $dns = @((Get-DnsClientServerAddress -InterfaceIndex $_.ifIndex -AddressFamily IPv4 -ErrorAction SilentlyContinue).ServerAddresses)
        $static = $false
        try {
            $guid = $_.InterfaceGuid
            $ns = (Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\$guid" -Name NameServer -ErrorAction Stop).NameServer
            $static = [bool]$ns
        } catch {}
        [pscustomobject]@{ Index = $_.ifIndex; Name = $_.Name; Desc = $_.InterfaceDescription; Speed = $_.LinkSpeed
                           Gateway = $cfg.IPv4DefaultGateway.NextHop; Dns = $dns; Static = $static }
    }
}


function Update-NetInfo {
    # Get-NetAdapter and friends load CIM modules (a couple of seconds): in the background
    $script:NetInfo.Children.Clear()
    [void]$script:NetInfo.Children.Add((New-Loader (T 'Leyendo la conexión...')))
    $work = [scriptblock]::Create("function Get-ActiveAdapters {`n${function:Get-ActiveAdapters}`n}`n@(Get-ActiveAdapters)")
    Start-Bg $work @() { param($r) $script:NetAdapters = @($r | Where-Object { $_ }); Show-NetInfo }
}
function Show-NetInfo {
    $script:NetInfo.Children.Clear()
    [void]$script:NetInfo.Children.Add((New-Ruled))
    if (-not $script:NetAdapters) { [void]$script:NetInfo.Children.Add((New-Text 'No hay ningún adaptador de red conectado.' 14 'Muted')); return }
    foreach ($a in $script:NetAdapters) {
        $row = [Windows.Controls.Border]::new(); $row.Style = $window.FindResource('RuleRow')
        $g = New-Cols @('52', '*', 'Auto')
        $wifi = $a.Desc -match 'Wi-?Fi|Wireless|WLAN|802\.11'
        [void](Add-At $g (New-IconWell $(if ($wifi) { 'wifi-high' } else { 'plugs' })) 0)
        $sp = [Windows.Controls.StackPanel]::new()
        [void]$sp.Children.Add((New-Text $a.Name 15 'Ink' 'Medium'))
        $ds = New-Text $a.Desc 14 'Muted'; $ds.Margin = '0,2,0,0'; [void]$sp.Children.Add($ds)
        $meta = [Windows.Controls.WrapPanel]::new(); $meta.Margin = '0,8,0,0'
        [void]$meta.Children.Add((New-Chip $a.Speed 'Paper3' 'Ink2'))
        [void]$meta.Children.Add((New-Chip $(if ($a.Static) { 'DNS elegidos a mano' } else { 'DNS automáticos' }) 'Paper3' 'Ink2'))
        [void]$sp.Children.Add($meta)
        $dn = New-Mono ($(if ($a.Dns) { $a.Dns -join '   ' } else { 'sin DNS' })) 13 'Ink'; $dn.Margin = '0,8,0,0'; if (-not $script:Pro) { $dn.Visibility = 'Collapsed' }
        [void]$sp.Children.Add($dn)
        [void](Add-At $g $sp 1)
        $lat = [Windows.Controls.StackPanel]::new(); $lat.VerticalAlignment = 'Center'; $lat.Margin = '20,0,0,0'
        $l1 = New-Text 'Router' 13 'Muted'; $l1.HorizontalAlignment = 'Right'
        $script:NetGwLatency = New-Mono '-- ms' 22 'Ink'; $script:NetGwLatency.HorizontalAlignment = 'Right'
        [void]$lat.Children.Add($l1); [void]$lat.Children.Add($script:NetGwLatency)
        [void](Add-At $g $lat 2)
        $row.Child = $g
        [void]$script:NetInfo.Children.Add($row)
    }
}
function Invoke-NetLatency {
    # the pings (up to 1 s each) run in the background; each result shows up as soon as it arrives
    if ($script:NetPinging) { return }
    $gw = ($script:NetAdapters | Where-Object Gateway | Select-Object -First 1).Gateway
    $targets = @(, @('gw', $gw)) + @($DnsPresets | Where-Object { $_.Servers } | ForEach-Object { , @($_.Id, $_.Servers[0]) })
    foreach ($t in $targets) { $tb = if ($t[0] -eq 'gw') { $script:NetGwLatency } else { $script:NetLatency[$t[0]] }; if ($tb) { $tb.Text = (T '...') } }
    $script:NetPinging = $true
    $progress = [hashtable]::Synchronized(@{})
    Start-Bg -Work {
        param($A, $P)
        $targets = $A.Targets
        $ping = [System.Net.NetworkInformation.Ping]::new()
        foreach ($t in $targets) {
            $times = @()
            if ($t[1]) { for ($i = 0; $i -lt 4; $i++) { try { $r = $ping.Send($t[1], 1000); if ($r.Status -eq 'Success') { $times += $r.RoundtripTime } } catch {} } }
            $P[$t[0]] = if ($times) { [math]::Round(($times | Measure-Object -Average).Average) } else { -1 }
        }
    } -ArgList @(@{ Targets = $targets }) -Progress $progress -OnTick {
        param($P)
        foreach ($id in @($P.Keys)) {
            $tb = if ($id -eq 'gw') { $script:NetGwLatency } else { $script:NetLatency[$id] }
            if ($tb) { $tb.Text = T $(if ($P[$id] -ge 0) { "$($P[$id]) ms" } else { 'sin respuesta' }) }
        }
    } -Done { $script:NetPinging = $false; Write-Log 'Latencia medida (media de 4 pings).' 'OK' }
}
function Set-DnsPreset($Preset) {
    if (-not (Confirm-Admin)) { return }
    if (-not $script:NetAdapters) { return }
    Set-Busy $true
    try {
        $v4 = @($Preset.Servers | Where-Object { $_ -notlike '*:*' })
        $v6 = @($Preset.Servers | Where-Object { $_ -like '*:*' })
        $ok = @(); $bad = @(); $chg = @()
        # adapter by adapter: if one fails, the rest are still changed and the log says which one didn't
        foreach ($a in $script:NetAdapters) {
            # the servers it had (a Pi-hole, the company's DNS) go to the log and the history, so they can be put back
            $prev = if ($a.Static -and $a.Dns) { $a.Dns -join ' ' } else { 'automático' }
            Write-Log "DNS anterior en $($a.Name): $prev"
            try {
                if ($Preset.Servers.Count -eq 0) { Set-DnsClientServerAddress -InterfaceIndex $a.Index -ResetServerAddresses -ErrorAction Stop }
                else {
                    $hasV6 = [bool](Get-NetAdapterBinding -Name $a.Name -ComponentID ms_tcpip6 -ErrorAction SilentlyContinue | Where-Object Enabled)
                    $list = if ($hasV6) { $v4 + $v6 } else { $v4 }   # IPv6 only where IPv6 is enabled
                    Set-DnsClientServerAddress -InterfaceIndex $a.Index -ServerAddresses $list -ErrorAction Stop
                }
                $ok += $a.Name
                $chg += [ordered]@{ what = "DNS $($a.Name)"; before = $prev; after = $(if ($Preset.Servers.Count -eq 0) { 'automático' } else { $list -join ' ' }) }
            }
            catch { $bad += "$($a.Name) ($($_.Exception.Message.Trim()))" }
        }
        Clear-DnsClientCache -ErrorAction SilentlyContinue
        if ($ok) { Write-Log "DNS cambiado a $($Preset.Name) en: $($ok -join ', ')." 'OK' }
        if ($ok) { Add-History 'network' 'dns' "DNS cambiado a $($Preset.Name) en: $($ok -join ', ')." -Changes $chg }
        if ($bad) { Write-Log "No se pudo cambiar el DNS en: $($bad -join '; ')" 'ERROR' }
    }
    finally { Set-Busy $false; Update-NetInfo }
}

# ---------- speed test, with speed.cloudflare.com as the engine (the one behind its website)
$SpeedWork = {
    param($P)
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    [Net.ServicePointManager]::DefaultConnectionLimit = 32
    [Net.ServicePointManager]::Expect100Continue = $false
    $base = 'https://speed.cloudflare.com'
    try { $tr = [Net.WebClient]::new().DownloadString("$base/cdn-cgi/trace"); if ($tr -match 'colo=(\w+)') { $P.Colo = $Matches[1] } } catch { $P.Error = $_.Exception.Message; return }

    # latency: ping to the same Cloudflare server that runs the test; if the network blocks ping, HTTP response time
    $P.Phase = 'ping'; $times = @(); $server = $null; $loaded = [Collections.Generic.List[double]]::new()
    $icmp = [System.Net.NetworkInformation.Ping]::new()
    for ($i = 0; $i -lt 12; $i++) {
        try { $r = $icmp.Send('speed.cloudflare.com', 1500); if ($r.Status -eq 'Success') { $times += [double]$r.RoundtripTime; $server = $r.Address } } catch {}
        $P.Progress = ($i + 1) / 12 * 0.12
    }
    if ($times.Count -lt 4) {
        $times = @(); $server = $null
        for ($i = 0; $i -lt 12; $i++) {
            $sw = [Diagnostics.Stopwatch]::StartNew()
            try { $rq = [Net.HttpWebRequest]::Create("$base/__down?bytes=0"); $rq.Timeout = 5000; $rs = $rq.GetResponse(); $ms = $sw.Elapsed.TotalMilliseconds; $rs.Close(); if ($i -ge 2) { $times += $ms } } catch {}
        }
    }    if ($times) {
        $sorted = $times | Sort-Object; $P.Ping = [math]::Round($sorted[[int][math]::Floor($sorted.Count / 2)])
        $d = for ($i = 1; $i -lt $times.Count; $i++) { [math]::Abs($times[$i] - $times[$i - 1]) }
        $P.Jitter = [math]::Round(($d | Measure-Object -Average).Average, 1)
    }

    # download and upload: several connections at once for a few seconds, like the website does
    function Invoke-Phase([string]$Kind, [int]$Streams, [double]$Seconds, [double]$From, [double]$To) {
        $S = [hashtable]::Synchronized(@{ Stop = $false })
        $pool = [runspacefactory]::CreateRunspacePool(1, $Streams); $pool.Open()
        $worker = {
            param($S, $Key, $Kind, $Base)
            $buf = [byte[]]::new(65536); (New-Object Random).NextBytes($buf); $S[$Key] = [long]0
            while (-not $S.Stop) {
                try {
                    if ($Kind -eq 'down') {
                        $rq = [Net.HttpWebRequest]::Create("$Base/__down?bytes=50000000"); $rq.Timeout = 20000; $rq.ReadWriteTimeout = 5000
                        $rs = $rq.GetResponse(); $st = $rs.GetResponseStream()
                        while (-not $S.Stop) { $n = $st.Read($buf, 0, $buf.Length); if ($n -le 0) { break }; $S[$Key] += $n }
                        $rs.Close()
                    }
                    else {
                        $len = 8MB
                        $rq = [Net.HttpWebRequest]::Create("$Base/__up"); $rq.Method = 'POST'; $rq.Timeout = 20000; $rq.ReadWriteTimeout = 5000; $rq.ContentLength = $len
                        $rq.AllowWriteStreamBuffering = $false; $rq.ContentType = 'application/octet-stream'
                        $st = $rq.GetRequestStream(); $sent = 0
                        while ($sent -lt $len -and -not $S.Stop) { $c = [math]::Min($buf.Length, $len - $sent); $st.Write($buf, 0, $c); $sent += $c; $S[$Key] += $c }
                        $st.Close(); if (-not $S.Stop) { $rq.GetResponse().Close() } else { $rq.Abort() }
                    }
                } catch { Start-Sleep -Milliseconds 100 }
            }
        }
        $runs = for ($k = 0; $k -lt $Streams; $k++) { $ps = [powershell]::Create(); $ps.RunspacePool = $pool; [void]$ps.AddScript($worker).AddArgument($S).AddArgument("b$k").AddArgument($Kind).AddArgument($base); @{ Ps = $ps; H = $ps.BeginInvoke() } }
        $sum = { $t = [long]0; foreach ($k in 0..($Streams - 1)) { if ($S.ContainsKey("b$k")) { $t += $S["b$k"] } }; $t }
        $sw = [Diagnostics.Stopwatch]::StartNew(); $warm = 1.5; $b0 = $null; $lastB = 0; $lastT = 0.0; $live = 0.0
        while ($sw.Elapsed.TotalSeconds -lt $Seconds) {
            $wait = 250
            if ($server) {   # the ping while the connection is busy; the first moments, still filling up, don't count
                try { $r = $icmp.Send($server, 1000); if ($r.Status -eq 'Success') { $wait = 250 - $r.RoundtripTime; if ($sw.Elapsed.TotalSeconds -gt $warm) { $loaded.Add($r.RoundtripTime) } } else { $wait = 0 } } catch {}
            }
            if ($wait -gt 0) { Start-Sleep -Milliseconds $wait }
            $t = $sw.Elapsed.TotalSeconds; $b = & $sum
            if ($null -eq $b0 -and $t -ge $warm) { $b0 = $b; $t0 = $t }
            $inst = if ($t -gt $lastT) { ($b - $lastB) * 8 / 1e6 / ($t - $lastT) } else { 0 }
            $live = if ($live -eq 0) { $inst } else { $live * 0.7 + $inst * 0.3 }
            $lastB = $b; $lastT = $t
            $P["Live$Kind"] = [math]::Round($live, 1); $P.Progress = $From + ($To - $From) * ($t / $Seconds)
        }
        $bEnd = & $sum; $tEnd = $sw.Elapsed.TotalSeconds
        $S.Stop = $true
        foreach ($r in $runs) { try { [void]$r.Ps.EndInvoke($r.H) } catch {}; $r.Ps.Dispose() }
        $pool.Close()
        if ($null -eq $b0) { $b0 = 0; $t0 = 0 }
        [math]::Round(($bEnd - $b0) * 8 / 1e6 / [math]::Max(0.5, $tEnd - $t0), 1)
    }
    $P.Phase = 'down'; $P.Down = Invoke-Phase 'down' 6 10 0.12 0.58
    $busyDown = @($loaded | Sort-Object); $loaded.Clear()
    $P.Phase = 'up';   $up = Invoke-Phase 'up' 4 9 0.58 1.0
    $busyUp = @($loaded | Sort-Object)
    # the worse of the two medians; with only a few answers there is nothing to say
    $P.Busy = @($busyDown, $busyUp | Where-Object { $_.Count -ge 5 } | ForEach-Object { $_[[int][math]::Floor($_.Count / 2)] } | Sort-Object)[-1]
    $P.Up = $up
    $P.Phase = 'done'; $P.Progress = 1.0
}

# how much the ping rises while the connection is busy (bufferbloat); the limits are those of the Waveform test: 30 and 60 ms
function Get-BusyPingText($Idle, $Busy) {
    if ($null -eq $Idle -or $null -eq $Busy) { return '' }
    $up = [int][math]::Max(0, $Busy - $Idle)
    $first = (T 'Ping con la conexión ocupada: {0} ms (+{1}).') -f [int]$Busy, $up
    $then = if ($up -lt 30) { T 'Bien: descargar mientras juegas apenas se nota.' }
    elseif ($up -lt 60) { T 'Sube un poco: en juegos rápidos puede notarse si alguien descarga a la vez.' }
    else { T 'Sube mucho: si alguien descarga o sube archivos, los juegos en línea pueden dar tirones. Se arregla en el router, activando SQM o QoS, o limitando la velocidad de las descargas.' }
    "$first $then"
}

function Start-SpeedTest {
    if ($script:SpeedRunning) { return }
    $script:SpeedRunning = $true
    $script:SpeedBtn.IsEnabled = $false
    foreach ($k in 'Down', 'Up', 'Ping', 'Jitter') { $script:SpeedVals[$k].Text = '--' }
    $script:SpeedPhase.Text = (T 'Conectando con Cloudflare...'); $script:SpeedBusy.Visibility = 'Collapsed'
    $P = [hashtable]::Synchronized(@{ Phase = 'start'; Progress = 0.0 })
    Start-Bg -Work $SpeedWork -Progress $P -OnTick {
        param($P)
        $script:SpeedBar.Width = [math]::Max([double]0, [math]::Min([double]1, [double]$P.Progress)) * $script:SpeedTrack.ActualWidth
        if ($null -ne $P.Ping) { $script:SpeedVals.Ping.Text = "$($P.Ping)"; $script:SpeedVals.Jitter.Text = "$($P.Jitter)" }
        switch ($P.Phase) {
            'ping' { $script:SpeedPhase.Text = (T 'Midiendo la latencia...') }
            'down' { $script:SpeedPhase.Text = (T 'Midiendo la descarga...'); if ($P.Livedown) { $script:SpeedVals.Down.Text = '{0:N0}' -f $P.Livedown } }
            'up'   { $script:SpeedPhase.Text = (T 'Midiendo la subida...'); if ($null -ne $P.Down) { $script:SpeedVals.Down.Text = '{0:N0}' -f $P.Down }; if ($P.Liveup) { $script:SpeedVals.Up.Text = '{0:N0}' -f $P.Liveup } }
        }
        if ($P.Colo) { $script:SpeedServer.Text = (T "Servidor de Cloudflare en $($P.Colo)") }
    } -Done {
        $script:SpeedRunning = $false; $script:SpeedBtn.IsEnabled = $true
        $P = $script:SpeedLast
    }
    $script:SpeedLast = $P
    $script:SpeedDoneWatch = $P
    $script:SpeedFinish = New-Timer 0.3 {
        $P = $script:SpeedDoneWatch
        if ($P.Error) { $script:SpeedFinish.Stop(); $script:SpeedPhase.Text = (T "No se pudo conectar: $($P.Error)"); return }
        if ($P.Phase -ne 'done' -or $null -eq $P.Up) { return }
        $script:SpeedFinish.Stop()
        $script:SpeedVals.Down.Text = '{0:N0}' -f $P.Down; $script:SpeedVals.Up.Text = '{0:N0}' -f $P.Up
        $script:SpeedPhase.Text = (T "Listo a las $((Get-Date).ToString('HH:mm')).")
        $busy = Get-BusyPingText $P.Ping $P.Busy
        if ($busy) { $script:SpeedBusy.Text = $busy; $script:SpeedBusy.Visibility = 'Visible' }
        Write-Log "Test de velocidad: $($P.Down) Mbps de bajada, $($P.Up) Mbps de subida, $($P.Ping) ms de ping." 'OK'
    }
    $script:SpeedFinish.Start()
}

function New-SpeedTestCard {
    $card = [Windows.Controls.Border]::new(); $card.CornerRadius = 8; $card.Padding = '20,18'; $card.Margin = '0,0,0,18'; $card.BorderThickness = 1
    $card.SetResourceReference([Windows.Controls.Border]::BackgroundProperty, 'Glass'); $card.SetResourceReference([Windows.Controls.Border]::BorderBrushProperty, 'GlassEdge')
    $sp = [Windows.Controls.StackPanel]::new()
    $top = New-Cols @('Auto', '*', 'Auto')
    $w = [Windows.Controls.Border]::new(); $w.Width = 48; $w.Height = 48; $w.CornerRadius = 8; $w.VerticalAlignment = 'Center'
    $w.SetResourceReference([Windows.Controls.Border]::BackgroundProperty, 'AccentSoft')
    $wi = New-Icon 'gauge' 22 'Accent'; $wi.HorizontalAlignment = 'Center'; $w.Child = $wi
    [void](Add-At $top $w 0)
    $tx = [Windows.Controls.StackPanel]::new(); $tx.Margin = '16,0,16,0'; $tx.VerticalAlignment = 'Center'
    $h = New-Text 'Test de velocidad' 20 'Ink' 'SemiBold'; $h.FontFamily = $window.FindResource('Display')
    $script:SpeedServer = New-Text 'Con el motor de speed.cloudflare.com. Gasta entre 100 y 500 MB de datos.' 13.5 'Ink2'; $script:SpeedServer.Margin = '0,4,0,0'
    [void]$tx.Children.Add($h); [void]$tx.Children.Add($script:SpeedServer)
    [void](Add-At $top $tx 1)
    $script:SpeedBtn = New-Btn 'Iniciar test' -Primary; $script:SpeedBtn.MinHeight = 36; $script:SpeedBtn.Padding = '20,0'; $script:SpeedBtn.VerticalAlignment = 'Center'
    $script:SpeedBtn.Add_Click({ Start-SpeedTest })
    [void](Add-At $top $script:SpeedBtn 2)
    [void]$sp.Children.Add($top)

    $grid = New-Cols @('*', '*', '*', '*'); $grid.Margin = '0,20,0,0'
    $script:SpeedVals = @{}
    $i = 0
    foreach ($m in @(@('Down', 'arrow-circle-down', 'Descarga', 'Mbps', 'Cat-Juegos'), @('Up', 'arrow-circle-up', 'Subida', 'Mbps', 'Cat-Interfaz'), @('Ping', 'pulse', 'Ping', 'ms', 'Cat-Latencia'), @('Jitter', 'wave-sine', 'Jitter', 'ms', 'Cat-Servicios'))) {
        $cell = [Windows.Controls.Border]::new(); $cell.CornerRadius = 4; $cell.Padding = '16,12'; $cell.Margin = $(if ($i -lt 3) { '0,0,10,0' } else { '0' })
        $cell.SetResourceReference([Windows.Controls.Border]::BackgroundProperty, 'Subtle')
        $cs = [Windows.Controls.StackPanel]::new()
        $hd = [Windows.Controls.StackPanel]::new(); $hd.Orientation = 'Horizontal'
        $ic = New-Icon $m[1] 16 'Ink2'; $ic.Margin = '0,0,8,0'; [void]$hd.Children.Add($ic)
        [void]$hd.Children.Add((New-Text $m[2] 13 'Ink2' 'SemiBold'))
        [void]$cs.Children.Add($hd)
        $vr = [Windows.Controls.StackPanel]::new(); $vr.Orientation = 'Horizontal'; $vr.Margin = '0,6,0,0'
        $v = New-Text '--' 24 'Ink' 'SemiBold'; $v.FontFamily = $window.FindResource('Display'); $v.TextWrapping = 'NoWrap'
        $u = New-Text $m[3] 13 'Muted'; $u.VerticalAlignment = 'Bottom'; $u.Margin = '6,0,0,5'
        [void]$vr.Children.Add($v); [void]$vr.Children.Add($u)
        [void]$cs.Children.Add($vr)
        $cell.Child = $cs
        [void](Add-At $grid $cell $i); $i++
        $script:SpeedVals[$m[0]] = $v
    }
    [void]$sp.Children.Add($grid)
    $script:SpeedTrack = [Windows.Controls.Border]::new(); $script:SpeedTrack.Height = 4; $script:SpeedTrack.CornerRadius = 2; $script:SpeedTrack.Margin = '0,16,0,0'
    $script:SpeedTrack.SetResourceReference([Windows.Controls.Border]::BackgroundProperty, 'Paper3')
    $script:SpeedBar = [Windows.Controls.Border]::new(); $script:SpeedBar.Height = 4; $script:SpeedBar.CornerRadius = 2; $script:SpeedBar.HorizontalAlignment = 'Left'; $script:SpeedBar.Width = 0
    $script:SpeedBar.SetResourceReference([Windows.Controls.Border]::BackgroundProperty, 'Accent')
    $script:SpeedTrack.Child = $script:SpeedBar
    [void]$sp.Children.Add($script:SpeedTrack)
    $script:SpeedPhase = New-Text 'Pulsa Iniciar test. Cierra descargas y streaming para que el resultado sea real.' 13 'Muted'; $script:SpeedPhase.Margin = '0,8,0,0'
    [void]$sp.Children.Add($script:SpeedPhase)
    $script:SpeedBusy = New-Text '' 14 'Ink2'; $script:SpeedBusy.Margin = '0,8,0,0'; $script:SpeedBusy.Visibility = 'Collapsed'
    [void]$sp.Children.Add($script:SpeedBusy)
    $card.Child = $sp
    $card
}

# ---------- lag test: pings the router and the internet at the same time, to tell in which of the two stretches packets are lost
$LagWork = {
    param($A, $P)
    $router = [Collections.Generic.List[double]]::new(); $net = [Collections.Generic.List[double]]::new()
    $pr = [Net.NetworkInformation.Ping]::new(); $pn = [Net.NetworkInformation.Ping]::new()
    $sw = [Diagnostics.Stopwatch]::StartNew()
    # five a second for 20 seconds; when they are lost each one takes a whole second, so there are fewer
    for ($i = 0; $i -lt 100 -and $sw.Elapsed.TotalSeconds -lt 25; $i++) {
        $P.Left = [math]::Max(0, [math]::Ceiling(20 - $sw.Elapsed.TotalSeconds)); $t0 = $sw.ElapsedMilliseconds
        $tr = $tn = $null
        try { if ($A.Gateway) { $tr = $pr.SendPingAsync($A.Gateway, 1000) } } catch {}
        try { $tn = $pn.SendPingAsync('1.1.1.1', 1000) } catch {}
        foreach ($x in @($tr, $router), @($tn, $net)) {
            if (-not $x[0]) { continue }
            $ms = -1; try { if ($x[0].Wait(2000) -and "$($x[0].Result.Status)" -eq 'Success') { $ms = $x[0].Result.RoundtripTime } } catch {}
            $x[1].Add($ms)
        }
        $rest = 200 - ($sw.ElapsedMilliseconds - $t0); if ($rest -gt 0) { Start-Sleep -Milliseconds $rest }
    }
    @{ Router = $router.ToArray(); Net = $net.ToArray() }
}

# -1 = lost. High is the 95th percentile: what the bad moments look like, without a single odd ping deciding it
function Get-LagStats([double[]]$Times) {
    $ok = @($Times | Where-Object { $_ -ge 0 } | Sort-Object)
    $s = [pscustomobject]@{ Sent = @($Times).Count; Answers = $ok.Count; Loss = 0.0; Ping = $null; High = $null; Bad = $false }
    if ($s.Sent) { $s.Loss = [math]::Round(100 * ($s.Sent - $ok.Count) / $s.Sent, 1) }
    if ($ok.Count) {
        $s.Ping = $ok[[int][math]::Floor(($ok.Count - 1) / 2)]; $s.High = $ok[[int][math]::Floor(($ok.Count - 1) * 0.95)]
        $s.Bad = $s.Loss -ge 2 -or ($s.High - $s.Ping) -ge 30   # one lost ping in a hundred is chance
    }
    $s
}
# where the trouble is. A router can answer pings late and still pass the traffic well, so it only counts when the internet fails too
function Get-LagVerdict($Router, $Net, [bool]$Wifi) {
    if (-not $Net.Answers) {
        if ($Router.Answers) { return @{ State = 'warn'; Text = 'El router responde, pero internet no: no hay conexión o tu red bloquea el ping.' } }
        return @{ State = 'warn'; Text = 'No responde nadie: no hay conexión o tu red bloquea el ping.' }
    }
    if (-not $Net.Bad) { return @{ State = 'ok'; Text = 'Tu conexión va estable: si un juego da tirones en línea, mira el servidor del juego o los FPS.' } }
    if (-not $Router.Answers) { return @{ State = 'warn'; Text = 'Hay cortes, pero tu router no contesta al ping: no se puede saber si están en tu casa o fuera.' } }
    if (-not $Router.Bad) { return @{ State = 'warn'; Text = 'En tu casa va bien: los cortes están fuera, en tu operador o más allá. Repítelo a otra hora y, si sigue igual, enséñale estos números a tu operador.' } }
    if ($Wifi) { return @{ State = 'warn'; Text = 'Los cortes empiezan en tu casa, entre el PC y el router. Con Wi-Fi es lo más habitual: prueba con cable, acércate al router o usa la banda de 5 GHz.' } }
    @{ State = 'warn'; Text = 'Los cortes empiezan en tu casa, entre el PC y el router: prueba con otro cable o en otro puerto del router.' }
}
function Get-LagLine([string]$Name, $S) {
    if (-not $S.Answers) { return (T '{0}: sin respuesta') -f $Name }
    (T '{0}: {1} ms, en los peores momentos {2} ms, {3}% perdido') -f $Name, $S.Ping, $S.High, $S.Loss
}

function Start-LagTest {
    if ($script:LagRunning) { return }
    $script:LagRunning = $true; $script:LagBtn.IsEnabled = $false
    $script:LagOut.Visibility = 'Visible'; $script:LagLines.Text = ''; $script:LagSays.Text = ''
    $gw = $script:NetAdapters | Where-Object Gateway | Select-Object -First 1
    $script:LagWifi = [bool]($gw.Desc -match 'Wi-?Fi|Wireless|WLAN|802\.11')
    Start-Bg -Work $LagWork -ArgList @(@{ Gateway = [string]@($gw.Gateway)[0] }) -Progress ([hashtable]::Synchronized(@{ Left = 20 })) -OnTick {
        param($P)
        $script:LagLines.Text = (T 'Midiendo: quedan {0} s. No descargues nada mientras tanto.') -f $P.Left
    } -Done {
        param($r)
        $script:LagRunning = $false; $script:LagBtn.IsEnabled = $true
        $r = @($r | Where-Object { $_ })[-1]
        if (-not $r) { $script:LagLines.Text = T 'No se pudo medir. Mira Actividad para ver el motivo.'; return }
        $router = Get-LagStats $r.Router; $net = Get-LagStats $r.Net
        $lines = @((Get-LagLine (T 'Router') $router), (Get-LagLine 'Internet (1.1.1.1)' $net))
        $script:LagLines.Text = $lines -join "`n"
        $v = Get-LagVerdict $router $net $script:LagWifi
        $script:LagSays.Text = T $v.Text; $script:LagSays.SetResourceReference($FgProp, $(if ($v.State -eq 'ok') { 'Green' } else { 'Amber' }))
        Write-Log ((T 'Prueba de lag: {0}') -f ($lines -join '; ')) 'OK'
    }
}

function New-NetworkPage {
    $root = [Windows.Controls.StackPanel]::new()
    $script:NetLatency = @{}
    [void]$root.Children.Add((New-SpeedTestCard))
    $script:LagBtn = New-Btn 'Medir'; $script:LagBtn.MinWidth = 96; $script:LagBtn.IsEnabled = -not $script:LagRunning
    $script:LagBtn.Add_Click({ Start-LagTest })
    [void]$root.Children.Add((New-ActionRow 'pulse' 'Prueba de lag' 'Mira durante 20 segundos si se pierden datos, y si es en tu casa o fuera de ella.' $script:LagBtn))
    $script:LagLines = New-Text '' 14 'Ink2'; $script:LagSays = New-Text '' 14 'Ink' 'Medium'; $script:LagSays.Margin = '0,6,0,0'
    $script:LagOut = [Windows.Controls.StackPanel]::new(); $script:LagOut.Margin = '0,10,0,4'
    if (-not $script:LagRunning) { $script:LagOut.Visibility = 'Collapsed' }
    try { [Windows.Automation.AutomationProperties]::SetLiveSetting($script:LagSays, 'Polite') } catch {}   # .NET 4.7.1 and later
    [void]$script:LagOut.Children.Add($script:LagLines); [void]$script:LagOut.Children.Add($script:LagSays); [void]$root.Children.Add($script:LagOut)

    $bar = New-Cols @('*', 'Auto'); $bar.Margin = '0,14,0,16'
    $t = New-Text 'Cambiar de DNS no baja el ping del juego: acelera la búsqueda de servidores y la carga de webs y launchers.' 14 'Muted'
    $t.VerticalAlignment = 'Center'; $t.Margin = '0,0,16,0'
    [void](Add-At $bar $t 0)
    $btns = [Windows.Controls.StackPanel]::new(); $btns.Orientation = 'Horizontal'
    $bFlush = New-Btn 'Vaciar caché DNS'; $bFlush.Margin = '0,0,8,0'
    $bFlush.Add_Click({ if (-not (Confirm-Admin)) { return }; $o = ipconfig /flushdns 2>&1
        # ipconfig doesn't throw: its exit code says whether it worked (Dnscache stopped or disabled by policy)
        if ($LASTEXITCODE -eq 0) { Write-Log 'Caché DNS vaciada.' 'OK' }
        else { Write-Log "No se pudo vaciar la caché DNS: $(@($o | ForEach-Object { "$_".Trim() } | Where-Object { $_ }) | Select-Object -Last 1)" 'WARN' } })
    $bLat = New-Btn 'Medir latencia' -Primary
    $bLat.Add_Click({ Invoke-NetLatency })
    [void]$btns.Children.Add($bFlush); [void]$btns.Children.Add($bLat)
    [void](Add-At $bar $btns 1)
    [void]$root.Children.Add($bar)

    $script:NetInfo = [Windows.Controls.StackPanel]::new()
    [void]$root.Children.Add($script:NetInfo)
    Update-NetInfo

    [void]$root.Children.Add((New-Section 'Servidores DNS'))
    $cols = @('52', '*', '170', '90', 'Auto')
    $hdr = New-Cols $cols; $hdr.Margin = '0,0,0,8'
    $h1 = New-Text 'Servicio' 13 'Muted' 'Medium'; [void](Add-At $hdr $h1 1)
    $h2 = New-Text 'Direcciones' 13 'Muted' 'Medium'; [void](Add-At $hdr $h2 2)
    $h3 = New-Text 'Latencia' 13 'Muted' 'Medium'; $h3.TextAlignment = 'Right'; [void](Add-At $hdr $h3 3)
    [void]$root.Children.Add($hdr)
    [void]$root.Children.Add((New-Ruled))
    for ($i = 0; $i -lt $DnsPresets.Count; $i++) {
        $p = $DnsPresets[$i]
        $row = [Windows.Controls.Border]::new(); $row.Style = $window.FindResource('RuleRow')
        $g = New-Cols $cols
        [void](Add-At $g (New-IconWell $p.Icon) 0)
        $sp = [Windows.Controls.StackPanel]::new(); $sp.VerticalAlignment = 'Center'
        [void]$sp.Children.Add((New-Text $p.Name 15 'Ink' 'Medium'))
        $nt = New-Text $p.Note 14 'Muted'; $nt.Margin = '0,2,0,0'; [void]$sp.Children.Add($nt)
        [void](Add-At $g $sp 1)
        $ip = New-Mono $(if ($p.Servers) { "$($p.Servers[0])`n$($p.Servers[1])" } else { 'los del router' }) 13 'Ink'; $ip.VerticalAlignment = 'Center'
        [void](Add-At $g $ip 2)
        $lt = New-Mono $(if ($p.Servers) { '-- ms' } else { '' }) 15 'Ink'; $lt.VerticalAlignment = 'Center'; $lt.TextAlignment = 'Right'
        if ($p.Servers) { $script:NetLatency[$p.Id] = $lt }
        [void](Add-At $g $lt 3)
        $b = New-Btn 'Usar este'; $b.Tag = $i; $b.Margin = '20,0,0,0'; $b.VerticalAlignment = 'Center'
        if (-not $script:IsAdmin) { $b.IsEnabled = $false; $b.ToolTip = (T 'Necesita permisos de administrador') }
        $b.Add_Click({ param($src, $e) Set-DnsPreset $DnsPresets[[int]$src.Tag] })
        [void](Add-At $g $b 4)
        $row.Child = $g
        [void]$root.Children.Add($row)
    }
    $root
}

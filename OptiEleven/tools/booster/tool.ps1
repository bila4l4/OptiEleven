# "Game Booster" module (idea from Razer Cortex / Hone): before playing it closes apps and pauses services;
# afterwards it puts everything back. The state is saved in boost.json, so it can be restored even if the panel closes.

. (Join-Path $PSScriptRoot 'engine.ps1')

# What the user marks is remembered by name, for the next session and for the Boost window of the clock icon (launcher\Tray.cs reads and
# writes the same file). One "name=1" or "name=0" per line: it only picks from the tables of engine.ps1, never anything else.
function Get-BoostChoicePath { Join-Path $env:LOCALAPPDATA 'OptiEleven\boost.txt' }
function Get-BoostChoice {
    $h = @{}
    try { foreach ($l in [IO.File]::ReadAllLines((Get-BoostChoicePath))) { if ($l -match '\A([^=]+)=([01])\z') { $h[$Matches[1]] = $Matches[2] -eq '1' } } } catch {}   # nothing saved yet
    $h
}
function Save-BoostChoice([string]$Name, [bool]$On) {
    $p = Get-BoostChoicePath; $dir = Split-Path $p; $h = Get-BoostChoice; $h[$Name] = $On
    try {
        [void][IO.Directory]::CreateDirectory($dir)
        # the panel may run as administrator: never write through a link that another program planted here
        foreach ($x in $dir, $p) { if (([IO.File]::Exists($x) -or [IO.Directory]::Exists($x)) -and ([IO.File]::GetAttributes($x) -band [IO.FileAttributes]::ReparsePoint)) { throw "Refused: $x is a link" } }
        [IO.File]::WriteAllLines($p, [string[]]@($h.Keys | Sort-Object | ForEach-Object { "$_=$([int]$h[$_])" }))
    }
    catch { Write-Log 'No se pudo guardar tu elección.' 'WARN' }
}
function New-BoostSwitch([string]$Name, [bool]$Default, [hashtable]$Choice) {
    $sw = New-Switch; $sw.IsChecked = if ($Choice.ContainsKey($Name)) { $Choice[$Name] } else { $Default }
    $sw.Uid = $Name; $sw.Add_Click({ param($s) Save-BoostChoice $s.Uid ([bool]$s.IsChecked) })
    $sw
}

# the only button of the page: closes, pauses and frees what is marked below. Nothing of the disk is deleted here
function Start-Boost {
    if (-not (Confirm-Admin)) { return }
    if (-not (Test-BoostReady)) { return }
    $msg = "Se van a cerrar las apps marcadas abajo: guarda antes lo que tengas a medias.`n`nTambién se pausan los servicios marcados y, si está marcado, la energía pasa al máximo. Al acabar de jugar, pulsa «Terminar y restaurar» y todo vuelve."
    if ([Windows.MessageBox]::Show($window, (T $msg), 'OptiEleven', 'OKCancel', 'Question') -ne 'OK') { return }
    foreach ($v in $script:BoostSteps.Values) { $v.Text = '...'; $v.SetResourceReference($FgProp, 'Muted') }
    Start-PanelJob 'Invoke-Boost' (Get-BoostSelection) 'booster' -Title 'Preparando el PC para jugar' -Done {
        param($r)
        if ($r) { $script:BoostSteps.Ram.Text = '+' + (Format-Size $r.Ram); $script:BoostSteps.Apps.Text = "$($r.Apps)"; $script:BoostSteps.Svc.Text = "$($r.Services)" }
        else { foreach ($v in $script:BoostSteps.Values) { $v.Text = '--' } }   # the log says why
        foreach ($v in $script:BoostSteps.Values) { $v.SetResourceReference($FgProp, $(if ($r) { 'Accent' } else { 'Ink' })) }
        Update-BoostView
    }
}
function New-BoostHero {
    $card = [Windows.Controls.Border]::new(); $card.CornerRadius = 8; $card.Padding = '20,18,20,18'; $card.Margin = '0,0,0,8'
    $card.SetResourceReference($BgProp, 'Glass'); $card.SetResourceReference([Windows.Controls.Border]::BorderBrushProperty, 'GlassEdge'); $card.BorderThickness = 1
    $outer = [Windows.Controls.StackPanel]::new()
    $top = New-Cols @('Auto', '*', 'Auto')
    $well = [Windows.Controls.Border]::new(); $well.Width = 48; $well.Height = 48; $well.CornerRadius = 8; $well.VerticalAlignment = 'Center'
    $well.SetResourceReference($BgProp, 'AccentSoft')
    $ic = New-Icon 'rocket-launch' 22 'Accent'; $ic.HorizontalAlignment = 'Center'; $well.Child = $ic
    [void](Add-At $top $well 0)
    $tx = [Windows.Controls.StackPanel]::new(); $tx.VerticalAlignment = 'Center'; $tx.Margin = '18,0,18,0'
    $script:BoostTitle = New-Text '' 20 'Ink' 'SemiBold'; $script:BoostTitle.FontFamily = $window.FindResource('Display')
    $script:BoostSub = New-Text '' 14 'Ink2'; $script:BoostSub.Margin = '0,4,0,0'; $script:BoostSub.MaxWidth = 620; $script:BoostSub.HorizontalAlignment = 'Left'
    [void]$tx.Children.Add($script:BoostTitle); [void]$tx.Children.Add($script:BoostSub)
    [void](Add-At $top $tx 1)
    $script:BoostBtn = New-Btn '' -Primary
    $script:BoostBtn.FontSize = 14; $script:BoostBtn.FontWeight = 'SemiBold'; $script:BoostBtn.Padding = '20,0'; $script:BoostBtn.MinHeight = 36; $script:BoostBtn.VerticalAlignment = 'Center'
    if (-not $script:IsAdmin) { $script:BoostBtn.ToolTip = (T 'Necesita permisos de administrador') }
    $script:BoostBtn.Add_Click({ if (Get-BoostState) { Stop-Boost } else { Start-Boost } })
    [void](Add-At $top $script:BoostBtn 2)
    [void]$outer.Children.Add($top)

    # results of each step
    $grid = New-Cols @('*', '*', '*'); $grid.Margin = '0,20,0,0'
    $script:BoostSteps = [ordered]@{}
    $i = 0
    foreach ($st in @(@('Ram', 'memory', 'RAM liberada'), @('Apps', 'x-circle', 'Apps cerradas'), @('Svc', 'gear-six','Servicios pausados'))) {
        $cell = [Windows.Controls.Border]::new(); $cell.CornerRadius = 8; $cell.Padding = '14,10'; $cell.Margin = $(if ($i -lt 2) { '0,0,10,0' } else { '0' })
        $cell.SetResourceReference($BgProp, 'Paper3')
        $cg = New-Cols @('Auto', '*')
        $ci = New-Icon $st[1] 20 'Accent'; $ci.Margin = '0,0,10,0'
        [void](Add-At $cg $ci 0)
        $val = New-Mono '--' 18 'Ink'; $val.FontWeight = 'SemiBold'
        [void](Add-At $cg $val 1)
        # the label has the whole width of the cell: next to the icon it was cut in a narrow window
        $lab = New-Text $st[2] 12.5 'Muted'; $lab.Margin = '0,4,0,0'
        $cs = [Windows.Controls.StackPanel]::new(); [void]$cs.Children.Add($cg); [void]$cs.Children.Add($lab)
        $cell.Child = $cs
        [void](Add-At $grid $cell $i)
        $script:BoostSteps[$st[0]] = $val; $i++
    }
    [void]$outer.Children.Add($grid)
    $card.Child = $outer
    $card
}

function Get-AppMemory($App) {
    $procs = @(Get-Process -Name $App.Proc -ErrorAction SilentlyContinue)
    if (-not $procs) { return $null }
    [double](($procs | Measure-Object WorkingSet64 -Sum).Sum)
}

function Update-BoostView {
    $st = Get-BoostState
    $on = [bool]$st
    # closing the panel can restore the booster without its page ever being opened: then there is nothing to draw
    if (-not $script:BoostTitle) { return }
    $script:BoostTitle.Text = T $(if ($on) { 'Sesión de juego en marcha' } else { 'Preparar para jugar' })
    $script:BoostSub.Text = T $(if ($on) { "Desde las $(([datetime]$st.Inicio).ToString('HH:mm')). Cerradas $(@($st.Apps).Count) apps y pausados $(@($st.Servicios).Count) servicios." }
                            else { 'Cierra las apps que marques, pausa servicios, libera memoria y pone la energía al máximo. Al terminar, todo vuelve. Se nota si a tu PC le falta memoria o procesador: compruébalo con Medir FPS.' })
    $script:BoostBtn.Content = T $(if ($on) { 'Terminar y restaurar' } else { 'Preparar para jugar' })
    $script:BoostBtn.IsEnabled = $script:IsAdmin
    # one process list and one service query for every row (one call per app made the page take half a second)
    $byName = @{}; foreach ($p in Get-Process) { $byName[$p.ProcessName] += [double]$p.WorkingSet64 }
    $svcs = @{}; foreach ($s in @(Get-Service -Name @($script:BoostSvcRows | ForEach-Object { $_.Svc.Name }) -ErrorAction SilentlyContinue)) { $svcs[$s.Name] = $s }
    foreach ($r in $script:BoostAppRows) {
        $mem = $null; foreach ($n in @($r.App.Proc)) { if ($byName.ContainsKey($n)) { $mem += $byName[$n] } }
        $r.Mem.Text = T $(if ($null -ne $mem) { Format-Size $mem } else { 'cerrada' })
        $r.Mem.SetResourceReference($FgProp, $(if ($null -ne $mem) { 'Ink' } else { 'Muted' }))
        $r.Switch.IsEnabled = -not $on
    }
    foreach ($r in $script:BoostSvcRows) {
        $svc = $svcs[$r.Svc.Name]
        $r.State.Text = T $(if (-not $svc) { 'no existe' } elseif ($svc.Status -eq 'Running') { 'en marcha' } else { 'parado' })
        $r.Switch.IsEnabled = -not $on
    }
}

# what is marked on the page
function Get-BoostSelection {
    @{ Apps = @($script:BoostAppRows | Where-Object { $_.Switch.IsChecked } | ForEach-Object { $_.App.Name }); Services = @($script:BoostSvcRows | Where-Object { $_.Switch.IsChecked } | ForEach-Object { $_.Svc.Name })
       Power = [bool]$script:BoostPower.IsChecked }
}
function Test-BoostReady {
    if ($script:SecureOk -ne $false) { return $true }
    [void][Windows.MessageBox]::Show($window, (T 'La carpeta segura de OptiEleven no es de fiar: esta acción no se puede hacer ahora. Mira Actividad (activa «Mostrar detalles técnicos»).'), 'OptiEleven', 'OK', 'Warning')
    $false
}
# $Then runs once everything is back (closing the panel uses it)
function Stop-Boost([scriptblock]$Then) {
    if (-not (Confirm-Admin)) { return }
    $script:BoostThen = $Then
    Start-PanelJob 'Stop-BoostSession' @{} 'booster' -Title 'Devolviendo todo a como estaba' -Done { Update-BoostView; if ($script:BoostThen) { & $script:BoostThen } }
}

function New-BoosterPage {
    $root = [Windows.Controls.StackPanel]::new()
    $script:BoostAppRows = @(); $script:BoostSvcRows = @(); $mine = Get-BoostChoice
    [void]$root.Children.Add((New-BoostHero))

    # apps
    [void]$root.Children.Add((New-Section 'Apps que se cierran'))
    [void]$root.Children.Add((New-Ruled))
    $running = @(Get-Process | ForEach-Object { $_.ProcessName })
    $open, $shut = $BoostApps.Where({ @($_.Proc | Where-Object { $running -contains $_ }).Count }, 'Split')   # the open ones first
    foreach ($a in @($open) + @($shut)) {
        $sw = New-BoostSwitch $a.Name $a.On $mine
        $mem = New-Mono '' 12.5 'Ink'; $mem.FontWeight = 'SemiBold'
        $memB = [Windows.Controls.Border]::new(); $memB.CornerRadius = 9; $memB.Padding = '10,3,10,4'; $memB.Margin = '0,0,14,0'; $memB.VerticalAlignment = 'Center'; $memB.MinWidth = 70
        $memB.SetResourceReference([Windows.Controls.Border]::BackgroundProperty, 'Paper3'); $mem.HorizontalAlignment = 'Center'; $memB.Child = $mem
        $act = [Windows.Controls.StackPanel]::new(); $act.Orientation = 'Horizontal'
        [void]$act.Children.Add($memB); [void]$act.Children.Add($sw)
        $row = New-ActionRow $a.Icon $a.Name $a.Desc $act
        [void]$root.Children.Add($row)
        $script:BoostAppRows += @{ App = $a; Switch = $sw; Mem = $mem }
    }

    # services
    [void]$root.Children.Add((New-Section 'Servicios que se pausan'))
    [void]$root.Children.Add((New-Ruled))
    foreach ($s in $BoostServices) {
        $sw = New-BoostSwitch $s.Name $s.On $mine
        $stt = New-Text '' 13 'Muted'; $stt.VerticalAlignment = 'Center'; $stt.Margin = '0,0,16,0'
        $act = [Windows.Controls.StackPanel]::new(); $act.Orientation = 'Horizontal'
        [void]$act.Children.Add($stt); [void]$act.Children.Add($sw)
        [void]$root.Children.Add((New-ActionRow $s.Icon $s.Label $(if ($script:Pro) { $s.Name } else { $null }) $act))
        $script:BoostSvcRows += @{ Svc = $s; Switch = $sw; State = $stt }
    }

    # extras
    [void]$root.Children.Add((New-Section 'Además'))
    [void]$root.Children.Add((New-Ruled))
    $script:BoostPower = New-BoostSwitch 'Power' $true $mine
    [void]$root.Children.Add((New-ActionRow 'gauge' 'Modo de energía al máximo' 'Mientras dura el booster. Al terminar vuelve el modo que tenías.' $script:BoostPower))

    Update-BoostView
    if (-not $script:IsAdmin) { $script:BoostSub.Text = (T 'Ábrelo como administrador para usar el booster.') }
    $root
}

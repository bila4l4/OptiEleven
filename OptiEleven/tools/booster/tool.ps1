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

# Boost FPS: everything at once before playing
function Invoke-BoostFps {
    if (-not (Confirm-Admin)) { return }
    if (-not (Test-BoostReady)) { return }
    $msg = "Boost FPS va a:`n`n  - Cerrar las apps marcadas abajo y pausar los servicios marcados`n  - Poner el modo de energía al máximo`n  - Liberar la memoria RAM de los procesos abiertos`n  - Hacer la limpieza completa: temporales, cachés, sombreadores, miniaturas y papelera`n`nLa papelera se vacía para siempre, y la primera partida de cada juego puede ir a tirones mientras se rehace la caché de sombreadores.`n`nAl acabar de jugar, pulsa `"Terminar y restaurar`"."
    if ([Windows.MessageBox]::Show($window, (T $msg), 'OptiEleven', 'OKCancel', 'Question') -ne 'OK') { return }
    foreach ($k in $script:FpsSteps.Keys) { $script:FpsSteps[$k].Text = '...'; $script:FpsSteps[$k].SetResourceReference($FgProp, 'Muted') }
    $sel = Get-BoostSelection
    Set-Busy $true
    $script:FpsWork = Show-Working 'Boost FPS' (T 'Cerrando apps y pausando servicios...')
    Start-PanelJob 'Invoke-Boost' @{ Apps = $sel.Apps; Services = $sel.Services; Power = $true } 'booster' -Work $script:FpsWork -Done {
        param($r)
        if (-not $r) { Close-Working $script:FpsWork; Set-Busy $false; Update-BoostView; return }   # the log says why
        $script:FpsSteps.Apps.Text = "$($r.Apps)"; $script:FpsSteps.Svc.Text = "$($r.Services)"
        $script:FpsRam = $r.Ram; $script:FpsSteps.Ram.Text = '+' + (Format-Size $r.Ram)
        $script:FpsSteps.Clean.Text = (T 'borrando...')
        $script:FpsWork.Detail.Text = (T 'Limpiando el disco...'); Set-WorkingProgress $script:FpsWork 0.5
        Start-FpsClean
    }
}
# last step of Boost FPS: the same cleanup as the Cleanup tool
function Start-FpsClean {
    if (-not (Confirm-Admin)) { return }
    Start-CleanJob $CleanItems -OnTick {
        param($P)
        if ($P.Current) {
            $script:FpsSteps.Clean.Text = Format-Size $P.Bytes
            $script:FpsWork.Detail.Text = (T "Limpiando $($P.Current): $(Format-Size $P.Bytes) liberados")
            Set-WorkingProgress $script:FpsWork (0.5 + 0.5 * ([math]::Max(0, $P.Index - 1) + 0.5) / [math]::Max(1, $P.Count))
        }
    } -Done {
        param($P)
        Close-Working $script:FpsWork
        Write-Log "Boost FPS listo: $(Format-Size $script:FpsRam) de RAM liberada y $(Format-Size $P.Bytes) de disco limpiados." 'OK'
        Add-History 'booster' 'boost-fps' "Boost FPS listo: $(Format-Size $script:FpsRam) de RAM liberada y $(Format-Size $P.Bytes) de disco limpiados."
        $script:FpsSteps.Clean.Text = Format-Size $P.Bytes
        foreach ($k in $script:FpsSteps.Keys) { $script:FpsSteps[$k].SetResourceReference($FgProp, 'Accent') }
        Set-Busy $false; Update-BoostView
        if ($script:CleanRows) { Invoke-CleanScan }
    }
}
function New-FpsHero {
    $card = [Windows.Controls.Border]::new(); $card.CornerRadius = 8; $card.Padding = '20,18,20,18'; $card.Margin = '0,0,0,8'
    $card.SetResourceReference($BgProp, 'Glass'); $card.SetResourceReference([Windows.Controls.Border]::BorderBrushProperty, 'GlassEdge'); $card.BorderThickness = 1
    $outer = [Windows.Controls.StackPanel]::new()
    $top = New-Cols @('Auto', '*', 'Auto')
    $well = [Windows.Controls.Border]::new(); $well.Width = 48; $well.Height = 48; $well.CornerRadius = 8; $well.VerticalAlignment = 'Center'
    $well.SetResourceReference($BgProp, 'AccentSoft')
    $ic = New-Icon 'rocket-launch' 22 'Accent'; $ic.HorizontalAlignment = 'Center'; $well.Child = $ic
    [void](Add-At $top $well 0)
    $tx = [Windows.Controls.StackPanel]::new(); $tx.VerticalAlignment = 'Center'; $tx.Margin = '18,0,18,0'
    $h = New-Text 'Boost FPS' 20 'Ink' 'SemiBold'; $h.FontFamily = $window.FindResource('Display')
    $d = New-Text 'Un clic antes de jugar: libera memoria, cierra lo que sobra en segundo plano, pone la energía al máximo y hace la limpieza completa. Se nota si a tu PC le falta memoria o procesador: compruébalo con Medir FPS.' 14 'Ink2'; $d.Margin = '0,4,0,0'; $d.MaxWidth = 620; $d.HorizontalAlignment = 'Left'
    [void]$tx.Children.Add($h); [void]$tx.Children.Add($d)
    [void](Add-At $top $tx 1)
    $script:FpsBtn = New-Btn 'Boost FPS' -Primary
    $script:FpsBtn.FontSize = 14; $script:FpsBtn.FontWeight = 'SemiBold'; $script:FpsBtn.Padding = '20,0'; $script:FpsBtn.MinHeight = 36; $script:FpsBtn.VerticalAlignment = 'Center'
    $bc = [Windows.Controls.StackPanel]::new(); $bc.Orientation = 'Horizontal'
    $bi = New-BtnIcon 'lightning' 20; $bi.Margin = '0,0,10,0'
    $bl = [Windows.Controls.TextBlock]::new(); $bl.Text = 'Boost FPS'; $bl.VerticalAlignment = 'Center'
    [void]$bc.Children.Add($bi); [void]$bc.Children.Add($bl); $script:FpsBtn.Content = $bc; Set-BtnLabel $script:FpsBtn $bl
    if (-not $script:IsAdmin) { $script:FpsBtn.IsEnabled = $false; $script:FpsBtn.ToolTip = (T 'Necesita permisos de administrador') }
    $script:FpsBtn.Add_Click({ Invoke-BoostFps })
    [void](Add-At $top $script:FpsBtn 2)
    [void]$outer.Children.Add($top)

    # results of each step
    $grid = New-Cols @('*', '*', '*', '*'); $grid.Margin = '0,20,0,0'
    $script:FpsSteps = [ordered]@{}
    $i = 0
    foreach ($st in @(@('Ram', 'memory', 'RAM liberada'), @('Apps', 'x-circle', 'Apps cerradas'), @('Svc', 'gear-six','Servicios pausados'), @('Clean', 'broom', 'Disco limpiado'))) {
        $cell = [Windows.Controls.Border]::new(); $cell.CornerRadius = 8; $cell.Padding = '14,10'; $cell.Margin = $(if ($i -lt 3) { '0,0,10,0' } else { '0' })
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
        $script:FpsSteps[$st[0]] = $val; $i++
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
    $script:BoostTitle.Text = T $(if ($on) { 'Booster activado' } else { 'Booster apagado' })
    $script:BoostSub.Text = T $(if ($on) { "Desde las $(([datetime]$st.Inicio).ToString('HH:mm')). Cerradas $(@($st.Apps).Count) apps y pausados $(@($st.Servicios).Count) servicios." }
                            else { 'Marca lo que quieres apartar mientras juegas y actívalo.' })
    $script:BoostBtn.Content = T $(if ($on) { 'Terminar y restaurar' } else { 'Activar booster' })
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
       Power = [bool]$script:BoostPower.IsChecked; Purge = [bool]$script:BoostPurge.IsChecked }
}
function Test-BoostReady {
    if ($script:SecureOk -ne $false) { return $true }
    [void][Windows.MessageBox]::Show($window, (T 'La carpeta segura de OptiEleven no es de fiar: esta acción no se puede hacer ahora. Mira Actividad (activa «Mostrar detalles técnicos»).'), 'OptiEleven', 'OK', 'Warning')
    $false
}
function Start-Boost {
    if (-not (Confirm-Admin)) { return }
    if (-not (Test-BoostReady)) { return }
    Start-PanelJob 'Start-BoostSession' (Get-BoostSelection) 'booster' -Title 'Preparando el PC para jugar' -Done { Update-BoostView }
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
    [void]$root.Children.Add((New-FpsHero))
    [void]$root.Children.Add((New-Section 'O a tu manera'))

    # status header
    $head = New-Cols @('*', 'Auto'); $head.Margin = '0,0,0,6'
    $hs = [Windows.Controls.StackPanel]::new()
    $script:BoostTitle = New-Text '' 22 'Ink' 'SemiBold'; $script:BoostTitle.FontFamily = $window.FindResource('Display')
    $script:BoostSub = New-Text '' 14 'Muted'; $script:BoostSub.Margin = '0,4,0,0'
    [void]$hs.Children.Add($script:BoostTitle); [void]$hs.Children.Add($script:BoostSub)
    [void](Add-At $head $hs 0)
    $btns = [Windows.Controls.StackPanel]::new(); $btns.Orientation = 'Horizontal'; $btns.VerticalAlignment = 'Center'
    $bPurge = New-Btn 'Vaciar memoria en espera'; $bPurge.Margin = '0,0,8,0'
    $bPurge.ToolTip = (T 'Libera la caché de archivos de la RAM, como ISLC. Útil si un juego da tirones tras horas abierto.')
    if (-not $script:IsAdmin) { $bPurge.IsEnabled = $false }
    $bPurge.Add_Click({ if (Confirm-Admin) { Start-PanelJob 'Invoke-StandbyPurge' @{} 'booster' -Title 'Vaciando la memoria en espera' } })
    $script:BoostBtn = New-Btn '' -Primary
    $script:BoostBtn.Add_Click({ if (Get-BoostState) { Stop-Boost } else { Start-Boost } })
    [void]$btns.Children.Add($bPurge); [void]$btns.Children.Add($script:BoostBtn)
    [void](Add-At $head $btns 1)
    [void]$root.Children.Add($head)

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
    $script:BoostPurge = New-BoostSwitch 'Purge' $true $mine
    [void]$root.Children.Add((New-ActionRow 'memory' 'Vaciar la memoria en espera al empezar' 'Deja más RAM libre para el juego desde el primer minuto.' $script:BoostPurge))

    if (-not $script:IsAdmin) { $script:BoostSub.Text = (T 'Ábrelo como administrador para usar el booster.') }
    Update-BoostView
    if (-not $script:IsAdmin) { $script:BoostSub.Text = (T 'Ábrelo como administrador para usar el booster.') }
    $root
}

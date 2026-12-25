# Home: how the PC is (a ring with its score, 0-100, in four segments that take you to their page) and everything the panel can do for you,
# in the words of whoever has the problem and not of the menu. Everything computed here is fast.

$RingSize = 132; $RingRadius = 57; $RingThick = 10
# each segment: name, icon, where it leads
$RingParts = @(
    @{ Id = 'privacy'; Name = 'Privacidad'; Icon = 'shield-check'; Go = 'c-privacy'; Color = 'Cat-Privacidad' }
    @{ Id = 'perf'; Name = 'Rendimiento'; Icon = 'gauge'; Go = 'c-optimize'; Color = 'Cat-Rendimiento' }
    @{ Id = 'space'; Name = 'Espacio'; Icon = 'hard-drives'; Go = 'disk'; Color = 'Cat-Juegos' }
    @{ Id = 'startup'; Name = 'Arranque'; Icon = 'sign-in'; Go = 'startup'; Color = 'Cat-Servicios' }
)
# "What do you want to do?": a column for each wish. Id: the cards that also show a live figure (Update-HomeCards)
$HomeCards = @(
    @{ Name = 'Jugar mejor'; Icon = 'game-controller'; Color = 'Cat-Rendimiento'; Cards = @(
        @{ Name = 'Preparar el PC para jugar'; Text = 'Cierra lo que sobra y lo devuelve al terminar'; Go = 'booster' }
        @{ Name = 'Medir mis FPS'; Text = 'Un minuto y sabes qué frena tu juego'; Go = 'fps' }
        @{ Name = '¿Lo mueve mi PC?'; Text = 'Míralo antes de comprar o instalar un juego'; Go = 'canrun' }
        @{ Name = 'Ajustes de cada juego'; Text = 'Gráfica y prioridad, juego a juego'; Go = 'games' }) }
    @{ Name = 'Windows más ligero'; Icon = 'lightning'; Color = 'Cat-Privacidad'; Cards = @(
        @{ Id = 'rec'; Name = 'Ajustes recomendados'; Text = 'Seguros y se pueden deshacer'; Go = 'all' }
        @{ Id = 'startup'; Name = 'Programas al encender'; Text = 'Los que se abren con Windows'; Go = 'startup' }
        @{ Name = 'Más privacidad'; Text = 'Telemetría, anuncios y Copilot'; Go = 'Privacidad' }
        @{ Name = 'Quitar apps de fábrica'; Text = 'Las que venían con Windows y no usas'; Go = 'Apps' }) }
    @{ Name = 'Hacer sitio'; Icon = 'broom'; Color = 'Cat-Juegos'; Cards = @(
        @{ Id = 'clean'; Name = 'Borrar archivos basura'; Text = 'Temporales, cachés y restos'; Go = 'cleanup' }
        @{ Name = 'Archivos grandes y repetidos'; Text = 'Y las descargas que olvidaste'; Go = 'bigfiles' }
        @{ Id = 'disk'; Name = 'Qué ocupa mi disco'; Text = 'Las carpetas más grandes'; Go = 'disk' }
        @{ Name = 'Desinstalar del todo'; Text = 'Quita el programa y lo que deja atrás'; Go = 'uninstall' }) }
    @{ Name = 'Arreglar problemas'; Icon = 'wrench'; Color = 'Cat-Interfaz'; Cards = @(
        @{ Name = 'Windows va mal'; Text = 'Repara sus archivos y las actualizaciones'; Go = 'repair' }
        @{ Name = 'Se apaga o se cierra solo'; Text = 'Por qué pasó, en palabras normales'; Go = 'crashes' }
        @{ Name = 'Internet va lento'; Text = 'Prueba de lag, DNS y velocidad'; Go = 'network' }
        @{ Name = '¿Este archivo es seguro?'; Text = 'Compruébalo antes de abrirlo'; Go = 'filecheck' }) }
)

# ---------- geometry: angles in degrees, 0 at the top, clockwise
function Get-RingPoint([double]$Deg) {
    $rad = ($Deg - 90) * [math]::PI / 180
    [Windows.Point]::new($RingSize / 2 + $RingRadius * [math]::Cos($rad), $RingSize / 2 + $RingRadius * [math]::Sin($rad))
}
function Get-ArcGeometry([double]$From, [double]$To) {
    if ($To - $From -lt 0.5) { return [Windows.Media.Geometry]::Empty }
    $fig = [Windows.Media.PathFigure]::new(); $fig.StartPoint = Get-RingPoint $From; $fig.IsClosed = $false
    $seg = [Windows.Media.ArcSegment]::new((Get-RingPoint $To), [Windows.Size]::new($RingRadius, $RingRadius), 0, (($To - $From) -gt 180), [Windows.Media.SweepDirection]::Clockwise, $true)
    $fig.Segments.Add($seg)
    $g = [Windows.Media.PathGeometry]::new(); $g.Figures.Add($fig); $g
}
function New-RingPath([string]$Brush) {
    $p = [Windows.Shapes.Path]::new(); $p.StrokeThickness = $RingThick
    $p.StrokeStartLineCap = 'Round'; $p.StrokeEndLineCap = 'Round'
    $p.SetResourceReference([Windows.Shapes.Shape]::StrokeProperty, $Brush)
    $p
}

# ---------- the score: each segment is worth 0 to 1 (recommended tweaks applied, free space, how many apps start on their own)
function Get-RingValues {
    $rows = @(if ($script:Rows) { $script:Rows.Values })
    $known = @($rows | Where-Object { $null -ne $_.Applied }).Count -gt 0
    $fr = {
        param($cats)
        $r = @($rows | Where-Object { $cats -contains $_.Tweak.Cat -and $_.Tweak.Presets -contains 'R' })
        $a = @($r | Where-Object { $_.Applied -eq $true }).Count
        @{ F = $(if ($r.Count) { $a / $r.Count } else { 1 }); A = $a; N = $r.Count }
    }
    $priv = & $fr @('Privacidad')
    $perf = & $fr @('Rendimiento', 'Latencia', 'Juegos')
    $free = 0; $total = 1
    try { $c = [IO.DriveInfo]::new($env:SystemDrive.TrimEnd(':')); $free = [double]$c.AvailableFreeSpace; $total = [double]$c.TotalSize } catch {}
    $startup = @($script:HomeStartup).Count   # read once per Home open in Update-HomeView, not on every tweak change
    @{
        Known = $known
        privacy = @{ F = $priv.F; Text = (T "$($priv.A) de $($priv.N) recomendados aplicados") }
        perf = @{ F = $perf.F; Text = (T "$($perf.A) de $($perf.N) recomendados aplicados") }
        space = @{ F = [math]::Min([double]1, ($free / $total) / 0.25); Text = (T "$(Format-Size $free) libres de $(Format-Size $total)") }   # 25 % free or more = full
        startup = @{ F = [math]::Max([double]0, [math]::Min([double]1, (12 - $startup) / 9)); Text = (T "$startup apps al iniciar") }   # 3 or fewer = full, 12 or more = empty
    }
}

function New-HomePage {
    $root = [Windows.Controls.StackPanel]::new()
    $script:HomeInfo = [Windows.Controls.StackPanel]::new(); [void]$root.Children.Add($script:HomeInfo)

    # ---------- how the PC is: the ring, what it means and the two buttons
    $card = [Windows.Controls.Border]::new(); $card.CornerRadius = 8; $card.Padding = '22,18'; $card.BorderThickness = 1
    $card.SetResourceReference([Windows.Controls.Border]::BackgroundProperty, 'Glass'); $card.SetResourceReference([Windows.Controls.Border]::BorderBrushProperty, 'GlassEdge')
    $cg = New-Cols @('Auto', '*', 'Auto'); $card.Child = $cg; [void]$root.Children.Add($card)
    $hero = [Windows.Controls.Grid]::new(); $hero.Width = $RingSize; $hero.Height = $RingSize
    $cv = [Windows.Controls.Canvas]::new(); $cv.Width = $RingSize; $cv.Height = $RingSize
    $script:RingSeg = @()
    for ($i = 0; $i -lt $RingParts.Count; $i++) {
        $from = $i * 90 + 8; $to = $i * 90 + 82   # a gap between segments
        $track = New-RingPath 'Track'; $track.Data = Get-ArcGeometry $from $to
        $fill = New-RingPath $RingParts[$i].Color; $fill.IsHitTestVisible = $false
        # glow: the same arc, wider, blurred and faint, behind the fill
        $glow = New-RingPath $RingParts[$i].Color; $glow.IsHitTestVisible = $false; $glow.StrokeThickness = $RingThick + 4; $glow.Opacity = 0.4
        $glow.Effect = [Windows.Media.Effects.BlurEffect]@{ Radius = 10 }
        foreach ($p in $track, $glow, $fill) { [void]$cv.Children.Add($p) }
        $track.Cursor = 'Hand'; $track.Tag = $i
        $track.Add_MouseEnter({ param($s) Set-RingHover ([int]$s.Tag) })
        $track.Add_MouseLeave({ Set-RingHover -1 })
        $track.Add_MouseLeftButtonUp({ param($s) Select-NavKey $RingParts[[int]$s.Tag].Go })
        [Windows.Automation.AutomationProperties]::SetName($track, (T $RingParts[$i].Name))
        $script:RingSeg += @{ Track = $track; Fill = $fill; Glow = $glow; From = $from; To = $to; Now = 0.0 }
    }
    [void]$hero.Children.Add($cv)
    # center: the score, or the segment under the mouse; its detail is next to it
    $num = [Windows.Controls.StackPanel]::new(); $num.Orientation = 'Horizontal'; $num.HorizontalAlignment = 'Center'; $num.VerticalAlignment = 'Center'; $num.IsHitTestVisible = $false
    $script:RingNum = New-Text '0' 36 'Ink' 'SemiBold'; $script:RingNum.FontFamily = $window.FindResource('Display')
    $script:RingOf = New-Text '' 15 'Ink2'; $script:RingOf.VerticalAlignment = 'Bottom'; $script:RingOf.Margin = '2,0,0,8'
    [void]$num.Children.Add($script:RingNum); [void]$num.Children.Add($script:RingOf); [void]$hero.Children.Add($num); [void](Add-At $cg $hero 0)

    $tx = [Windows.Controls.StackPanel]::new(); $tx.VerticalAlignment = 'Center'; $tx.Margin = '24,0,16,0'
    $script:RingSummary = New-Text '' 20 'Ink' 'SemiBold'; $script:RingSummary.FontFamily = $window.FindResource('Display')
    $script:RingLabel = New-Text '' 13 'Ink2'; $script:RingLabel.Margin = '0,3,0,6'
    # legend: what each segment is and its value; it also reacts to hover and click
    $script:RingLegend = [Windows.Controls.WrapPanel]::new(); $script:RingLegend.Margin = '-10,0,0,0'
    $script:FreeResult = New-Text '' 13 'Accent'; $script:FreeResult.Margin = '0,6,0,0'; $script:FreeResult.Visibility = 'Collapsed'
    foreach ($x in $script:RingSummary, $script:RingLabel, $script:RingLegend, $script:FreeResult) { [void]$tx.Children.Add($x) }
    [void](Add-At $cg $tx 1)

    $bt = [Windows.Controls.StackPanel]::new(); $bt.VerticalAlignment = 'Center'
    $chk = New-Btn 'Revisar mi PC' -Primary; $chk.MinHeight = 42; $chk.Padding = '22,0'; $chk.ToolTip = T 'Virus, espacio, arranque, fallos y archivos raros. Ves el plan antes de cambiar nada.'; $chk.Add_Click({ Select-NavKey 'check' })
    # Only things with no lasting effect: it touches no tweak
    $free = New-Btn 'Liberar memoria'; $free.MinHeight = 38; $free.Margin = '0,8,0,0'; $free.ToolTip = T 'Libera RAM, borra archivos temporales y vacía la caché DNS. No cambia ningún ajuste.'; $free.Add_Click({ Invoke-HomeFreeUp })
    [void]$bt.Children.Add($chk); [void]$bt.Children.Add($free); [void](Add-At $cg $bt 2)

    # ---------- what cannot wait: only when there is something
    $script:HomeSugHead = New-Text 'Qué mejorar' 14 'Ink' 'SemiBold'; $script:HomeSugHead.Margin = '2,22,0,8'; [void]$root.Children.Add($script:HomeSugHead)
    $script:HomeSug = [Windows.Controls.StackPanel]::new(); [void]$root.Children.Add($script:HomeSug)

    # ---------- what do you want to do?
    $ask = New-Text '¿Qué quieres hacer?' 20 'Ink' 'SemiBold'; $ask.FontFamily = $window.FindResource('Display'); $ask.Margin = '2,26,0,10'; [void]$root.Children.Add($ask)
    $script:HomeGrid = [Windows.Controls.Grid]::new(); $script:HomeGrid.Margin = '-5,0'; $script:HomeCols = 0; $script:HomeFacts = @{}
    foreach ($col in $HomeCards) {
        $hd = [Windows.Controls.StackPanel]::new(); $hd.Orientation = 'Horizontal'; $hd.Margin = '7,2,5,8'
        $hi = New-Icon $col.Icon 16 $col.Color; $hi.Margin = '0,0,8,0'; [void]$hd.Children.Add($hi); [void]$hd.Children.Add((New-Text $col.Name 14 'Ink' 'SemiBold'))
        [void]$script:HomeGrid.Children.Add($hd)
        foreach ($c in $col.Cards) {
            $b = [Windows.Controls.Border]::new(); $b.Style = $window.FindResource('RuleRow'); $b.CornerRadius = 8; $b.Margin = '0'; $b.Padding = '14,13,12,13'; $b.Cursor = 'Hand'; $b.MinHeight = 82
            $g = New-Cols @('Auto', '*'); $ic = New-Icon $Pages[$c.Go].Icon 20 $col.Color; $ic.Margin = '0,1,12,0'; $ic.VerticalAlignment = 'Top'; [void](Add-At $g $ic 0)
            $sp = [Windows.Controls.StackPanel]::new(); $tl = New-Text $c.Text 12 'Ink2'; $tl.Margin = '0,2,0,0'
            [void]$sp.Children.Add((New-Text $c.Name 14 'Ink' 'Medium')); [void]$sp.Children.Add($tl); [void](Add-At $g $sp 1); $b.Child = $g
            if ($c.Id) { $script:HomeFacts[$c.Id] = $tl }
            $bare = New-Bare $b $c.Name $c { param($s) if ($s.Tag.Id -eq 'rec') { Select-Preset 'R' 'Recomendado' } else { Select-NavKey $s.Tag.Go } }; $bare.Margin = '5,0,5,10'
            [void]$script:HomeGrid.Children.Add($bare)
        }
    }
    $script:HomeGrid.Add_SizeChanged({ param($s, $e) Set-HomeColumns $(if ($e.NewSize.Width -lt 760) { 2 } else { 4 }) })
    Set-HomeColumns 4
    [void]$root.Children.Add($script:HomeGrid)
    $all = New-Btn 'Ver'; $all.MinWidth = 96; $all.Add_Click({ Select-NavKey 'all' })
    [void]$root.Children.Add((New-ActionRow 'sliders-horizontal' 'Todos los ajustes' (T "Los $($Tweaks.Count) en una lista, con filtros y con la explicación de cada uno.") $all))
    $root
}

# four wishes side by side, or two and two in a small window; the cards of a row have the same height
function Set-HomeColumns([int]$Count) {
    if ($script:HomeCols -eq $Count) { return }
    $script:HomeCols = $Count; $g = $script:HomeGrid; $g.ColumnDefinitions.Clear(); $g.RowDefinitions.Clear()
    for ($i = 0; $i -lt $Count; $i++) { $g.ColumnDefinitions.Add([Windows.Controls.ColumnDefinition]::new()) }
    for ($i = 0; $i -lt 5 * $HomeCards.Count / $Count; $i++) { $r = [Windows.Controls.RowDefinition]::new(); $r.Height = [Windows.GridLength]::Auto; $g.RowDefinitions.Add($r) }
    for ($i = 0; $i -lt $g.Children.Count; $i++) {   # each wish: its name and its four cards
        $w = [math]::Floor($i / 5); [Windows.Controls.Grid]::SetColumn($g.Children[$i], $w % $Count); [Windows.Controls.Grid]::SetRow($g.Children[$i], [math]::Floor($w / $Count) * 5 + $i % 5)
    }
}
# the cards that say how this PC is
function Update-HomeCards {
    if (-not $script:HomeFacts) { return }
    $rec = @($script:Rows.Values | Where-Object { $_.Tweak.Presets -contains 'R' })
    if (@($rec | Where-Object { $null -ne $_.Applied }).Count) {
        $n = @($rec | Where-Object { $_.Applied -eq $false }).Count
        $script:HomeFacts.rec.Text = T $(if ($n) { "$n sin aplicar. Se pueden deshacer" } else { 'Ya los tienes todos' })
    }
    $script:HomeFacts.startup.Text = T "$(@($script:HomeStartup).Count) se abren con Windows"
    $clean = [double]0; if ($script:CleanRows) { foreach ($r in $script:CleanRows.Values) { if ($null -ne $r.Bytes) { $clean += $r.Bytes } } }
    if ($clean -ge 200MB) { $script:HomeFacts.clean.Text = T "$(Format-Size $clean) para borrar" }
    if ($script:RingVals) { $script:HomeFacts.disk.Text = $script:RingVals.space.Text }
}

# the ring's center shows the score, or the segment under the mouse (and that segment gets thicker)
function Set-RingHover([int]$Index) {
    $script:RingHoverAt = $Index
    for ($i = 0; $i -lt $script:RingSeg.Count; $i++) {
        $t = if ($i -eq $Index) { $RingThick + 6 } else { $RingThick }
        $script:RingSeg[$i].Track.StrokeThickness = $t; $script:RingSeg[$i].Fill.StrokeThickness = $t
    }
    if (-not $script:RingVals) { return }
    # with no segment under the mouse: the score, and the segment that takes the most from it
    $part = if ($Index -ge 0) { $RingParts[$Index] } else { @($RingParts | Sort-Object { $script:RingVals[$_.Id].F })[0] }
    $v = $script:RingVals[$part.Id]
    $script:RingNum.Text = "$(if ($Index -ge 0) { [int][math]::Round($v.F * 100) } else { $script:RingScore })"; $script:RingOf.Text = $(if ($Index -ge 0) { '%' } else { '' })
    $script:RingLabel.Text = if ($script:RingVals.Known -or $Index -ge 0) { "$(T $part.Name)$(T ': ')$($v.Text)" } else { '' }
}

# animation: the segments grow from where they were to their value while the score counts up (~0.9 s, easing out)
function Start-RingAnimation {
    $vals = $script:RingVals
    if ($script:RingHandler) { [Windows.Media.CompositionTarget]::remove_Rendering($script:RingHandler); $script:RingHandler = $null }
    $script:RingAnim = @{ Clock = [Diagnostics.Stopwatch]::StartNew(); From = @($script:RingSeg | ForEach-Object { $_.Now }); FromScore = [int]$script:RingShown
                          To = @($RingParts | ForEach-Object { [double]$vals[$_.Id].F }); ToScore = [int]$script:RingScore }
    $step = {
        $a = $script:RingAnim
        $t = [math]::Min([double]1, $a.Clock.Elapsed.TotalMilliseconds / 900)
        if (-not [Windows.SystemParameters]::ClientAreaAnimation) { $t = 1 }   # animations off in Windows: jump straight to the end
        $e = 1 - [math]::Pow(1 - $t, 3)
        for ($i = 0; $i -lt $script:RingSeg.Count; $i++) {
            $s = $script:RingSeg[$i]; $s.Now = $a.From[$i] + ($a.To[$i] - $a.From[$i]) * $e
            $s.Fill.Data = Get-ArcGeometry $s.From ($s.From + ($s.To - $s.From) * $s.Now); $s.Glow.Data = $s.Fill.Data
        }
        $script:RingShown = [int][math]::Round($a.FromScore + ($a.ToScore - $a.FromScore) * $e)
        if ($script:RingHoverAt -lt 0) { $script:RingNum.Text = "$($script:RingShown)" }
        if ($t -ge 1) { [Windows.Media.CompositionTarget]::remove_Rendering($script:RingHandler); $script:RingHandler = $null }
    }
    $script:RingHandler = [EventHandler]$step
    [Windows.Media.CompositionTarget]::add_Rendering($script:RingHandler)
}

# the core calls it when the tweak state changes (after the check finishes or after applying)
function Update-HomeStats {
    if (-not $script:RingSeg -or $script:CurrentPage -ne 'home') { return }   # off Home there is nothing to redraw; opening Home recalculates
    $script:RingVals = Get-RingValues
    $sum = 0.0; foreach ($p in $RingParts) { $sum += $script:RingVals[$p.Id].F }
    $script:RingScore = [int][math]::Round($sum / $RingParts.Count * 100)
    $script:RingSummary.Text = if (-not $script:RingVals.Known) { T 'Comprobando el estado de los ajustes...' }
                               elseif ($script:RingScore -ge 80) { T 'Tu PC está en buena forma.' }
                               elseif ($script:RingScore -ge 50) { T 'Tu PC está bien, pero hay cosas que mejorar.' }
                               else { T 'Tu PC puede ir bastante mejor.' }
    $script:RingLegend.Children.Clear()
    for ($i = 0; $i -lt $RingParts.Count; $i++) {
        $f = $script:RingVals[$RingParts[$i].Id].F
        $it = [Windows.Controls.Border]::new(); $it.Padding = '10,5'; $it.Margin = '2'; $it.CornerRadius = 4; $it.Cursor = 'Hand'; $it.Tag = $i   # the hover handlers use it
        $it.Background = [Windows.Media.Brushes]::Transparent
        $sp = [Windows.Controls.StackPanel]::new(); $sp.Orientation = 'Horizontal'
        $dot = [Windows.Shapes.Ellipse]::new(); $dot.Width = 8; $dot.Height = 8; $dot.Margin = '0,0,7,0'; $dot.VerticalAlignment = 'Center'
        $dot.SetResourceReference([Windows.Shapes.Shape]::FillProperty, $RingParts[$i].Color)
        $nm = New-Text $RingParts[$i].Name 13 'Ink2'; $nm.VerticalAlignment = 'Center'
        $pc = New-Text "$([int][math]::Round($f * 100)) %" 13 'Ink' 'SemiBold'; $pc.Margin = '6,0,0,0'; $pc.VerticalAlignment = 'Center'
        foreach ($x in $dot, $nm, $pc) { [void]$sp.Children.Add($x) }
        $it.Child = $sp
        $it.Add_MouseEnter({ param($s) $s.SetResourceReference([Windows.Controls.Border]::BackgroundProperty, "Soft$($RingParts[[int]$s.Tag].Color)"); Set-RingHover ([int]$s.Tag) })
        $it.Add_MouseLeave({ param($s) $s.Background = [Windows.Media.Brushes]::Transparent; Set-RingHover -1 })
        [void]$script:RingLegend.Children.Add((New-Bare $it $RingParts[$i].Name $i { param($s) Select-NavKey $RingParts[[int]$s.Tag].Go }))
    }
    Set-RingHover $(if ($null -ne $script:RingHoverAt) { $script:RingHoverAt } else { -1 })   # a refresh while hovering keeps that segment's detail
    Update-HomeCards
    Start-RingAnimation
}

# Free memory: trims the RAM of running processes, empties standby memory (with admin), flushes the DNS cache
# and deletes temp files and crash dumps. Not the recycle bin (that would be permanent) nor the shader cache (causes stutter in games).
function Invoke-HomeFreeUp {
    if (-not (Confirm-Admin)) { return }
    if ($script:Busy) { return }
    Set-Busy $true
    $script:FreeWork = Show-Working (T 'Liberando memoria') (T 'Liberando memoria RAM...'); Set-WorkingProgress $script:FreeWork 0.1
    Start-PanelJob 'Invoke-FreeMemory' @{ Dns = $true } 'booster' -Work $script:FreeWork -Done {
        param($r)
        $script:FreeRam = [double]$r.Ram
        $script:FreeWork.Detail.Text = T 'Borrando archivos temporales...'; Set-WorkingProgress $script:FreeWork 0.4
        Start-HomeClean
    }
}
function Start-HomeClean {
    if (-not (Confirm-Admin)) { return }
    Start-CleanJob @($CleanItems | Where-Object { $_.Id -in 'temp-user', 'temp-win', 'dumps' }) -OnTick {
        param($P)
        if ($P.Current) { Set-WorkingProgress $script:FreeWork (0.4 + 0.6 * ([math]::Max(0, $P.Index - 1) + 0.5) / [math]::Max(1, $P.Count)) }
    } -Done {
        param($P)
        Close-Working $script:FreeWork; Set-Busy $false
        $msg = "Liberados $(Format-Size $script:FreeRam) de RAM y $(Format-Size $P.Bytes) de disco."
        Write-Log $msg 'OK'; Add-History 'home' 'free-up' $msg
        $script:FreeResult.Text = T $msg; $script:FreeResult.Visibility = 'Visible'
        Update-HomeStats
    }
}

function New-Suggestion([string]$Icon, [string]$Title, [string]$Sub, [string]$Button, [scriptblock]$Action, [switch]$Primary) {
    $row = [Windows.Controls.Border]::new(); $row.Style = $window.FindResource('RuleRow')
    $g = New-Cols @('40', '*', 'Auto')
    [void](Add-At $g (New-IconWell $Icon 32 'Accent') 0)
    $tx = [Windows.Controls.StackPanel]::new(); $tx.VerticalAlignment = 'Center'
    [void]$tx.Children.Add((New-Text $Title 14 'Ink'))
    if ($Sub) { [void]$tx.Children.Add((New-Text $Sub 12 'Ink2')) }
    [void](Add-At $g $tx 1)
    $b = if ($Primary) { New-Btn $Button -Primary } else { New-Btn $Button }
    $b.Margin = '16,0,0,0'; $b.MinWidth = 96; $b.Tag = $Action; $b.Add_Click({ param($s) & $s.Tag })
    [void](Add-At $g $b 2)
    $row.Child = $g
    $row
}

# a failing disk, hardware errors or blue screens of the last days, and what costs nothing to fix: a screen below its refresh rate or plugged into the motherboard,
# or memory below the speed it is sold at. Also a Windows disk almost full
function Add-HomeCheck {
    $c = @($script:HomeCheck)
    for ($i = $c.Count - 1; $i -ge 0; $i--) {
        # the only one that can lose the user's files: on top of the page, not among the suggestions
        if ($c[$i].Kind -eq 'disk') {
            $go = if ($c[$i].Level) { { Select-NavKey 'crashes' } } else { { Open-GameCheck } }
            [void]$script:HomeInfo.Children.Add((New-InfoBar 'hard-drive' "$($c[$i].Title). $($c[$i].Text)" 'warn' 'Ver' $go)); continue
        }
        if ($c[$i].Level) { $script:HomeSug.Children.Insert(0, (New-Suggestion 'warning-octagon' $c[$i].Title $c[$i].Text 'Ver' { Select-NavKey 'crashes' })); continue }
        if ($c[$i].Kind -eq 'space') { $script:HomeSug.Children.Insert(0, (New-Suggestion 'hard-drive' $c[$i].Title (T 'Windows y los juegos necesitan sitio para actualizarse. Mira qué carpetas ocupan más.') 'Ver' { Select-NavKey 'disk' })); continue }
        $script:HomeSug.Children.Insert(0, (New-Suggestion 'game-controller' $c[$i].Title (T 'Se arregla gratis y se nota al jugar.') 'Ver cómo' { Open-GameCheck }))
    }
    Update-HomeSugHead
}
function Update-HomeSugHead { $script:HomeSugHead.Visibility = if ($script:HomeSug.Children.Count) { 'Visible' } else { 'Collapsed' } }
function Open-GameCheck {
    Select-NavKey 'hardware'
    $script:GcBtn.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Primitives.ButtonBase]::ClickEvent))
}

# the tweaks that Windows (or another program) undid, marked in the sheet: Apply puts them back
function Select-OutsideTweaks {
    foreach ($r in $script:Rows.Values) { if ($r.Applied -eq $false -and (Get-Backup $r.Tweak.Id)) { $r.Switch.IsChecked = $true } }
    Update-Pending
    Select-NavKey 'all'
}

# "onShow" from tool.json: every time Home opens it recalculates and the ring is redrawn from scratch
function Update-HomeView {
    if (-not $script:RingSeg) { return }
    # greeting based on the time of day, with your Windows user name and the PC name
    $hour = (Get-Date).Hour
    $hi = if ($hour -lt 12) { T 'Buenos días' } elseif ($hour -lt 20) { T 'Buenas tardes' } else { T 'Buenas noches' }
    $ui.PageTitle.Text = (T '{0}, {1}') -f $hi, $env:USERNAME
    $cv = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion' -ErrorAction SilentlyContinue
    $os = if ($cv) { ([string]$cv.ProductName -replace 'Windows 10', $(if ([int]$cv.CurrentBuild -ge 22000) { 'Windows 11' } else { 'Windows 10' })) + " $($cv.DisplayVersion)" } else { 'Windows 11' }
    $ui.PageDesc.Text = "$env:COMPUTERNAME  ·  $os  ·  " + (T $(if ($script:IsAdmin) { 'Administrador' } else { 'Sin permisos de administrador' }))
    $ui.PageDesc.Visibility = 'Visible'
    $script:HomeStartup = @(try { Get-StartupEntries -Quick | Where-Object Enabled } catch { })
    foreach ($s in $script:RingSeg) { $s.Now = 0.0 }; $script:RingShown = 0; $script:RingHoverAt = -1
    Update-HomeStats

    $script:HomeInfo.Children.Clear()
    if (-not $script:IsAdmin) {
        [void]$script:HomeInfo.Children.Add((New-InfoBar 'lock-simple' 'Ves el estado de todo, pero para aplicar cambios hace falta abrir el panel como administrador.' 'warn' 'Reiniciar como admin' { Restart-AsAdmin }))
    }

    # what cannot wait, most important first; the rest is on the cards
    $script:HomeSug.Children.Clear()
    $ready = $script:StatusReady -or @($script:Rows.Values | Where-Object { $null -ne $_.Applied }).Count -gt 0
    $outside = @($script:Rows.Values | Where-Object { $_.Applied -eq $false -and (Get-Backup $_.Tweak.Id) })
    if ($ready -and $outside.Count) {
        [void]$script:HomeSug.Children.Add((New-Suggestion 'warning' (T $(if ($outside.Count -eq 1) { 'Windows ha deshecho un ajuste' } else { "Windows ha deshecho $($outside.Count) ajustes" })) ((($outside | Select-Object -First 3 | ForEach-Object { T $_.Tweak.Name }) -join ', ') + $(if ($outside.Count -gt 3) { '...' }) + '. ' + (T 'Revisar los deja marcados para volver a aplicarlos.')) 'Revisar' { Select-OutsideTweaks } -Primary))
    }
    # the gaming check of My PC and the serious entries of Crashes and restarts, read once in the background
    Update-HomeSugHead
    if ($null -ne $script:HomeCheck) { Add-HomeCheck }
    elseif (-not $script:HomeChecking) { $script:HomeChecking = $true; Add-Later { Start-HomeCheck } }
}
function Start-HomeCheck {
    Import-Tools   # Hardware and Crashes have the functions
    $fns = 'Get-GameCheckData', 'Read-CrashEvents' | ForEach-Object { "function $_ {`n$((Get-Item "function:$_").Definition)`n}" }
    Start-Bg ([scriptblock]::Create("$($fns -join "`n")`n@{ Game = Get-GameCheckData; Crash = Read-CrashEvents $CrashDays }")) @() { param($r)
        $d = @($r)[-1]; if (-not $d) { return }
        $bad = @(Get-CrashReport $d.Crash.Events | Where-Object Level -eq 'bad')
        $game = @(Get-GameCheck $d.Game (Get-Date) | Where-Object { ($_.State -eq 'warn' -and $_.Kind -in 'screen', 'speed', 'cable', 'space') -or ($_.State -eq 'bad' -and $bad.Kind -notcontains $_.Kind) })
        $script:HomeCheck = $bad + $game
        Add-HomeCheck
    }
}

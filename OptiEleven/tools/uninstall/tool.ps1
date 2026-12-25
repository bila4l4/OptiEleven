# "Uninstaller" module: list of programs -> their own uninstaller -> scan of what is left -> remove with a copy.
# The search and the removal are in engine.ps1; this file is only the window. Everything slow runs in the background.

. (Join-Path $PSScriptRoot 'engine.ps1')
$script:UnEngine = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'engine.ps1'), [Text.Encoding]::UTF8)
$script:UnBackups = Join-Path $script:Secure 'uninstall'

$UnLevels = [ordered]@{
    # named for who the item belongs to, not for risk (Moderate/Advanced already mean risk in the tweaks)
    safe     = @{ Name = 'Suyos seguro'; Desc = 'Están en la carpeta del programa o apuntan a ella.'; Bg = 'GreenSoft'; Fg = 'Green' }
    moderate = @{ Name = 'Probablemente suyos'; Desc = 'Se llaman igual que el programa. Suelen ser sus datos y ajustes: míralos antes.'; Bg = 'AmberSoft'; Fg = 'Amber' }
    advanced = @{ Name = 'Pueden ser de otro'; Desc = 'Nombre parecido o del mismo fabricante. Pueden ser de otro programa: marca solo lo que reconozcas.'; Bg = 'Paper3'; Fg = 'Red' }
}
$UnWhy = @{
    dir = 'Carpeta del programa'; prefetch = 'Rastro de ejecución (Prefetch)'; name = 'Se llama como el programa'; publisher = 'Del mismo fabricante'; similar = 'Nombre parecido'
    shortcut = 'Acceso directo'; service = 'Servicio'; task = 'Tarea programada'; entry = 'Su entrada en la lista de programas'; run = 'Arranque con Windows'; apppath = 'Ruta de la app'
    firewall = 'Regla del firewall'; com = 'Componente registrado'; filetype = 'Tipo de archivo o enlace'
}
$UnStep = @{ files = 'Buscando carpetas y archivos...'; shortcuts = 'Buscando accesos directos...'; services = 'Buscando servicios y tareas...'; registry = 'Buscando en el registro...'; sizes = 'Midiendo...' }

function New-UninstallPage {
    $root = [Windows.Controls.StackPanel]::new()
    $script:UnMsg = [Windows.Controls.StackPanel]::new(); [void]$root.Children.Add($script:UnMsg)
    $script:UnListView = [Windows.Controls.StackPanel]::new()
    $script:UnDetail = [Windows.Controls.StackPanel]::new(); $script:UnDetail.Visibility = 'Collapsed'
    $bar = New-Cols @('*', 'Auto'); $bar.Margin = '0,0,0,12'
    $script:UnSearch = [Windows.Controls.TextBox]::new(); $script:UnSearch.Style = $window.FindResource('Field'); $script:UnSearch.Height = 36; $script:UnSearch.Margin = '0,0,12,0'
    $script:UnSearch.ToolTip = T 'Buscar un programa'; [Windows.Automation.AutomationProperties]::SetName($script:UnSearch, (T 'Buscar un programa'))
    $script:UnSearch.Add_TextChanged({ Update-UninstallFilter })
    $script:PageSearch = $script:UnSearch   # Ctrl+F (core) focuses it, Esc empties it
    [void](Add-At $bar $script:UnSearch 0)
    $si = New-Icon 'magnifying-glass' 14 'Muted'; $si.HorizontalAlignment = 'Left'; $si.Margin = '12,0,0,0'; $si.IsHitTestVisible = $false; [void](Add-At $bar $si 0)
    $re = New-Btn 'Buscar de nuevo'; $re.Add_Click({ Read-UninstallList }); [void](Add-At $bar $re 1)
    $script:UnCount = New-Text '' 13 'Muted'; $script:UnCount.Margin = '2,0,0,10'
    $script:UnRowsBox = [Windows.Controls.StackPanel]::new()
    # the copies (the only undo of a removal) go on top, folded, with their count: not after hundreds of programs
    $script:UnCopies = [Windows.Controls.StackPanel]::new(); $script:UnCopies.Margin = '0,0,0,12'
    foreach ($x in $bar, $script:UnCopies, $script:UnCount, $script:UnRowsBox) { [void]$script:UnListView.Children.Add($x) }
    foreach ($x in $script:UnListView, $script:UnDetail) { [void]$root.Children.Add($x) }
    $script:UnRows = @(); $script:UnLoaded = $false
    $root
}
function Update-UninstallPage {
    if (-not $script:UnLoaded) { $script:UnLoaded = $true; Read-UninstallList }
    # opened from History > "Ver copias": the list view with the copies unfolded
    if ($script:UnShowCopies) {
        $script:UnShowCopies = $false; $script:UnCopiesOpen = $true
        if ($script:UnDetail.Visibility -eq 'Visible' -and -not $script:Busy) { $script:UnDetail.Visibility = 'Collapsed'; $script:UnListView.Visibility = 'Visible' }
    }
    Update-UninstallCopies
}

# ---------- list
function Read-UninstallList {
    if ($script:UnReading) { return }
    $script:UnReading = $true
    $script:UnCount.Text = T 'Leyendo los programas instalados...'
    Start-Bg -Work { param($A) . ([scriptblock]::Create($A.Engine)); Get-InstalledPrograms } -ArgList @(@{ Engine = $script:UnEngine }) -Done {
        param($r)
        $script:UnReading = $false
        $script:UnAll = @($r | Where-Object { $_ })
        $script:UnRowsBox.Children.Clear(); $script:UnRows = @()
        # the rows are added a few per turn so the window never stops
        $script:UnQueue = [Collections.Queue]::new(@($script:UnAll | Where-Object { -not $_.Hidden } | Sort-Object Name))
        Add-UninstallRows
    }
}
function Add-UninstallRows {
    $n = 0
    while ($script:UnQueue.Count -and $n -lt 6) {
        $n++; $app = $script:UnQueue.Dequeue()
        $row = [Windows.Controls.Border]::new(); $row.Style = $window.FindResource('RuleRow')
        $g = New-Cols @('46', '*', 'Auto', 'Auto')
        $ic = if ($app.Icon) { Get-ExeIcon $app.Icon 28 }
        if ($ic) { $ic.HorizontalAlignment = 'Left'; $ic.VerticalAlignment = 'Center'; [void](Add-At $g $ic 0) } else { $w = New-IconWell 'package' 32 'Cat-Interfaz'; $w.HorizontalAlignment = 'Left'; [void](Add-At $g $w 0) }
        $sp = [Windows.Controls.StackPanel]::new(); $sp.VerticalAlignment = 'Center'
        $nm = [Windows.Controls.TextBlock]::new(); $nm.Text = $app.Name; $nm.FontSize = 14.5; $nm.TextTrimming = 'CharacterEllipsis'; $nm.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, 'Ink'); [void]$sp.Children.Add($nm)
        $meta = @($app.Publisher, $app.Version, $(if ($app.Date) { $app.Date.ToString('d') })) | Where-Object { $_ }
        $mt = New-Text ($meta -join '  ·  ') 12.5 'Muted'; $mt.TextWrapping = 'NoWrap'; $mt.TextTrimming = 'CharacterEllipsis'; [void]$sp.Children.Add($mt)
        [void](Add-At $g $sp 1)
        if ($app.Size) { $sz = New-Text (Format-Size $app.Size) 13 'Ink2'; $sz.VerticalAlignment = 'Center'; $sz.Margin = '14,0,0,0'; [void](Add-At $g $sz 2) }
        $b = New-Btn 'Desinstalar'; $b.Margin = '16,0,0,0'; $b.VerticalAlignment = 'Center'; $b.Tag = $app; $b.Add_Click({ param($s) Open-UninstallDetail $s.Tag })
        [Windows.Automation.AutomationProperties]::SetName($b, "$(T 'Desinstalar') $($app.Name)")
        [void](Add-At $g $b 3)
        $row.Child = $g
        [void]$script:UnRowsBox.Children.Add($row); $script:UnRows += @{ Row = $row; App = $app; Btn = $b }
    }
    Update-UninstallFilter
    if ($script:UnQueue.Count) { [void]$window.Dispatcher.BeginInvoke([Action] { Add-UninstallRows }, [System.Windows.Threading.DispatcherPriority]::Background) }
    elseif ($script:UnLastKey) { Set-UninstallListFocus }
}
# back from a program: the keyboard returns to its row (or to the search box if it is gone)
function Set-UninstallListFocus {
    $key = $script:UnLastKey; $script:UnLastKey = $null
    $hit = $script:UnRows | Where-Object { $_.App.Key -eq $key -and $_.Row.Visibility -eq 'Visible' } | Select-Object -First 1
    $target = if ($hit) { $hit.Btn } else { $script:UnSearch }
    [void]$window.Dispatcher.BeginInvoke([Action] { if ($hit) { $hit.Row.BringIntoView() }; [void]$target.Focus() }.GetNewClosure(), [System.Windows.Threading.DispatcherPriority]::Input)
}
function Update-UninstallFilter {
    $q = $script:UnSearch.Text.Trim(); $n = 0
    foreach ($r in $script:UnRows) {
        $show = (-not $q) -or $r.App.Name.IndexOf($q, [StringComparison]::OrdinalIgnoreCase) -ge 0 -or $r.App.Publisher.IndexOf($q, [StringComparison]::OrdinalIgnoreCase) -ge 0
        $r.Row.Visibility = if ($show) { 'Visible' } else { 'Collapsed' }; if ($show) { $n++ }
    }
    $script:UnCount.Text = T $(if ($n -eq 1) { '1 programa' } else { "$n programas" })
}

# ---------- one program: 1) its uninstaller 2) what is left
function Open-UninstallDetail($App) {
    $script:UnApp = $App; $script:UnFacts = $null; $script:UnItems = @()
    $d = $script:UnDetail; $d.Children.Clear(); $script:UnMsg.Children.Clear()
    $script:UnListView.Visibility = 'Collapsed'; $d.Visibility = 'Visible'
    $script:UnChanged = $false
    $back = New-Btn 'Volver a la lista'; $back.HorizontalAlignment = 'Left'; $back.Margin = '0,0,0,14'; $back.Add_Click({ Close-UninstallDetail }); [void]$d.Children.Add($back)
    # the "Desinstalar" button that was pressed is now hidden: the keyboard goes to "Volver a la lista"
    [void]$window.Dispatcher.BeginInvoke([Action] { [void]$back.Focus() }.GetNewClosure(), [System.Windows.Threading.DispatcherPriority]::Input)
    $h = New-Cols @('58', '*')
    $ic = if ($App.Icon) { Get-ExeIcon $App.Icon 40 }
    if (-not $ic) { $ic = New-IconWell 'package' 40 'Cat-Interfaz' }
    $ic.HorizontalAlignment = 'Left'; $ic.VerticalAlignment = 'Center'; [void](Add-At $h $ic 0)
    $sp = [Windows.Controls.StackPanel]::new()
    $nm = [Windows.Controls.TextBlock]::new(); $nm.Text = $App.Name; $nm.FontSize = 20; $nm.FontWeight = 'SemiBold'; $nm.TextWrapping = 'Wrap'; $nm.FontFamily = $window.FindResource('Display'); $nm.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, 'Ink'); [void]$sp.Children.Add($nm)
    [void]$sp.Children.Add((New-Text ((@($App.Publisher, $App.Version) | Where-Object { $_ }) -join '  ·  ') 13 'Muted'))
    if ($App.Dir) { $mono = New-Mono $App.Dir 12 'Muted'; $mono.Margin = '0,3,0,0'; $mono.TextWrapping = 'Wrap'; [void]$sp.Children.Add($mono) }
    [void](Add-At $h $sp 1); [void]$d.Children.Add($h)
    $warn = [Windows.Controls.StackPanel]::new(); $warn.Margin = '0,12,0,0'; [void]$d.Children.Add($warn)
    if ($App.Name -match '(?i)redistributable|runtime|\.NET|\bSDK\b|\bCLR\b|WebView2|driver|controlador') { [void]$warn.Children.Add((New-InfoBar 'warning-octagon' 'Otros programas pueden necesitar este componente. No lo quites si no sabes para qué es.' 'warn')) }
    if (-not $script:IsAdmin) { [void]$warn.Children.Add((New-InfoBar 'lock-simple' 'Sin administrador puedes buscar restos, pero no desinstalar ni borrar nada.' 'warn' 'Reiniciar como admin' { Restart-AsAdmin })) }

    $script:UnRunBtn = New-Btn 'Desinstalar' -Primary; $script:UnScanBtn = New-Btn 'Buscar restos'
    $script:UnRunBtn.IsEnabled = $false; $script:UnScanBtn.IsEnabled = $false
    $script:UnRunBtn.Add_Click({ Invoke-UninstallRun ($null -ne $script:UnFacts.Quiet) }); $script:UnScanBtn.Add_Click({ Invoke-UninstallScan })
    $canRun = [bool]$App.Uninstall
    $i = 0
    foreach ($s in @('1. Desinstálalo', $(if ($canRun) { 'Comprobando cómo se desinstala...' } else { 'Este programa no tiene desinstalador: pasa al paso 2 para quitarlo a la fuerza.' }), $script:UnRunBtn), @('2. Busca lo que ha dejado', 'Carpetas, registro, servicios, tareas, accesos directos y reglas del firewall.', $script:UnScanBtn)) {
        $row = [Windows.Controls.Border]::new(); $row.Style = $window.FindResource('RuleRow'); if ($i -eq 0) { $row.Margin = '0,8,0,4' }
        $g = New-Cols @('*', 'Auto'); $tx = [Windows.Controls.StackPanel]::new(); $tx.VerticalAlignment = 'Center'
        [void]$tx.Children.Add((New-Text $s[0] 14.5 'Ink' 'SemiBold')); $sub = New-Text $s[1] 13 'Muted'; [void]$tx.Children.Add($sub)
        if ($i -eq 0) {
            $script:UnHow = $sub
            # for the programs that can also be uninstalled with their own window (to choose what to keep, for example)
            # a real Hyperlink: it takes the focus, answers Enter and Narrator reads it as a link
            $script:UnOwn = [Windows.Controls.TextBlock]::new(); $script:UnOwn.FontSize = 13; $script:UnOwn.Margin = '0,4,0,0'; $script:UnOwn.HorizontalAlignment = 'Left'; $script:UnOwn.Visibility = 'Collapsed'
            $hl = [Windows.Documents.Hyperlink]::new([Windows.Documents.Run]::new((T 'Abrir su propio desinstalador')))
            $hl.SetResourceReference([Windows.Documents.TextElement]::ForegroundProperty, 'AccentEdge'); $hl.Add_Click({ Invoke-UninstallRun $false })
            [void]$script:UnOwn.Inlines.Add($hl); [void]$tx.Children.Add($script:UnOwn)
        }
        [void](Add-At $g $tx 0); $s[2].Margin = '16,0,0,0'; $s[2].MinWidth = 130; $s[2].VerticalAlignment = 'Center'; [void](Add-At $g $s[2] 1)
        $row.Child = $g; [void]$d.Children.Add($row); $i++
    }
    $script:UnStatus = New-Text '' 13.5 'Ink2'; $script:UnStatus.Margin = '2,10,0,6'; [void]$d.Children.Add($script:UnStatus)
    $script:UnResults = [Windows.Controls.StackPanel]::new(); [void]$d.Children.Add($script:UnResults)
    # its folder and its .exe names are read now: after uninstalling they are gone
    Start-Bg -Work { param($A) . ([scriptblock]::Create($A.Engine)); Get-ProgramFacts $A.App $A.All } -ArgList @(@{ Engine = $script:UnEngine; App = $App; All = $script:UnAll }) -Done {
        param($r)
        $script:UnFacts = $r | Select-Object -First 1
        if (-not $script:UnFacts) { $script:UnStatus.Text = T 'No se pudo leer este programa. Vuelve a la lista y pulsa Buscar de nuevo.'; return }
        $own = [bool](Split-UninstallCommand $script:UnApp.Uninstall)
        $script:UnCanRun = $own -or $script:UnFacts.Quiet
        $script:UnHow.Text = T $(if ($script:UnFacts.Quiet) { 'Se desinstala desde aquí, sin abrir el programa.' } elseif ($own) { 'Este programa no admite desinstalarse sin su ventana: se abrirá y tendrás que seguir sus pasos.' } else { 'Este programa no tiene desinstalador: pasa al paso 2 para quitarlo a la fuerza.' })
        $script:UnOwn.Visibility = if ($own -and $script:UnFacts.Quiet) { 'Visible' } else { 'Collapsed' }
        $script:UnRunBtn.IsEnabled = [bool]$script:UnCanRun; $script:UnScanBtn.IsEnabled = $true
    }
}
function Close-UninstallDetail {
    $script:UnDetail.Visibility = 'Collapsed'; $script:UnListView.Visibility = 'Visible'
    $script:UnLastKey = if ($script:UnApp) { $script:UnApp.Key }
    # the list is read again only when something changed: otherwise focus and scroll stay where they were
    if ($script:UnChanged) { Read-UninstallList } else { Set-UninstallListFocus }
    Update-UninstallCopies
}

function Invoke-UninstallRun([bool]$Quiet) {
    if (-not (Confirm-Admin)) { return }
    if ($script:Busy) { return }
    $app = $script:UnApp
    $q = $script:UnFacts.Quiet
    $cmd = if ($Quiet) { "`"$($q.File)`" $($q.Args)" } else { $app.Uninstall }
    $msg = (T '¿Desinstalar este programa?') + "`n`n$($app.Name)`n`n" + $(if ($Quiet) { (T 'Se desinstala del todo, sin más preguntas. Ciérralo antes si lo tienes abierto.') + "`n`n" }) + (T 'Se va a ejecutar:') + "`n$cmd"
    if ([Windows.MessageBox]::Show($window, $msg, 'OptiEleven', 'OKCancel', 'Question') -ne 'OK') { return }
    # a machine entry runs as administrator: if its uninstaller sits where a normal user can write, say so once more
    $file = if ($Quiet) { $q.File } else { $sp = Split-UninstallCommand $app.Uninstall; if ($sp) { $sp.File } }
    if ($app.Scope -ne 'user' -and $file -and -not (Test-ProtectedLocation $file)) {
        $w = (T 'Este desinstalador está fuera de Archivos de programa y de Windows, en una carpeta que otros programas o usuarios pueden cambiar:') + "`n$file`n`n" + (T 'Se ejecutará como administrador. Continúa solo si confías en este programa.')
        if ([Windows.MessageBox]::Show($window, $w, 'OptiEleven', 'YesNo', 'Warning') -ne 'Yes') { return }
    }
    Write-Log "Desinstalando: $($app.Name)"
    $P = [hashtable]::Synchronized(@{ Stop = $false }); $script:UnStop = $P
    $script:UnWork = Show-Working (T 'Desinstalando') $(if ($Quiet) { $app.Name } else { T 'Sigue los pasos del desinstalador del programa. Cuando termine, se buscan los restos.' }) { $script:UnStop.Stop = $true }
    Set-Busy $true
    Start-Bg -Work { param($A, $P) . ([scriptblock]::Create($A.Engine)); @{ Code = (Start-ProgramUninstaller $A.App $A.Admin $A.Quiet $P) } } -ArgList @(@{ Engine = $script:UnEngine; App = $app; Admin = $script:IsAdmin; Quiet = $Quiet }) -Progress $P -Done {
        param($r)
        Close-Working $script:UnWork; Set-Busy $false
        $res = $r | Select-Object -First 1
        if (-not $res) { $script:UnStatus.Text = T 'No se pudo abrir su desinstalador (puede que falte el archivo). Pulsa Buscar restos para quitarlo a la fuerza; antes se guarda una copia.'; return }
        if ($script:UnStop.Stop) { $script:UnStatus.Text = T 'Has dejado de esperar. El desinstalador puede seguir en marcha: cuando acabe, pulsa Buscar restos.'; return }
        # 0x41303 / 0x41306: the task without administrator rights never ran (Task Scheduler off or blocked)
        if ($res.Code -in 267011, 267014) {
            Write-Log "Desinstalador de $($script:UnApp.Name): la tarea sin administrador no se inició ($($res.Code))" 'WARN'
            $script:UnStatus.Text = T 'Windows no pudo abrir su desinstalador sin permisos de administrador. Desinstálalo desde Configuración > Aplicaciones, o pulsa Buscar restos para quitarlo a la fuerza; antes se guarda una copia.'
            return
        }
        if (Test-Path -LiteralPath $script:UnApp.Key) {
            Write-Log "Desinstalador de $($script:UnApp.Name): terminó con el código $($res.Code)" 'WARN'
            $script:UnStatus.Text = T $(if ($script:UnOwn.Visibility -eq 'Visible') { 'El programa sigue en la lista. Ciérralo si está abierto y prueba otra vez, o abre su propio desinstalador.' } else { 'El programa sigue en la lista: lo has cancelado o aún no ha terminado. Cuando acabe, pulsa Buscar restos.' })
            return
        }
        Add-History 'uninstall' 'uninstall' "Desinstalado: $($script:UnApp.Name)"; $script:UnChanged = $true
        if ($res.Code -in 3010, 1641) { [void]$script:UnMsg.Children.Add((New-InfoBar 'arrows-clockwise' 'Reinicia el equipo para terminar de desinstalarlo.' 'warn')) }
        Invoke-UninstallScan
    }
}
function Invoke-UninstallScan {
    if ($script:Busy -or $script:UnScanning) { return }
    $app = $script:UnApp
    if ((Test-Path -LiteralPath $app.Key) -and [Windows.MessageBox]::Show($window, (T 'Este programa sigue instalado. Si borras lo que se encuentre, lo quitas a la fuerza, sin su desinstalador. ¿Buscar de todas formas?'), 'OptiEleven', 'YesNo', 'Warning') -ne 'Yes') { return }
    $script:UnScanning = $true; $script:UnResults.Children.Clear(); $script:UnItems = @()
    $script:UnRunBtn.IsEnabled = $false; $script:UnScanBtn.IsEnabled = $false
    $script:UnScanFor = $app.Key
    $load = New-Loader (T 'Buscando restos...'); $load.Margin = '0,6,0,0'; [void]$script:UnResults.Children.Add($load)
    $P = [hashtable]::Synchronized(@{ Step = '' })
    Start-Bg -Work { param($A, $P) . ([scriptblock]::Create($A.Engine)); @{ Items = @(Find-Leftovers $A.App $A.Facts $P) } } -ArgList @(@{ Engine = $script:UnEngine; App = $app; Facts = $script:UnFacts }) -Progress $P -OnTick {
        param($P) if ($P.Step -and $script:UnApp.Key -eq $script:UnScanFor) { $script:UnStatus.Text = T $UnStep[$P.Step] }
    } -Done {
        param($r)
        $script:UnScanning = $false
        if ($script:UnApp.Key -ne $script:UnScanFor) { return }   # another program was opened meanwhile
        $script:UnRunBtn.IsEnabled = [bool]$script:UnCanRun -and (Test-Path -LiteralPath $script:UnApp.Key); $script:UnScanBtn.IsEnabled = $true
        $script:UnResults.Children.Clear()
        $res = $r | Select-Object -First 1
        if (-not $res) { $script:UnStatus.Text = T 'No se pudo terminar la búsqueda. Pulsa Buscar restos otra vez; si se repite, los detalles están en Actividad.'; return }
        $script:UnItems = @($res.Items)
        Show-UninstallItems
    }
}

function Show-UninstallItems {
    $box = $script:UnResults; $box.Children.Clear(); $script:UnGroups = @(); $script:UnAllBtns = @()
    $n = $script:UnItems.Count
    if (-not $n) { $script:UnStatus.Text = T 'No queda nada de este programa.'; return }
    $script:UnStatus.Text = T "$n restos encontrados"
    foreach ($lv in $UnLevels.Keys) {
        $its = @($script:UnItems | Where-Object Level -eq $lv); if (-not $its.Count) { continue }
        $def = $UnLevels[$lv]
        $hd = New-Cols @('Auto', '*', 'Auto'); $hd.Margin = '2,16,0,8'
        $ch = New-Chip $def.Name $def.Bg $def.Fg; [void](Add-At $hd $ch 0)
        $ds = New-Text $def.Desc 13 'Muted'; $ds.VerticalAlignment = 'Center'; $ds.Margin = '4,0,12,0'; [void](Add-At $hd $ds 1)
        $all = New-Btn 'Marcar todo'; $all.Tag = $lv
        $all.Add_Click({ param($s) $gs = @($script:UnGroups | Where-Object Level -eq $s.Tag); $on = @($gs | Where-Object { -not $_.Switch.IsChecked }).Count -gt 0; foreach ($x in $gs) { $x.Switch.IsChecked = $on }; Update-UninstallTotal })
        [void](Add-At $hd $all 2); [void]$box.Children.Add($hd); $script:UnAllBtns += [pscustomobject]@{ Level = $lv; Btn = $all; Name = $def.Name }
        # folders one by one; long series of the same thing (100 file types) in a single row
        $groups = foreach ($gr in $its | Group-Object { if ($_.Kind -eq 'Folder' -or $_.Why -in 'entry', 'service', 'task') { "$($_.Kind)$($_.Path)" } else { $_.Why } }) { if ($gr.Count -gt 4) { , @($gr.Group) } else { foreach ($x in $gr.Group) { , @($x) } } }
        foreach ($gi in $groups) {
            $gi = @($gi); $first = $gi[0]
            $row = [Windows.Controls.Border]::new(); $row.Style = $window.FindResource('RuleRow')
            $g = New-Cols @('*', 'Auto', 'Auto'); $tx = [Windows.Controls.StackPanel]::new(); $tx.VerticalAlignment = 'Center'
            $title = T $UnWhy[$first.Why]; if ($gi.Count -gt 1) { $title = "$title ($($gi.Count))" }
            [void]$tx.Children.Add((New-Text $title 14 'Ink'))
            $label = { param($i) if ($i.Kind -eq 'RegValue') { if ($i.Why -eq 'firewall') { $i.Name } else { "$($i.Path)\$($i.Name)" } } else { $i.Path } }
            $lines = @($gi | ForEach-Object { & $label $_ })
            $mono = New-Mono $lines[0] 12 'Muted'; $mono.TextTrimming = 'CharacterEllipsis'; $mono.ToolTip = (@($lines | Select-Object -First 40) -join "`n"); [void]$tx.Children.Add($mono)
            [void](Add-At $g $tx 0)
            $size = [double]($gi | Measure-Object Size -Sum).Sum
            if ($size) { $sz = New-Text (Format-Size $size) 13 'Ink2'; $sz.VerticalAlignment = 'Center'; $sz.Margin = '14,0,0,0'; [void](Add-At $g $sz 1) }
            $sw = New-Switch; $sw.Margin = '16,0,0,0'; $sw.IsChecked = ($lv -eq 'safe'); $sw.Add_Click({ Update-UninstallTotal })
            [Windows.Automation.AutomationProperties]::SetName($sw, "$title $($lines[0])")
            [void](Add-At $g $sw 2); $row.Child = $g; [void]$box.Children.Add($row)
            $script:UnGroups += [pscustomobject]@{ Level = $lv; Items = $gi; Switch = $sw; Size = $size }
        }
    }
    $script:UnDelBtn = New-Btn '' -Primary; $script:UnDelBtn.MinHeight = 44; $script:UnDelBtn.Padding = '24,0'; $script:UnDelBtn.HorizontalAlignment = 'Left'; $script:UnDelBtn.Margin = '0,18,0,0'
    # without administrator rights it stays active: Confirm-Admin explains and offers to reopen the panel (no silent grey buttons)
    if (-not $script:IsAdmin) { $script:UnDelBtn.ToolTip = T 'Necesita permisos de administrador' }
    $script:UnDelBtn.Add_Click({ Invoke-UninstallRemove }); [void]$box.Children.Add($script:UnDelBtn)
    $note = New-Text 'Antes de borrar se guarda una copia de todo. Para recuperarla: Desinstalador > Copias de lo borrado (arriba de la lista), o Historial > Ver copias.' 13 'Muted'; $note.Margin = '2,8,0,0'; [void]$box.Children.Add($note)
    Update-UninstallTotal
}
function Get-UninstallSelected { @($script:UnGroups | Where-Object { $_.Switch.IsChecked } | ForEach-Object { $_.Items }) }
function Update-UninstallTotal {
    $sel = Get-UninstallSelected; $sz = [double]($sel | Measure-Object Size -Sum).Sum
    $script:UnDelBtn.Content = T "Borrar $($sel.Count) restos ($(Format-Size $sz))"
    $script:UnDelBtn.IsEnabled = $sel.Count -gt 0 -and -not $script:Busy
    # "Marcar todo" says what it will do, and Narrator hears which level it is for
    foreach ($a in @($script:UnAllBtns)) {
        $full = @($script:UnGroups | Where-Object { $_.Level -eq $a.Level -and -not $_.Switch.IsChecked }).Count -eq 0
        $a.Btn.Content = T $(if ($full) { 'Desmarcar todo' } else { 'Marcar todo' })
        [Windows.Automation.AutomationProperties]::SetName($a.Btn, "$($a.Btn.Content): $(T $a.Name)")
    }
}

function Invoke-UninstallRemove {
    if (-not (Confirm-Admin)) { return }
    if ($script:SecureOk -eq $false) { [void][Windows.MessageBox]::Show($window, (T 'La carpeta segura de OptiEleven no es de fiar: esta acción no se puede hacer ahora. Mira Actividad (activa «Mostrar detalles técnicos»).'), 'OptiEleven', 'OK', 'Warning'); return }
    $sel = Get-UninstallSelected; if (-not $sel.Count -or $script:Busy) { return }
    $by = foreach ($lv in $UnLevels.Keys) { $c = @($sel | Where-Object Level -eq $lv).Count; if ($c) { "  - $(T $UnLevels[$lv].Name)$(T ': ')$c" } }
    $msg = (T '¿Borrar los restos marcados?') + "`n`n$($script:UnApp.Name)`n" + ($by -join "`n") + "`n`n" + (T 'Se cierran los programas que se estén ejecutando desde esas carpetas. Se guarda una copia para restaurarlo.')
    if ([Windows.MessageBox]::Show($window, $msg, 'OptiEleven', 'OKCancel', 'Warning') -ne 'OK') { return }
    Set-Busy $true; $script:UnRemoved = $sel
    $script:UnWork = Show-Working (T 'Borrando restos') (T 'Guardando la copia...')
    $P = [hashtable]::Synchronized(@{ Index = 0; Count = 1; Current = '' })
    Start-Bg -Work { param($A, $P) . ([scriptblock]::Create($A.Engine)); Remove-Leftovers $A.App $A.Items $A.Facts $A.Root $P } -ArgList @(@{ Engine = $script:UnEngine; App = $script:UnApp; Items = $sel; Facts = $script:UnFacts; Root = $script:UnBackups }) -Progress $P -OnTick {
        param($P) if ($P.Current) { $script:UnWork.Detail.Text = $P.Current; Set-WorkingProgress $script:UnWork ($P.Index / [math]::Max(1, $P.Count)) }
    } -Done {
        param($r)
        Close-Working $script:UnWork; Set-Busy $false
        $res = $r | Select-Object -First 1
        $script:UnMsg.Children.Clear()
        if (-not $res) { [void]$script:UnMsg.Children.Add((New-InfoBar 'warning-octagon' 'No se pudo terminar de borrar. Lo que se llegó a mover está en la copia.' 'warn')); Invoke-UninstallScanQuiet; return }
        $msg = "Borrados $($res.Done) restos de $($script:UnApp.Name) ($(Format-Size $res.Bytes))"
        Write-Log $msg 'OK'
        # only what really went into the copy (a locked folder is there only in part)
        $changes = @(@($res.DonePaths) | Select-Object -First 15 | ForEach-Object { @{ what = $_; before = 'existe'; after = 'en la copia' } }) +
                   @(@($res.PartialPaths) | Select-Object -First 5 | ForEach-Object { @{ what = $_; before = 'existe'; after = 'en la copia, en parte' } })
        Add-History 'uninstall' 'leftovers' $msg -Changes $changes
        $script:UnChanged = $true
        # the undo right where the user looks: the success notice restores this copy
        if ($res.Backup) {
            $script:UnLastCopy = [pscustomobject]@{ Path = $res.Backup; App = $script:UnApp.Name }
            [void]$script:UnMsg.Children.Add((New-InfoBar 'check' $msg 'ok' 'Restaurar' { Invoke-UninstallCopy $script:UnLastCopy 'restore' }))
        }
        else { [void]$script:UnMsg.Children.Add((New-InfoBar 'check' $msg 'ok')) }
        $f = @($res.Failed)
        if ($f.Count) {
            foreach ($x in $f) { Write-Log "No se pudo borrar $($x.path): $($x.error)" 'WARN' }
            $script:UnFailedList = @($f | ForEach-Object { "$($_.path)  ($($_.error))" })
            $bar = New-InfoBar 'warning-octagon' "$($f.Count) no se pudieron borrar: están en uso o protegidos. Reinicia el equipo y vuelve a buscar." 'warn' 'Ver cuáles' { Show-UninstallFailed }
            $bar.ToolTip = (@($script:UnFailedList | Select-Object -First 15) -join "`n"); [void]$script:UnMsg.Children.Add($bar)
        }
        Update-UninstallCopies
        Invoke-UninstallScanQuiet
    }
}
# after removing: shows what is left without asking again
function Invoke-UninstallScanQuiet {
    $gone = Get-UninstallSelected
    $script:UnItems = @($script:UnItems | Where-Object { $x = $_; switch ($x.Kind) {
        'RegValue' { $k = Get-Item -LiteralPath $x.Path -ErrorAction SilentlyContinue; $k -and $k.GetValueNames() -contains $x.Name }
        'Service'  { Test-Path -LiteralPath "HKLM:\SYSTEM\CurrentControlSet\Services\$($x.Path)" }
        'Task'     { $gone -notcontains $x }
        default    { Test-Path -LiteralPath $x.Path } } })
    Show-UninstallItems
}
# the full list of what failed (the notice only has room for the count), with the reason of each one
function Show-UninstallFailed {
    $l = @($script:UnFailedList); if (-not $l.Count) { return }
    $more = if ($l.Count -gt 30) { "`n... (+$($l.Count - 30))" } else { '' }
    [void][Windows.MessageBox]::Show($window, (T 'Lo que no se pudo hacer:') + "`n`n" + (@($l | Select-Object -First 30) -join "`n") + $more, 'OptiEleven', 'OK', 'Information')
}

# ---------- copies
function Update-UninstallCopies {
    $b = $script:UnCopies; $b.Children.Clear()
    if ($script:SecureOk -eq $false) { return }
    $list = @(Get-LeftoverBackups $script:UnBackups); if (-not $list.Count) { return }
    # folded header with the count; opening it shows one row per copy
    $hb = [Windows.Controls.Button]::new(); $hb.Style = $window.FindResource('Btn'); $hb.HorizontalAlignment = 'Left'; $hb.Padding = '12,0'; $hb.MinHeight = 36
    $hp = [Windows.Controls.StackPanel]::new(); $hp.Orientation = 'Horizontal'
    $hi = New-Icon 'archive' 14 'Ink2'; $hi.Margin = '0,0,8,0'; $hi.VerticalAlignment = 'Center'; [void]$hp.Children.Add($hi)
    $ht = New-Text "Copias de lo borrado ($($list.Count))" 14 'Ink' 'SemiBold'; $ht.VerticalAlignment = 'Center'; [void]$hp.Children.Add($ht)
    $hs = New-Text $(if ($script:UnCopiesOpen) { 'Ocultar' } else { 'Mostrar' }) 13 'Muted'; $hs.Margin = '12,0,0,0'; $hs.VerticalAlignment = 'Center'; [void]$hp.Children.Add($hs)
    $hb.Content = $hp; [Windows.Automation.AutomationProperties]::SetName($hb, $ht.Text)
    $hb.Add_Click({ $script:UnCopiesOpen = -not $script:UnCopiesOpen; Update-UninstallCopies })
    [void]$b.Children.Add($hb)
    if (-not $script:UnCopiesOpen) { return }
    foreach ($c in $list) {
        $row = [Windows.Controls.Border]::new(); $row.Style = $window.FindResource('RuleRow')
        $g = New-Cols @('*', 'Auto', 'Auto'); $tx = [Windows.Controls.StackPanel]::new(); $tx.VerticalAlignment = 'Center'
        $nm = [Windows.Controls.TextBlock]::new(); $nm.Text = $c.App; $nm.FontSize = 14.5; $nm.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, 'Ink'); [void]$tx.Children.Add($nm)
        [void]$tx.Children.Add((New-Text "$($c.Time.ToString('g'))  ·  $(T "$($c.Items.Count) restos")  ·  $(Format-Size $c.Size)" 12.5 'Muted')); [void](Add-At $g $tx 0)
        # active also without administrator rights: Confirm-Admin explains and offers to reopen the panel
        $r = New-Btn 'Restaurar'; $r.Margin = '12,0,8,0'; $r.Tag = $c; $r.Add_Click({ param($s) Invoke-UninstallCopy $s.Tag 'restore' }); [void](Add-At $g $r 1)
        $x = New-Btn 'Borrar para siempre'; $x.Tag = $c; $x.Add_Click({ param($s) Invoke-UninstallCopy $s.Tag 'delete' }); [void](Add-At $g $x 2)
        [Windows.Automation.AutomationProperties]::SetName($r, "$(T 'Restaurar'): $($c.App)"); [Windows.Automation.AutomationProperties]::SetName($x, "$(T 'Borrar para siempre'): $($c.App)")
        if (-not $script:IsAdmin) { foreach ($btn in $r, $x) { $btn.ToolTip = T 'Necesita permisos de administrador' } }
        $row.Child = $g; [void]$b.Children.Add($row)
    }
}
function Invoke-UninstallCopy($Copy, [string]$Act) {
    if (-not (Confirm-Admin)) { return }
    if ($script:SecureOk -eq $false) { [void][Windows.MessageBox]::Show($window, (T 'La carpeta segura de OptiEleven no es de fiar: esta acción no se puede hacer ahora. Mira Actividad (activa «Mostrar detalles técnicos»).'), 'OptiEleven', 'OK', 'Warning'); return }
    if ($script:Busy) { return }
    # a notice can outlive its copy (restored or deleted from the list meanwhile)
    if (-not $Copy -or -not (Test-Path -LiteralPath $Copy.Path)) { Update-UninstallCopies; return }
    $q = if ($Act -eq 'restore') { T '¿Volver a poner todo en su sitio?' } else { T '¿Borrar esta copia para siempre? Ya no se podrá restaurar.' }
    if ([Windows.MessageBox]::Show($window, "$q`n`n$($Copy.App)", 'OptiEleven', 'OKCancel', $(if ($Act -eq 'restore') { 'Question' } else { 'Warning' })) -ne 'OK') { return }
    Set-Busy $true
    $script:UnWork = Show-Working (T $(if ($Act -eq 'restore') { 'Restaurando' } else { 'Borrando la copia' })) $Copy.App
    $script:UnCopyJob = @{ App = $Copy.App; Act = $Act }
    Start-Bg -Work {
        param($A) . ([scriptblock]::Create($A.Engine))
        if ($A.Act -eq 'restore') { $n = [Collections.Generic.List[string]]::new(); @{ Errors = @(Restore-Leftovers $A.Path $n); Reboot = $n.Contains('reboot') } }
        else { Remove-LeftoverBackup $A.Path $A.Root; @{ Errors = @() } }
    } -ArgList @(@{ Engine = $script:UnEngine; Path = $Copy.Path; Root = $script:UnBackups; Act = $Act }) -Done {
        param($r)
        Close-Working $script:UnWork; Set-Busy $false
        $res = $r | Select-Object -First 1; $j = $script:UnCopyJob; $errs = if ($res) { @($res.Errors) } else { @('?') }
        $script:UnMsg.Children.Clear()
        if ($errs.Count) {
            foreach ($e in $errs) { Write-Log "Copia: $e" 'WARN' }
            $script:UnFailedList = @($errs)
            $bar = New-InfoBar 'warning-octagon' 'No se pudo terminar. Lo que falta sigue en la copia.' 'warn' 'Ver cuáles' { Show-UninstallFailed }; $bar.ToolTip = (@($errs | Select-Object -First 15) -join "`n"); [void]$script:UnMsg.Children.Add($bar)
        }
        else {
            $msg = if ($j.Act -eq 'restore') { "Restaurado: $($j.App)" } else { "Copia borrada: $($j.App)" }
            Write-Log $msg 'OK'; Add-History 'uninstall' $j.Act $msg; [void]$script:UnMsg.Children.Add((New-InfoBar 'check' $msg 'ok'))
        }
        # a service is back in the registry, but Windows only loads services when it starts
        if ($res -and $res.Reboot) { Write-Log 'Reinicia para terminar de restaurar' 'WARN'; [void]$script:UnMsg.Children.Add((New-InfoBar 'arrows-clockwise' 'Reinicia para terminar de restaurar' 'warn')) }
        Read-UninstallList; Update-UninstallCopies
    }
}
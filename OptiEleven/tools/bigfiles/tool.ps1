# "Large and duplicate files" module: what takes the most space in the folders of the user, what is there twice, and the downloads nobody
# has touched for months. The search is [GP.BigFiles] (C#, in OptiEleven.ps1). Everything goes to the recycle bin.

. (Join-Path $PSScriptRoot 'engine.ps1')
$BigRows = 40   # rows of each list; the rest in one line

function Start-BigScan {
    if ($script:BigScanning) { [GP.BigFiles]::Cancel = $true; return }
    $script:BigScanning = $true; $script:BigPlace = Get-BigPlace $script:BigDrive; $script:BigBody.Children.Clear(); $script:BigMarked = @{}
    Update-BigTotal
    Start-Bg -Work { param($A) , ([GP.BigFiles]::Scan($A.Roots, $A.Skip, $A.Downloads, 100MB, [DateTime]::UtcNow.AddMonths(-3).ToFileTimeUtc())) } -ArgList @($script:BigPlace) -Progress ([hashtable]::Synchronized(@{})) -OnTick {
        param($P)
        $n = [GP.BigFiles]::Bytes
        $script:BigSay.Text = T $(if ($n) { "Comparando los que parecen iguales: $(Format-Size $n)" } else { "$('{0:N0}' -f [GP.BigFiles]::Files) archivos mirados" })
    } -Done {
        param($r)
        $script:BigScanning = $false
        if ([GP.BigFiles]::Cancel -or -not $r -or -not $r[0]) { $script:BigData = $null; Update-BigTotal; $script:BigSay.Text = T 'Búsqueda cancelada.'; return }
        $script:BigData = @{ Large = @($r[0][0]); Same = @(foreach ($g in $r[0][1]) { , (Sort-BigGroup $g $script:BigPlace.Downloads) }); Old = @($r[0][2]) }
        Write-Log "Archivos grandes y repetidos: $($script:BigData.Large.Count) grandes, $($script:BigData.Same.Count) repetidos, $($script:BigData.Old.Count) descargas antiguas." 'OK'
        Show-BigResult
    }
}

function Update-BigTotal {
    $sum = [double]0; $n = 0; foreach ($f in $script:BigMarked.Values) { if ($f) { $sum += $f.Size; $n++ } }
    $script:BigTotal.Text = if ($script:BigScanning) { T 'Buscando...' } elseif ($n) { Format-Size $sum } elseif ($script:BigData) { T 'Marca lo que sobra' } else { T 'Encuentra lo que ocupa' }
    $script:BigSay.Text = T $(if ($n -eq 1) { 'Un archivo marcado. Va a la papelera: puedes recuperarlo.' } elseif ($n) { "$n archivos marcados. Van a la papelera: puedes recuperarlos." } else { 'Tus vídeos, fotos, documentos y descargas. No mira en Windows, los programas ni los juegos.' })
    $script:BigScan.Content = T $(if ($script:BigScanning) { 'Cancelar' } else { 'Buscar' })
    foreach ($b in $script:BigGo, $script:BigEnd) { if ($b) { $b.IsEnabled = $n -gt 0 -and -not $script:BigScanning } }
}

function New-BigRow($File, [bool]$Stays) {
    $row = [Windows.Controls.Border]::new(); $row.Style = $window.FindResource('RuleRow'); $row.Padding = '14,8'
    $g = New-Cols @('*', 'Auto', 'Auto', '96')
    $sp = [Windows.Controls.StackPanel]::new(); $sp.VerticalAlignment = 'Center'
    $n = New-Text ([IO.Path]::GetFileName($File.Path)) 14 'Ink' 'Medium'; $n.TextWrapping = 'NoWrap'; $n.TextTrimming = 'CharacterEllipsis'; $n.ToolTip = $File.Path
    $w = New-Text "$([IO.Path]::GetDirectoryName($File.Path))  ·  $([DateTime]::FromFileTime($File.Written).ToString('d'))" 12 'Muted'; $w.TextWrapping = 'NoWrap'; $w.TextTrimming = 'CharacterEllipsis'
    [void]$sp.Children.Add($n); [void]$sp.Children.Add($w); [void](Add-At $g $sp 0)
    $z = New-Mono (Format-Size $File.Size) 13 'Ink'; $z.Margin = '16,0,8,0'; $z.VerticalAlignment = 'Center'; [void](Add-At $g $z 1)
    $b = New-Btn 'Ver'; $b.MinHeight = 30; $b.Padding = '10,0'; $b.FontSize = 12.5; $b.Tag = $File.Path; $b.VerticalAlignment = 'Center'
    [Windows.Automation.AutomationProperties]::SetName($b, "$(T 'Ver en su carpeta'): $($n.Text)"); $b.ToolTip = T 'Ver en su carpeta'
    $b.Add_Click({ param($s) Start-Process explorer.exe -ArgumentList "/select,`"$($s.Tag)`"" }); [void](Add-At $g $b 2)
    if ($Stays) { $c = New-Chip 'Se queda' 'AccentSoft' 'Accent'; $c.Margin = '0'; $c.HorizontalAlignment = 'Right'; $c.VerticalAlignment = 'Center'; [void](Add-At $g $c 3) }
    else {
        $sw = New-Switch; $sw.HorizontalAlignment = 'Right'; $sw.Tag = $File; $sw.IsChecked = [bool]$script:BigMarked[$File.Path]; [Windows.Automation.AutomationProperties]::SetName($sw, $n.Text)
        # the same file can be in two lists: both switches go together
        $sw.Add_Click({ param($s) $on = [bool]$s.IsChecked; $script:BigMarked[$s.Tag.Path] = $(if ($on) { $s.Tag }); foreach ($x in $script:BigSwitches) { if ($x.Tag.Path -eq $s.Tag.Path) { $x.IsChecked = $on } }; Update-BigTotal })
        $script:BigSwitches += $sw; [void](Add-At $g $sw 3)
    }
    $row.Child = $g; $row
}

function Add-BigList([string]$Head, [string]$Note, $Rows, [int]$More, [scriptblock]$All) {
    $h = New-Cols @('*', 'Auto'); $h.Margin = '0,18,0,6'; $sp = [Windows.Controls.StackPanel]::new()
    [void]$sp.Children.Add((New-Section $Head)); [void]$sp.Children.Add((New-Text $Note 13 'Muted')); [void](Add-At $h $sp 0)
    if ($All) { $b = New-Btn 'Marcar las copias'; $b.VerticalAlignment = 'Bottom'; $b.Add_Click($All); [void](Add-At $h $b 1) }
    [void]$script:BigBody.Children.Add($h)
    foreach ($r in $Rows) { [void]$script:BigBody.Children.Add($r) }
    if ($More -gt 0) { $m = New-Text (T "y $More más, más pequeños") 12.5 'Muted'; $m.Margin = '4,8,0,0'; [void]$script:BigBody.Children.Add($m) }
}

function Show-BigResult {
    $d = $script:BigData; $script:BigBody.Children.Clear(); $script:BigSwitches = @()
    if ($d.Same.Count) {
        $waste = [double]0; foreach ($g in $d.Same) { $waste += $g[0].Size * ($g.Count - 1) }
        $rows = foreach ($g in @($d.Same | Select-Object -First $BigRows)) { $first = $true; foreach ($f in $g) { New-BigRow $f $first; $first = $false } }
        Add-BigList 'Repetidos' "Son iguales byte a byte. Sobran $(Format-Size $waste)." $rows ($d.Same.Count - $BigRows) {
            foreach ($g in @($script:BigData.Same | Select-Object -First $BigRows)) { foreach ($f in @($g | Select-Object -Skip 1)) { $script:BigMarked[$f.Path] = $f } }
            foreach ($x in $script:BigSwitches) { $x.IsChecked = [bool]$script:BigMarked[$x.Tag.Path] }; Update-BigTotal
        }
    }
    if ($d.Old.Count) { Add-BigList 'Descargas olvidadas' 'Llevan más de tres meses en Descargas sin que nadie las toque.' @($d.Old | Select-Object -First $BigRows | ForEach-Object { New-BigRow $_ $false }) ($d.Old.Count - $BigRows) }
    if ($d.Large.Count) { Add-BigList 'Los más grandes' 'Archivos de más de 100 MB.' @($d.Large | Select-Object -First $BigRows | ForEach-Object { New-BigRow $_ $false }) ($d.Large.Count - $BigRows) }
    if (-not ($d.Same.Count + $d.Old.Count + $d.Large.Count)) { [void]$script:BigBody.Children.Add((New-Text 'Aquí no sobra nada: ni archivos grandes, ni repetidos, ni descargas olvidadas.' 14 'Ink2')) }
    else {   # the same button again where the lists end: the one of the top is out of sight by then
        $script:BigEnd = New-Btn 'Mover a la papelera' -Primary; $script:BigEnd.MinHeight = 40; $script:BigEnd.Margin = '0,18,0,0'; $script:BigEnd.HorizontalAlignment = 'Right'
        $script:BigEnd.Add_Click({ Start-BigRecycle }); [void]$script:BigBody.Children.Add($script:BigEnd)
    }
    Update-BigTotal
}

function Start-BigRecycle {
    if (-not (Confirm-Admin)) { return }
    $files = @(Get-BigToRecycle $script:BigMarked $script:BigData.Same); if (-not $files.Count) { return }
    $sum = [double]0; foreach ($f in $files) { $sum += $f.Size }
    $list = @($files | Select-Object -First 6 | ForEach-Object { $_.Path }); if ($files.Count -gt 6) { $list += T "y $($files.Count - 6) más" }
    if ([Windows.MessageBox]::Show($window, "$(T '¿Mover a la papelera de reciclaje?')`n`n$($list -join "`n")`n`n$(Format-Size $sum)", 'OptiEleven', 'OKCancel', 'Warning') -ne 'OK') { return }
    $script:BigWork = Show-Working (T 'Moviendo a la papelera') ''; $script:BigCount = $files.Count
    Start-Bg -Work $BigRecycleWork -ArgList @(@{ Files = $files; Same = ${function:Test-BigSame}.ToString() }) -Progress ([hashtable]::Synchronized(@{ Index = 0; Current = '' })) -OnTick {
        param($P) $script:BigWork.Detail.Text = [IO.Path]::GetFileName($P.Current); Set-WorkingProgress $script:BigWork ($P.Index / $script:BigCount)
    } -Done {
        param($r)
        Close-Working $script:BigWork
        $gone = @{}; $sum = [double]0; $chg = @(); $stuck = 0
        foreach ($x in $r) { if ($x.Gone) { $gone[$x.Path] = $true; $sum += $x.Size; $chg += [ordered]@{ what = $x.Path; before = (Format-Size $x.Size); after = 'en la papelera' } } else { $stuck++; if ($x.Err -and $x.Err -ne 'changed') { Write-Log "Archivos grandes y repetidos: $($x.Err)" 'WARN' } } }
        if ($chg.Count) { $m = "Archivos grandes y repetidos: $($chg.Count) a la papelera, $(Format-Size $sum)."; Write-Log $m 'OK'; Add-History 'bigfiles' 'recycle' $m '' $true $chg }
        $d = $script:BigData; $script:BigMarked = @{}
        foreach ($k in 'Large', 'Old') { $d[$k] = @($d[$k] | Where-Object { -not $gone[$_.Path] }) }
        $d.Same = @(foreach ($g in $d.Same) { $left = @($g | Where-Object { -not $gone[$_.Path] }); if ($left.Count -gt 1) { , $left } })
        Show-BigResult
        if ($chg.Count) { $script:BigSay.Text = T "$(Format-Size $sum) en la papelera. El espacio vuelve al vaciarla." }
        if ($stuck) { [void][Windows.MessageBox]::Show($window, (T 'Algunos archivos no se han podido mover: están en uso o han cambiado desde la búsqueda.'), 'OptiEleven', 'OK', 'Warning') }
    }
}

function New-BigFilesPage {
    $root = [Windows.Controls.StackPanel]::new(); $script:BigMarked = @{}; $script:BigData = $null; $script:BigSwitches = @(); $script:BigDrive = ''; $script:BigFirst = $true
    $hero = [Windows.Controls.Border]::new(); $hero.CornerRadius = 8; $hero.Padding = '20,18'; $hero.BorderThickness = 1
    $hero.SetResourceReference([Windows.Controls.Border]::BackgroundProperty, 'Glass'); $hero.SetResourceReference([Windows.Controls.Border]::BorderBrushProperty, 'GlassEdge')
    $hg = New-Cols @('Auto', '*', 'Auto'); [void](Add-At $hg (New-IconWell 'files' 48 'Accent') 0)
    $ht = [Windows.Controls.StackPanel]::new(); $ht.Margin = '18,0'; $ht.VerticalAlignment = 'Center'
    $script:BigTotal = New-Text '' 24 'Ink' 'SemiBold'; $script:BigTotal.FontFamily = $window.FindResource('Display'); $script:BigSay = New-Text '' 13 'Muted'
    [void]$ht.Children.Add($script:BigTotal); [void]$ht.Children.Add($script:BigSay); [void](Add-At $hg $ht 1)
    $script:BigGo = New-Btn 'Mover a la papelera' -Primary; $script:BigGo.MinHeight = 46; $script:BigGo.VerticalAlignment = 'Center'; $script:BigGo.Add_Click({ Start-BigRecycle }); [void](Add-At $hg $script:BigGo 2)
    $hero.Child = $hg; [void]$root.Children.Add($hero)
    # where to look
    $bar = [Windows.Controls.WrapPanel]::new(); $bar.Margin = '0,12,0,0'; $script:BigWhere = @()
    $places = @(, @('', (T 'Mis carpetas'))) + @([IO.DriveInfo]::GetDrives() | Where-Object { $_.DriveType -eq 'Fixed' -and $_.IsReady } | ForEach-Object { , @($_.Name, "$(T 'Todo el disco') $($_.Name.TrimEnd('\'))") })
    foreach ($p in $places) {
        $b = [Windows.Controls.Primitives.ToggleButton]::new(); $b.Style = $window.FindResource('TabToggle'); $b.Content = $p[1]; $b.Tag = $p[0]; $b.IsChecked = -not $p[0]
        $b.Add_Click({ param($s) $new = $script:BigDrive -ne $s.Tag -and -not $script:BigScanning; if ($new) { $script:BigDrive = $s.Tag }; foreach ($x in $script:BigWhere) { $x.IsChecked = $x.Tag -eq $script:BigDrive }; if ($new) { Start-BigScan } })
        [void]$bar.Children.Add($b); $script:BigWhere += $b
    }
    $script:BigScan = New-Btn 'Buscar'; $script:BigScan.Margin = '8,0,0,8'; $script:BigScan.MinHeight = 30; $script:BigScan.FontSize = 12.5; $script:BigScan.Padding = '14,0'; $script:BigScan.Add_Click({ Start-BigScan }); [void]$bar.Children.Add($script:BigScan)
    [void]$root.Children.Add($bar)
    $script:BigBody = [Windows.Controls.StackPanel]::new(); [void]$root.Children.Add($script:BigBody)
    Update-BigTotal
    $root
}
# the first time it opens it looks in the folders of the user by itself
function Invoke-BigFilesOnShow { if ($script:BigFirst) { $script:BigFirst = $false; Start-BigScan } }

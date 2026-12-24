# "Crashes and restarts" tool: reads what Windows wrote down when a program crashed or the PC restarted by itself, and says it in plain words.
# It only reads the event logs, which any user can do.

$CrashDays = 30

# runs in the background. Each event becomes Kind, Time and the values it carries (positions: Get-WinEvent -ListProvider <name>).
# Since: the oldest thing Windows still keeps, if that is less than the days asked for. Failed: logs that could not be read.
function Read-CrashEvents([int]$Days) {
    $from = (Get-Date).AddDays(-$Days); $since = $from; $failed = @(); $events = [Collections.Generic.List[object]]::new()
    foreach ($log in 'System', 'Application') {
        try { $first = (Get-WinEvent -LogName $log -Oldest -MaxEvents 1 -ErrorAction Stop).TimeCreated; if ($first -gt $since) { $since = $first } }
        catch { if ($_.FullyQualifiedErrorId -notlike 'NoMatchingEventsFound*') { $failed += $log } }
    }
    $sources = @(
        @{ Kind = 'power'; LogName = 'System'; ProviderName = 'Microsoft-Windows-Kernel-Power'; Id = 41 }
        @{ Kind = 'blue'; LogName = 'System'; ProviderName = 'Microsoft-Windows-WER-SystemErrorReporting'; Id = 1001 }
        @{ Kind = 'gpu'; LogName = 'System'; ProviderName = 'Display'; Id = 4101 }
        @{ Kind = 'gpu'; LogName = 'System'; ProviderName = 'nvlddmkm'; Id = 153 }
        @{ Kind = 'hardware'; LogName = 'System'; ProviderName = 'Microsoft-Windows-WHEA-Logger'; Level = 1, 2 }   # not the corrected ones
        @{ Kind = 'disk'; LogName = 'System'; ProviderName = 'disk'; Id = 7, 52 }   # bad block, failure predicted. 11 and 51 also come from unplugging a USB drive
        @{ Kind = 'memory'; LogName = 'System'; ProviderName = 'Microsoft-Windows-Resource-Exhaustion-Detector'; Id = 2004 }
        @{ Kind = 'app'; LogName = 'Application'; ProviderName = 'Application Error'; Id = 1000 }
        @{ Kind = 'hang'; LogName = 'Application'; ProviderName = 'Application Hang'; Id = 1002 }
    )
    foreach ($s in $sources) {
        $filter = $s.Clone(); $filter.Remove('Kind'); $filter.StartTime = $from
        try { foreach ($e in Get-WinEvent -FilterHashtable $filter -MaxEvents 500 -ErrorAction Stop) { $events.Add([pscustomobject]@{ Kind = $s.Kind; Time = $e.TimeCreated; Values = @($e.Properties | ForEach-Object { $_.Value }) }) } }
        catch { if ($_.FullyQualifiedErrorId -notmatch '^NoMatching(Events|Providers)Found') { $failed += $s.LogName } }   # no nvlddmkm without an NVIDIA card
    }
    [pscustomobject]@{ Events = $events.ToArray(); Since = $since; Failed = @($failed | Select-Object -Unique) }
}

# what a blue screen code points to. Only the ones with a clear meaning; the rest are shown with their code alone.
function Get-StopHint([long]$Code) {
    switch ($Code) {
        { $_ -in 0x116, 0x117, 0x119, 0x113, 0xEA } { return T 'Apunta a la gráfica: reinstala su driver desde la web de NVIDIA, AMD o Intel y quita el overclock si lo tiene.' }
        { $_ -in 0x124, 0x9C } { return T 'Apunta al hardware: quita cualquier overclock (también el perfil XMP o EXPO de la memoria), y revisa temperaturas y fuente.' }
        { $_ -in 0x1A, 0x4E, 0x12B } { return T 'Apunta a la memoria: pasa el Diagnóstico de memoria de Windows y prueba sin XMP o EXPO.' }
        { $_ -in 0x7A, 0x24, 0x77, 0xF4 } { return T 'Apunta al disco: haz copia de lo importante y usa Comprobar el disco en Reparar Windows.' }
        { $_ -in 0xA, 0xD1, 0x9F, 0x133, 0xC2, 0x3B } { return T 'Suele ser un driver: actualiza los de gráfica, red y chipset, o quita el último que instalaste.' }
    }
    ''
}
# the file where a program failed, when it belongs to something known
function Get-ModuleHint([string]$Module) {
    switch -Regex ($Module) {
        '^(nv(wgf2|oglv|gpucomp|d3dum|ldumd|cuda)|ati(dx|umd|o6a)|amd(xc|xx|vlk|kmdag)|ig(d1|dumd|xelp|c64))' { return T 'Falló dentro del driver de la gráfica: reinstálalo desde la web de su marca.' }
        '^(RTSSHooks|DiscordHook|GameOverlayRenderer|EOSOVH|overlay|graphics-hook)' { return (T 'Falló dentro de una ventana superpuesta ({0}): prueba a desactivarla.') -f $Module }
    }
    ''
}

# one row per cause, the worst first: Kind, Level (bad, warn), Title, Text, Count, Last
function Get-CrashReport([object[]]$Events) {
    # @(& $of ...): PowerShell unrolls a list of one, and a single object has no Count
    $of = { param($Kind) @($Events | Where-Object { $_.Kind -eq $Kind } | Sort-Object Time -Descending) }
    $row = { param($Kind, $Level, $Title, $Text, $Found) [pscustomobject]@{ Kind = $Kind; Level = $Level; Title = $Title; Text = $Text; Count = @($Found).Count; Last = @($Found)[0].Time } }

    # a blue screen leaves two events: its own, with the code as text (0x00000116 (...)), and a 41 when Windows starts again
    $power = @(& $of 'power')
    $blue = @(& $of 'blue' | ForEach-Object { if ("$($_.Values[0])" -match '^0x([0-9a-fA-F]+)') { [pscustomobject]@{ Time = $_.Time; Code = [Convert]::ToInt64($Matches[1], 16) } } })
    foreach ($p in $power) {
        $code = [long]$p.Values[0]
        if ($code -and -not ($blue | Where-Object { $_.Code -eq $code -and [math]::Abs(($_.Time - $p.Time).TotalMinutes) -lt 15 })) { $blue += [pscustomobject]@{ Time = $p.Time; Code = $code } }
    }
    foreach ($g in $blue | Group-Object Code) {
        $code = [long]$g.Name; $found = @($g.Group | Sort-Object Time -Descending)
        $hint = Get-StopHint $code
        if (-not $hint) { $hint = T 'Busca ese código en la web de Microsoft para saber a qué apunta.' }
        & $row 'blue' 'bad' ((T 'Pantalla azul, código 0x{0:X}') -f $code) $hint $found
    }
    $hw = @(& $of 'hardware')
    if ($hw.Count) { & $row 'hardware' 'bad' (T 'Error grave de hardware') (T 'Lo avisó el propio procesador, la memoria o la placa. Quita cualquier overclock (también XMP o EXPO) y revisa temperaturas y fuente.') $hw }
    $disk = @(& $of 'disk')
    if ($disk.Count) { & $row 'disk' 'bad' (T 'Un disco está fallando') (T 'Tiene sectores dañados o él mismo avisa de que va a fallar. Haz copia de lo importante ya.') $disk }
    $gpu = @(& $of 'gpu')
    if ($gpu.Count) { & $row 'gpu' 'warn' (T 'El driver de la gráfica falló') (T 'Es lo típico cuando un juego se queda en negro o se cierra sin aviso. Reinstala el driver, quita el overclock de la gráfica y mira su temperatura.') $gpu }

    $off = @($power | Where-Object { -not $_.Values[0] })
    $held = @($off | Where-Object { $_.Values.Count -gt 6 -and $_.Values[6] })   # someone held the power button down
    $cut = @($off | Where-Object { $held -notcontains $_ })
    if ($cut.Count) { & $row 'power' 'warn' (T 'El PC se apagó o reinició de golpe') (T 'Windows no llegó a cerrarse ni dejó un código: corte de luz, batería agotada, botón de reinicio, fuente o temperatura. Si pasa jugando, mira primero la fuente y las temperaturas.') $cut }
    if ($held.Count) { & $row 'held' 'warn' (T 'Se apagó manteniendo pulsado el botón') (T 'Normalmente porque el PC no respondía. Mira qué más hay en esta lista de la misma hora.') $held }
    $mem = @(& $of 'memory')
    if ($mem.Count) { & $row 'memory' 'warn' (T 'Windows se quedó sin memoria') (T 'Los juegos pueden cerrarse por esto. Cierra lo que no uses y deja el archivo de paginación en automático.') $mem }

    # programs: a crash carries name, version, date, module...; a hang only the name
    $apps = @(& $of 'app') + @(& $of 'hang') | Group-Object { "$($_.Values[0])".ToLowerInvariant() } |
        Sort-Object Count, { ($_.Group | Measure-Object Time -Maximum).Maximum } -Descending
    foreach ($g in $apps) {
        if (-not $g.Name) { continue }
        $found = @($g.Group | Sort-Object Time -Descending); $crash = @($found | Where-Object { $_.Kind -eq 'app' })
        $module = if ($crash.Count) { "$(@($crash | Group-Object { "$($_.Values[3])" } | Sort-Object Count -Descending)[0].Name)" }
        $hint = if ($module) { Get-ModuleHint $module }
        $text = if ($hint) { $hint }
        elseif (-not $crash.Count) { T 'Dejó de responder.' }
        elseif ($module -and $module -notin $g.Name, 'unknown', 'ntdll.dll', 'KERNELBASE.dll', 'ucrtbase.dll') { (T 'Se cerró por un fallo en {0}.') -f $module }
        else { T 'Se cerró por un fallo. Si es un juego, comprueba sus archivos desde Steam o su launcher.' }
        & $row 'app' 'info' ($found[0].Values[0] -replace '\.exe$', '') $text $found
    }
}

# to paste in a forum or a support chat: no paths and no names of the PC or the user
function Get-CrashText($Rows, [datetime]$Since) {
    @("OptiEleven: $((T 'cierres y reinicios desde el {0}') -f $Since.ToString('d'))") + @($Rows | ForEach-Object { '{0} x{1}, {2}: {3}' -f $_.Title, $_.Count, $_.Last.ToString('g'), $_.Text }) -join "`r`n"
}

# ---------- the page
function New-CrashRow($R) {
    $icon = @{ blue = 'warning-octagon'; hardware = 'cpu'; disk = 'hard-drive'; gpu = 'graphics-card'; power = 'power'; held = 'power'; memory = 'memory'; app = 'app-window' }[$R.Kind]
    $side = [Windows.Controls.StackPanel]::new(); $side.HorizontalAlignment = 'Right'
    $times = if ($R.Count -eq 1) { T '1 vez' } else { (T '{0} veces') -f $R.Count }
    $chip = switch ($R.Level) { 'bad' { New-Chip $times 'RedSoft' 'Red' } 'warn' { New-Chip $times 'AmberSoft' 'Amber' } default { New-Chip $times } }
    $chip.HorizontalAlignment = 'Right'; $chip.Margin = '0'
    $when = New-Text $R.Last.ToString('g') 12 'Muted'; $when.HorizontalAlignment = 'Right'; $when.Margin = '0,4,0,0'
    [void]$side.Children.Add($chip); [void]$side.Children.Add($when)
    New-ActionRow $icon $R.Title $R.Text $side
}

function Update-CrashPage {
    if ($script:CrashReading) { return }
    $script:CrashReading = $true
    $script:CrashBox.Children.Clear(); [void]$script:CrashBox.Children.Add((New-Text 'Leyendo lo que guardó Windows...' 14 'Muted'))
    $work = [scriptblock]::Create("function Read-CrashEvents {`n${function:Read-CrashEvents}`n}`nRead-CrashEvents $CrashDays")
    Start-Bg $work @() { param($r)
        $script:CrashReading = $false
        $script:CrashBox.Children.Clear()
        $data = if ($r) { $r[-1] }
        if (-not $data -or $data.Failed.Count -ge 2) { [void]$script:CrashBox.Children.Add((New-Text 'No se pudo leer el registro de Windows.' 14 'Red')); return }
        $rows = @(Get-CrashReport $data.Events)
        $since = (T 'Desde el {0}.') -f $data.Since.ToString('d')
        if ($data.Failed.Count) { $since += ' ' + (T 'Una parte del registro no se pudo leer: puede faltar algo.') }
        $pc = @($rows | Where-Object { $_.Kind -ne 'app' }); $apps = @($rows | Where-Object { $_.Kind -eq 'app' })
        [void]$script:CrashBox.Children.Add((New-Section 'El PC'))
        if ($pc.Count) { foreach ($x in $pc) { [void]$script:CrashBox.Children.Add((New-CrashRow $x)) } }
        else { [void]$script:CrashBox.Children.Add((New-ActionRow 'shield-check' (T 'Sin pantallas azules, apagones ni fallos de hardware') $since)) }
        if ($apps.Count) {
            [void]$script:CrashBox.Children.Add((New-Section 'Juegos y programas'))
            foreach ($x in $apps | Select-Object -First 15) { [void]$script:CrashBox.Children.Add((New-CrashRow $x)) }
        }
        $foot = New-Text $since 13 'Muted'; $foot.Margin = '0,10,0,0'
        if ($rows.Count) { [void]$script:CrashBox.Children.Add($foot) }
        $script:CrashCopy.Tag = if ($rows.Count) { Get-CrashText $rows $data.Since }
        $script:CrashCopy.IsEnabled = $rows.Count -gt 0
    }
}

function New-CrashesPage {
    $root = [Windows.Controls.StackPanel]::new()
    $bar = [Windows.Controls.WrapPanel]::new(); $bar.Margin = '0,4,0,0'
    $again = New-Btn 'Volver a leer'; $again.Margin = '0,0,8,8'; $again.Add_Click({ $script:CrashCopy.IsEnabled = $false; Update-CrashPage })
    $script:CrashCopy = New-Btn 'Copiar informe'; $script:CrashCopy.Margin = '0,0,8,8'; $script:CrashCopy.IsEnabled = $false
    $script:CrashCopy.ToolTip = T 'Para pegarlo en un foro o en un chat de soporte. No lleva rutas ni tu nombre.'
    $script:CrashCopy.Add_Click({ try { [Windows.Clipboard]::SetText($this.Tag); $this.Content = T 'Copiado' } catch { Write-Log "No se pudo copiar al portapapeles: $($_.Exception.Message)" 'WARN' } })
    $rel = New-Btn 'Monitor de confiabilidad'; $rel.Margin = '0,0,8,8'; $rel.ToolTip = T 'La herramienta de Windows con el detalle de cada día.'
    $rel.Add_Click({ Start-Process perfmon.exe -ArgumentList '/rel' })
    foreach ($b in $again, $script:CrashCopy, $rel) { [void]$bar.Children.Add($b) }
    [void]$root.Children.Add($bar)
    $script:CrashBox = [Windows.Controls.StackPanel]::new(); [void]$root.Children.Add($script:CrashBox)
    $script:CrashReading = $false
    Update-CrashPage
    $root
}

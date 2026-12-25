# "Check my PC": looks at viruses, odd files, junk, startup, crashes and disk without changing anything, shows a plan with a switch for
# each fix and applies what is marked with one button. The AI (ai.ps1) is optional and only marks switches.

. (Join-Path $PSScriptRoot 'engine.ps1')
. (Join-Path $PSScriptRoot 'ai.ps1')

$CheckSteps = 'Buscando virus con Defender', 'Buscando archivos raros', 'Midiendo la basura', 'Leyendo los fallos de Windows', 'Mirando el disco'
$CheckWhy = @{ fake = 'Parece un documento, pero es un programa.'; system = 'Se llama como una parte de Windows, pero no está en su carpeta.'; start = 'Se abre con Windows desde una carpeta temporal.'
    running = 'Está funcionando desde una carpeta temporal y no lleva firma.'; loose = 'Un programa suelto y sin firma donde no debería haber ninguno.' }

function Start-PcCheck {
    if ($script:CheckRunning) { return }
    $script:CheckRunning = $true; $script:CheckBox.Children.Clear()
    $script:CheckNow = New-Text ($CheckSteps[0] + '...') 15 'Ink' 'SemiBold'
    $script:CheckBar = [Windows.Controls.ProgressBar]::new(); $script:CheckBar.Maximum = $CheckSteps.Count; $script:CheckBar.Height = 4; $script:CheckBar.Margin = '0,12,0,10'
    [Windows.Automation.AutomationProperties]::SetName($script:CheckBar, (T 'Revisar mi PC'))
    foreach ($x in $script:CheckNow, $script:CheckBar, (New-Text 'Solo mira: no cambia nada.' 13.5 'Muted')) { [void]$script:CheckBox.Children.Add($x) }
    $work = [scriptblock]::Create("param(`$Files, `$P)`nforeach (`$f in `$Files) { . `$f }`nfunction Read-CrashEvents {`n${function:Read-CrashEvents}`n}`nInvoke-PcScan `$P")
    $files = @('cleanup', 'startup', 'check' | ForEach-Object { Join-Path $PSScriptRoot "..\$_\engine.ps1" })
    Start-Bg $work @(, $files) -Progress ([hashtable]::Synchronized(@{ Step = 0 })) -OnTick {
        param($P)
        $n = [math]::Min([int]$P.Step, $CheckSteps.Count - 1); $script:CheckBar.Value = $P.Step; $script:CheckNow.Text = (T $CheckSteps[$n]) + '...'
    } -Done {
        param($r)
        $script:CheckRunning = $false
        $script:CheckData = if ($r) { $r[-1] }
        if ($script:CheckData -isnot [hashtable]) { $script:CheckBox.Children.Clear(); [void]$script:CheckBox.Children.Add((New-Text 'No se pudo revisar el PC. Mira Actividad.' 14 'Red')); [void]$script:CheckBox.Children.Add((New-CheckAgain '0,12,0,0')); return }
        $rec = @($script:Rows.Values | Where-Object { $_.Applied -eq $false -and $_.Tweak.Presets -contains 'R' -and -not $_.Tweak.Irreversible } | ForEach-Object Tweak)
        $rows = @(if ($script:CheckData.Crashes) { Get-CrashReport $script:CheckData.Crashes.Events })
        $script:CheckFound = @(Get-CheckFindings $script:CheckData $rec $rows)
        Show-CheckResult
    }
}

function New-CheckAgain([string]$Margin) { $b = New-Btn 'Volver a revisar'; $b.MinHeight = 40; $b.HorizontalAlignment = 'Left'; $b.Margin = $Margin; $b.Add_Click({ Start-PcCheck }); $b }
function New-CheckRow($F) {
    $side = [Windows.Controls.StackPanel]::new(); $side.Orientation = 'Horizontal'
    if ($F.Level -eq 'bad') { $c = New-Chip 'Importante' 'RedSoft' 'Red'; $c.Margin = '0,0,12,0'; $c.VerticalAlignment = 'Center'; [void]$side.Children.Add($c) }
    if ($F.Kind -eq 'fix') {
        $sw = New-Switch; $sw.IsChecked = $F.On; $sw.Tag = $F; $sw.Add_Click({ $this.Tag.On = [bool]$this.IsChecked; Update-CheckButton }); [void]$side.Children.Add($sw); $script:CheckSwitch[$F.Key] = $sw
    }
    elseif ($F.Page) { $b = New-Btn 'Ver'; $b.Tag = $F.Page; $b.Add_Click({ Select-NavKey $this.Tag }); [void]$side.Children.Add($b) }
    New-ActionRow $F.Icon $F.Title $F.Text $side
}
function Update-CheckButton {
    $n = @($script:CheckFound | Where-Object { $_.Kind -eq 'fix' -and $_.On }).Count
    $script:CheckFix.Content = if ($n) { (T 'Arreglar lo marcado ({0})') -f $n } else { T 'Marca algo para arreglarlo' }
    $script:CheckFix.IsEnabled = $n -gt 0
}

function Show-CheckResult {
    $box = $script:CheckBox; $box.Children.Clear(); $script:CheckSwitch = @{}
    $fix = @($script:CheckFound | Where-Object Kind -eq 'fix'); $start = @($fix | Where-Object { $_.Plan.Id -eq 'startup' }); $main = @($fix | Where-Object { $_.Plan.Id -ne 'startup' })
    $info = @($script:CheckFound | Where-Object Kind -eq 'info'); $ok = @($script:CheckFound | Where-Object Kind -eq 'ok')
    $bad = @($script:CheckFound | Where-Object Level -eq 'bad').Count; $on = @($fix | Where-Object On).Count
    $head = New-Text $(if ($bad -eq 1) { T 'Hay una cosa importante' } elseif ($bad) { (T 'Hay {0} cosas importantes') -f $bad } elseif ($on -eq 1) { T 'Tu PC está bien y se puede mejorar en una cosa' } elseif ($on) { (T 'Tu PC está bien y se puede mejorar en {0} cosas') -f $on } else { T 'Tu PC está bien' }) 22 'Ink' 'SemiBold'
    $head.FontFamily = $window.FindResource('Display'); [void]$box.Children.Add($head)
    $sub = New-Text 'Nada ha cambiado todavía. Revisa el plan, quita lo que no quieras y pulsa el botón una vez.' 14 'Muted'; $sub.Margin = '0,4,0,14'; [void]$box.Children.Add($sub)
    if ($script:CheckData.Failed.Count) { $w = New-Text 'Una parte no se pudo mirar: puede faltar algo.' 13.5 'Amber'; $w.Margin = '0,0,0,12'; [void]$box.Children.Add($w) }
    $script:CheckFix = New-Btn '' -Primary; $script:CheckFix.HorizontalAlignment = 'Left'; $script:CheckFix.MinHeight = 40; $script:CheckFix.Padding = '22,0'
    $script:CheckFix.Add_Click({ Start-CheckPlan })
    $line = [Windows.Controls.WrapPanel]::new(); [void]$line.Children.Add($script:CheckFix); [void]$line.Children.Add((New-CheckAgain '8,0,0,0')); [void]$box.Children.Add($line)
    $section = { param($Name, $List) if ($List.Count) { [void]$box.Children.Add((New-Section $Name)); foreach ($f in $List) { [void]$box.Children.Add((New-CheckRow $f)); if ($f.Key -eq 'odd') { Add-OddRows } } } }
    $ai = [bool](Get-AiKey); if ($ai) { Add-AiCard }   # with a key it goes first; without one it does not push the plan down
    & $section 'El plan' $main
    & $section 'Para que lo sepas' $info
    if (-not $ai) { Add-AiCard }
    & $section 'Se abren con Windows' $start
    & $section 'Lo que está bien' $ok
    Update-CheckButton
}
function Add-OddRows {
    foreach ($o in $script:CheckData.Odd) {
        $b = New-Btn 'Ver en su carpeta'; $b.Tag = $o.Path; $b.Add_Click({ Open-Outside $this.Tag -Select })
        $row = New-ActionRow 'file-text' ([IO.Path]::GetFileName($o.Path)) $CheckWhy[$o.Why] $b; $row.Margin = '54,0,0,0'; $row.ToolTip = $o.Path; [void]$script:CheckBox.Children.Add($row)
    }
}

# ---------- one yes: what is marked, in one job
function Start-CheckPlan {
    if (-not (Confirm-Admin)) { return }
    $plan = @($script:CheckFound | Where-Object { $_.Kind -eq 'fix' -and $_.On } | ForEach-Object Plan)
    if (-not $plan.Count) { return }
    Start-PanelJob 'Invoke-CheckAll' @{ Plan = $plan } 'startup', 'cleanup', 'filecheck', 'check' -Title 'Arreglando lo marcado' -Done {
        param($r)
        if ($r) { Show-CheckDone $r.Steps } else { [void][Windows.MessageBox]::Show($window, (T 'No se pudo completar. Mira Actividad.'), 'OptiEleven', 'OK', 'Warning') }
        Update-Status
    }
}
function Get-CheckDoneText($S) {
    $bad = @($S.Value | Where-Object { $_ })
    switch ($S.Id) {
        'defender-on' { T 'Protección de Windows encendida' }
        'defender-update' { T 'Defender actualizado' }
        'defender-scan' { if ($bad.Count) { (T 'Defender ha quitado: {0}') -f ($bad -join ', ') } else { T 'Defender no ha encontrado virus' } }
        'clean' { (T '{0} de basura fuera') -f (Format-Size $S.Value) }
        'startup' { (T '{0} ya no se abre con Windows') -f $S.Name }
        'tweaks' { (T 'Ajustes aplicados: {0}') -f $S.Value }
        'scan-files' { if ($bad.Count) { (T 'Defender ha encontrado un virus en: {0}') -f ($bad -join ', ') } else { T 'Defender no ve virus en los archivos raros' } }
    }
}
function Show-CheckDone([object[]]$Steps) {
    $box = $script:CheckBox; $box.Children.Clear()
    $ok = @($Steps | Where-Object Ok).Count
    $head = New-Text ((T 'Hecho: {0} de {1}') -f $ok, $Steps.Count) 22 'Ink' 'SemiBold'; $head.FontFamily = $window.FindResource('Display'); $head.Margin = '0,0,0,12'; [void]$box.Children.Add($head)
    foreach ($s in $Steps) {
        if ($s.Ok) { [void]$box.Children.Add((New-ActionRow 'check' (Get-CheckDoneText $s) '')) }
        else {
            $name = @{ 'defender-on' = 'Encender la protección'; 'defender-update' = 'Actualizar Defender'; 'defender-scan' = 'Análisis de Defender'; clean = 'Limpiar la basura'; startup = 'Quitar del arranque'; tweaks = 'Ajustes recomendados'; 'scan-files' = 'Analizar los archivos raros' }[$s.Id]
            [void]$box.Children.Add((New-ActionRow 'warning-octagon' ((T 'No se pudo: {0}') -f ((T $name) + $(if ($s.Name) { " ($($s.Name))" }))) $s.Error))
        }
    }
    $foot = New-Text $(if (@($Steps | Where-Object Reboot).Count) { 'Algunos cambios necesitan reiniciar el equipo. Los ajustes se deshacen desde Historial.' } else { 'Los ajustes se deshacen desde Historial y los programas de inicio desde Arranque.' }) 13.5 'Muted'
    $foot.Margin = '0,14,0,14'; [void]$box.Children.Add($foot); [void]$box.Children.Add((New-CheckAgain '0'))
}

# ---------- the AI
function Add-AiCard {
    [void]$script:CheckBox.Children.Add((New-Section 'Pregunta a la IA'))
    $card = [Windows.Controls.Border]::new(); $card.CornerRadius = 8; $card.Padding = '18,16'; $card.BorderThickness = 1
    $card.SetResourceReference($BgProp, 'AccentSoft'); $card.SetResourceReference([Windows.Controls.Border]::BorderBrushProperty, 'CardEdge')
    $script:AiBox = [Windows.Controls.StackPanel]::new(); $card.Child = $script:AiBox; [void]$script:CheckBox.Children.Add($card)
    Show-AiCard
}
function New-AiLink([string]$Text, [scriptblock]$Do) { $b = New-Btn $Text; $b.Margin = '0,0,8,0'; $b.Background = [Windows.Media.Brushes]::Transparent; $b.Add_Click($Do); $b }
function Show-AiCard {
    $box = $script:AiBox; $box.Children.Clear()
    $line = [Windows.Controls.StackPanel]::new(); $line.Orientation = 'Horizontal'; $line.Margin = '0,12,0,0'
    if (-not (Get-AiKey)) {
        [void]$box.Children.Add((New-Text 'Opcional. Con tu propia clave de Claude, la IA lee esta revisión, te cuenta qué pasa en tu PC y marca lo que merece la pena.' 14 'Ink'))
        $t = New-Text 'No puede ejecutar, abrir ni borrar nada: solo marca casillas de esta página, y tú pulsas el botón. Cada consulta la pagas tú en tu cuenta de Claude; suele costar céntimos.' 13.5 'Ink2'; $t.Margin = '0,6,0,0'; [void]$box.Children.Add($t)
        $script:AiKeyBox = [Windows.Controls.PasswordBox]::new(); $script:AiKeyBox.Width = 300; $script:AiKeyBox.Height = 34; $script:AiKeyBox.Padding = '8,0'; $script:AiKeyBox.VerticalContentAlignment = 'Center'; $script:AiKeyBox.Margin = '0,0,8,0'
        $script:AiKeyBox.SetResourceReference([Windows.Controls.Control]::BackgroundProperty, 'Card'); $script:AiKeyBox.SetResourceReference([Windows.Controls.Control]::ForegroundProperty, 'Ink'); $script:AiKeyBox.SetResourceReference([Windows.Controls.Control]::BorderBrushProperty, 'RuleStrong')
        [Windows.Automation.AutomationProperties]::SetName($script:AiKeyBox, (T 'Clave de Claude')); $script:AiKeyBox.ToolTip = T 'Empieza por sk-ant-. Se guarda cifrada en este PC, solo para tu usuario.'
        $save = New-Btn 'Guardar clave'; $save.Margin = '0,0,8,0'
        $save.Add_Click({
            if ($script:AiKeyBox.SecurePassword.Length -lt 20) { [void][Windows.MessageBox]::Show($window, (T 'Pega la clave entera. Empieza por sk-ant-.'), 'OptiEleven', 'OK', 'Information'); return }
            try { Save-AiKey $script:AiKeyBox.SecurePassword; Show-AiCard } catch { Write-Log "IA: no se pudo guardar la clave: $($_.Exception.Message)" 'ERROR' }
        })
        foreach ($x in $script:AiKeyBox, $save, (New-AiLink 'Conseguir una clave' { Open-Outside 'https://platform.claude.com/settings/keys' })) { [void]$line.Children.Add($x) }
        [void]$box.Children.Add($line); return
    }
    [void]$box.Children.Add((New-Text 'Pregunta lo que quieras de tu PC, o deja la casilla vacía para que te lo explique todo.' 14 'Ink'))
    $script:AiQuestion = [Windows.Controls.TextBox]::new(); $script:AiQuestion.Style = $window.FindResource('Field'); $script:AiQuestion.Height = 36; $script:AiQuestion.MaxLength = 500; $script:AiQuestion.Margin = '0,12,0,0'
    [Windows.Automation.AutomationProperties]::SetName($script:AiQuestion, (T 'Tu pregunta')); [void]$box.Children.Add($script:AiQuestion)
    $script:AiGo = New-Btn 'Preguntar a la IA' -Primary; $script:AiGo.Margin = '0,0,8,0'; $script:AiGo.Add_Click({ Start-AiQuestion })
    # one button that goes from one model to the other
    $script:AiModel = @($AiModels.Keys)[0]
    $swap = New-AiLink $AiModels[$script:AiModel] { $k = @($AiModels.Keys); $script:AiModel = $k[($k.IndexOf($script:AiModel) + 1) % $k.Count]; $this.Content = T $AiModels[$script:AiModel] }; $swap.ToolTip = T 'Cambiar de modelo'
    $see = New-AiLink 'Ver lo que se envía' { [void][Windows.MessageBox]::Show($window, (Get-CheckReport), (T 'Lo que se envía a Claude'), 'OK', 'None') }
    $drop = New-AiLink 'Quitar la clave' { try { [IO.File]::Delete($AiKeyFile) } catch {}; Show-AiCard }
    foreach ($x in $script:AiGo, $swap, $see, $drop) { [void]$line.Children.Add($x) }
    [void]$box.Children.Add($line)
    $script:AiText = New-Text '' 14.5 'Ink'; $script:AiText.Margin = '0,14,0,0'; $script:AiText.Visibility = 'Collapsed'; [Windows.Automation.AutomationProperties]::SetLiveSetting($script:AiText, 'Polite'); [void]$box.Children.Add($script:AiText)
}
function Get-CheckReport { Get-AiReport $script:CheckFound $script:CheckData.Odd $script:AiQuestion.Text $(switch -Wildcard ($script:LangCode) { 'es*' { 'Spanish' } 'fr*' { 'French' } 'ar*' { 'Arabic' } default { 'English' } }) }
function Start-AiQuestion {
    $key = Get-AiKey; if (-not $key -or -not $script:AiGo.IsEnabled) { return }
    $script:AiGo.IsEnabled = $false; $script:AiText.Visibility = 'Visible'; $script:AiText.Text = T 'La IA está leyendo la revisión...'
    Start-Bg $AiAsk @(@{ Url = $AiUrl; Key = $key; Body = (Get-AiBody $script:AiModel (Get-CheckReport)) }) {
        param($r)
        $script:AiGo.IsEnabled = $true; $r = if ($r) { $r[-1] }
        $a = if ($r.Ok) { Read-AiAnswer $r.Text $script:CheckFound }
        if (-not $a) {
            Write-Log "IA: $($r.Why) $($r.Detail)" 'WARN'
            $script:AiText.Text = T $(switch ($r.Why) {
                'key' { 'Claude no acepta la clave. Quítala y pega otra.' } 'credit' { 'Tu cuenta de Claude no tiene saldo. Añádelo en platform.claude.com y vuelve a preguntar.' }
                'busy' { 'Claude está ocupado o has preguntado muchas veces. Espera un minuto.' } 'network' { 'No hay conexión con Claude. Mira tu internet.' }
                'refusal' { 'La IA no ha querido responder a esa pregunta. Prueba con otras palabras.' } default { 'La IA no ha respondido bien. Vuelve a preguntar.' } })
            return
        }
        $why = @()
        foreach ($f in $script:CheckFound) {
            $i = $a.Items[$f.Key]; if (-not $i) { continue }
            $f.On = $i.Apply; $script:CheckSwitch[$f.Key].IsChecked = $i.Apply; if ($i.Apply) { $why += "- $($f.Title). $($i.Why)" }
        }
        Update-CheckButton
        $script:AiText.Text = @($a.Answer, $a.Summary, $(if ($why) { (T 'Ha marcado:') + "`n" + ($why -join "`n") }) | Where-Object { $_ }) -join "`n`n"
    }
}

function New-CheckPage {
    $root = [Windows.Controls.StackPanel]::new()
    $script:CheckBox = [Windows.Controls.StackPanel]::new(); [void]$root.Children.Add($script:CheckBox)
    $script:CheckRunning = $false; Start-PcCheck
    $root
}

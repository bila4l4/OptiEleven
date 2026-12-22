# "Check a file" module: SHA-256 of a file, its VirusTotal page opened in the browser, and a Defender scan.
# OptiEleven sends nothing itself and needs no key: the browser opens a VirusTotal page with the hash (or the
# link) in its address, and the file is never uploaded. Nothing here changes the PC, so nothing asks for admin.

# ---------- pure helpers (no WPF, no globals: the tests load them on their own)
function Get-VtFileUrl([string]$Sha256) {
    # \A...\z and not ^...$: $ would also accept a trailing newline
    if ($Sha256 -notmatch '\A[0-9a-fA-F]{64}\z') { throw "Not a SHA-256 hash: '$Sha256'" }
    'https://www.virustotal.com/gui/file/' + $Sha256.ToLowerInvariant()
}

function Get-VtSearchUrl([string]$Text) {
    $t = "$Text".Trim()
    # the #fragment never reaches a web server and can hold private tokens: it is not sent to VirusTotal either
    $i = $t.IndexOf('#'); if ($i -ge 0) { $t = $t.Substring(0, $i).TrimEnd() }
    if (-not $t) { throw 'Nothing to search' }
    if ($t -match '\s') { throw 'Not a link, domain, IP or hash: it has spaces' }
    # EscapeDataString throws past ~32k characters; no real link or domain is that long
    if ($t.Length -gt 2048) { throw 'Search text is too long' }
    'https://www.virustotal.com/gui/search/' + [Uri]::EscapeDataString($t)
}

function Get-DefenderVerdict($Status, $ExitCode, [string]$Output) {
    # 'off': no status, antivirus disabled, or not the active antivirus (Passive Mode, EDR Block Mode, SxS Passive Mode)
    if (-not $Status -or -not $Status.AntivirusEnabled) { return 'off' }
    $mode = [string]$Status.AMRunningMode
    if ($mode -and $mode -ne 'Normal') { return 'off' }   # builds without AMRunningMode only have AntivirusEnabled
    # MpCmdRun -Scan: 0 = no threats, 2 = threats found; anything else (access denied, bad path...) is an error
    if ($null -eq $ExitCode) { return 'error' }
    switch ([int]$ExitCode) {
        0 { 'clean' }
        # 2 can also come with a failure ("CmdTool: Failed with hr = 0x..."): only a threat if a name was found or no failure is reported
        2 { if ((Get-DefenderThreatName $Output) -or "$Output" -notmatch 'CmdTool:\s*Failed with hr') { 'threat' } else { 'error' } }
        default { 'error' }
    }
}

function Get-DefenderThreatName([string]$Output) {
    # MpCmdRun lists each detection as "Threat                  : Virus:DOS/EICAR_Test_File"; $null if there is none
    $m = [regex]::Match("$Output", '(?m)^[ \t]*Threat[ \t]*:[ \t]*(\S[^\r\n]*?)[ \t]*\r?$')
    if ($m.Success) { return $m.Groups[1].Value }
    # the "Threat" label is translated on other Windows languages; the name itself (Type:Platform/Family) is not
    $m = [regex]::Match("$Output", '(?<![\w:/\\.])[A-Za-z]+:[A-Za-z0-9]+/[^\s]+')
    if ($m.Success) { $m.Value } else { $null }
}

function Open-VtUrl([string]$Url) {
    # only VirusTotal pages, already escaped by the functions above
    if (-not $Url.StartsWith('https://www.virustotal.com/gui/', [StringComparison]::Ordinal) -or $Url -match '["\s]') { throw "Refused URL: $Url" }
    # through Explorer so the browser doesn't inherit administrator rights (same as the battery report in repair)
    # shortcut: relies on Explorer running unelevated and opening URLs, the repo's usual pattern; upgrade with the rest of the repo if that changes
    Start-Process explorer.exe -ArgumentList "`"$Url`""
}

# ---------- page
function New-FileCheckPage {
    $script:FcPath = $null; $script:FcHash = $null
    # no drag and drop: the panel runs as administrator and Windows (UIPI) blocks drops from a normal Explorer
    $root = [Windows.Controls.StackPanel]::new()

    $intro = New-Text 'Mira si un archivo es conocido como peligroso antes de abrirlo. Pulsa Elegir archivo (arrastrarlo aquí no funciona porque el panel se abre como administrador).' 14 'Muted'
    $intro.Margin = '0,0,0,12'
    [void]$root.Children.Add($intro)
    [void]$root.Children.Add((New-Ruled))

    # FieldPlain: the Field look without the 32 px left gap that Field keeps for a magnifier icon (there is none here)
    $script:FcPlain = [Windows.Style]::new([Windows.Controls.TextBox], $window.FindResource('Field'))
    $script:FcPlain.Setters.Add([Windows.EventSetter]::new([Windows.FrameworkElement]::LoadedEvent, [Windows.RoutedEventHandler]{
        param($s, $e)
        try { $h = $s.Template.FindName('PART_ContentHost', $s); if ($h) { $h.Margin = [Windows.Thickness]::new(10, 0, 8, 0) } } catch {}
    }))

    # file: pick, then name, size and hash
    $bPick = New-Btn 'Elegir archivo' -Primary
    $bPick.Add_Click({
        $dlg = New-Object Microsoft.Win32.OpenFileDialog
        if ($dlg.ShowDialog($window)) { Set-FileCheckFile $dlg.FileName }
    })
    [void]$root.Children.Add((New-ActionRow 'files' 'Archivo' 'Ningún archivo elegido todavía.' $bPick))
    # what went wrong with the file (or a warning about it), next to it and not only in Activity
    $script:FcFileMsg = New-FcMsg
    [void]$root.Children.Add($script:FcFileMsg)

    $script:FcInfo = [Windows.Controls.StackPanel]::new(); $script:FcInfo.Margin = '54,4,0,8'; $script:FcInfo.Visibility = 'Collapsed'
    $script:FcName = New-Text '' 14.5 'Ink' 'SemiBold'
    $script:FcSize = New-Text '' 13 'Muted'; $script:FcSize.Margin = '0,2,0,8'
    [void]$script:FcInfo.Children.Add($script:FcName); [void]$script:FcInfo.Children.Add($script:FcSize)
    $hr = New-Cols @('Auto', '*', 'Auto')
    $hl = New-Text 'SHA-256' 13 'Muted'; $hl.VerticalAlignment = 'Center'; $hl.Margin = '0,0,12,0'; [void](Add-At $hr $hl 0)
    $script:FcHashTb = New-Mono '' 12.5 'Ink'; $script:FcHashTb.VerticalAlignment = 'Center'; $script:FcHashTb.TextWrapping = 'Wrap'; [void](Add-At $hr $script:FcHashTb 1)
    $script:FcCopy = New-Btn 'Copiar hash'; $script:FcCopy.Margin = '12,0,0,0'; $script:FcCopy.IsEnabled = $false
    # the button itself says "Copied" for 2 s: the log alone is not on screen for most users
    $script:FcCopyTimer = New-Timer 2 { $script:FcCopyTimer.Stop(); $script:FcCopy.Content = (T 'Copiar hash') }
    $script:FcCopy.Add_Click({
        try { [Windows.Clipboard]::SetText($script:FcHash) } catch { Set-FcMsg $script:FcFileMsg (T 'No se pudo copiar el hash. Inténtalo de nuevo.'); return }
        Write-Log 'Hash copiado al portapapeles.' 'OK'
        $script:FcCopy.Content = (T 'Copiado'); $script:FcCopyTimer.Stop(); $script:FcCopyTimer.Start()
    })
    [void](Add-At $hr $script:FcCopy 2)
    [void]$script:FcInfo.Children.Add($hr)
    [void]$root.Children.Add($script:FcInfo)

    # VirusTotal by hash
    $script:FcVt = New-Btn 'Ver en VirusTotal'; $script:FcVt.IsEnabled = $false
    $script:FcVt.Add_Click({
        try { Open-VtUrl (Get-VtFileUrl $script:FcHash) } catch { Write-Log $_.Exception.Message 'WARN'; Set-FcMsg $script:FcFileMsg (T 'No se pudo abrir el navegador.') }
    })
    [void]$root.Children.Add((New-ActionRow 'globe' 'Buscar el archivo en VirusTotal' 'Abre en tu navegador lo que VirusTotal sabe de este archivo, buscado por su hash.' $script:FcVt))

    # VirusTotal by link, domain or IP
    $sp = [Windows.Controls.StackPanel]::new(); $sp.Orientation = 'Horizontal'
    $script:FcSearch = [Windows.Controls.TextBox]::new(); $script:FcSearch.Style = $script:FcPlain; $script:FcSearch.Height = 36; $script:FcSearch.Margin = '0,0,8,0'
    $script:FcSearch.Width = [double]::NaN; $script:FcSearch.MinWidth = 220; $script:FcSearch.MaxWidth = 360
    $script:FcSearch.ToolTip = (T 'Enlace, dominio o IP'); [Windows.Automation.AutomationProperties]::SetName($script:FcSearch, (T 'Enlace, dominio o IP'))
    $bSearch = New-Btn 'Buscar'
    $bSearch.Add_Click({ Start-FileCheckLinkSearch })
    # Enter searches too, as in "Can my PC run it?"
    $script:FcSearch.Add_KeyDown({ param($s, $e) if ($e.Key -eq 'Return') { $e.Handled = $true; Start-FileCheckLinkSearch } })
    [void]$sp.Children.Add($script:FcSearch); [void]$sp.Children.Add($bSearch)
    [void]$root.Children.Add((New-ActionRow 'magnifying-glass' 'Buscar un enlace en VirusTotal' 'Pega una dirección web, un dominio o una IP antes de abrirla.' $sp))
    $script:FcLinkMsg = New-FcMsg
    [void]$root.Children.Add($script:FcLinkMsg)
    $lnote = New-Text 'El enlace que pegas sí llega a VirusTotal: lo puede guardar y otras personas pueden verlo. No pegues enlaces con tokens, códigos o datos privados.' 13 'Muted'
    $lnote.Margin = '54,4,0,0'
    [void]$root.Children.Add($lnote)
    # links with ?parameters often carry login tokens or personal codes: warn while they are typed
    $script:FcQueryWarn = New-Text 'Este enlace lleva parámetros (?): pueden contener datos privados. Quítalos antes de buscar si no estás seguro.' 13 'Red'
    $script:FcQueryWarn.Margin = '54,4,0,0'; $script:FcQueryWarn.Visibility = 'Collapsed'
    $script:FcSearch.Add_TextChanged({
        $script:FcQueryWarn.Visibility = if ("$($script:FcSearch.Text)".Contains('?')) { 'Visible' } else { 'Collapsed' }
        Set-FcMsg $script:FcLinkMsg ''   # an old error no longer applies to new text
    })
    [void]$root.Children.Add($script:FcQueryWarn)

    $note = New-Text "OptiEleven no envía nada ni necesita una clave. Solo el hash (o el enlace) va en la dirección que abre tu navegador; el archivo no se sube.`nSi VirusTotal no lo conoce, puedes subirlo tú allí, pero lo que se sube a VirusTotal lo pueden ver otras personas y empresas." 13 'Muted'
    $note.Margin = '0,10,0,0'
    [void]$root.Children.Add($note)

    # Defender, on this PC
    [void]$root.Children.Add((New-Section 'Analizar con Defender'))
    $script:FcScan = New-Btn 'Analizar'; $script:FcScan.IsEnabled = $false
    $script:FcScan.Add_Click({ Start-FileCheckScan })
    [void]$root.Children.Add((New-ActionRow 'shield-check' 'Analizar con Microsoft Defender' 'Analiza solo este archivo en tu equipo. No mueve ni borra nada. Según la configuración de Seguridad de Windows, Defender puede consultar la nube de Microsoft o enviarle muestras.' $script:FcScan))
    $script:FcResult = New-Text '' 14 'Ink'; $script:FcResult.Margin = '54,8,0,0'
    # read aloud when the scan ends: the result changes text and colour, and nothing else would tell a screen reader
    try { [Windows.Automation.AutomationProperties]::SetLiveSetting($script:FcResult, 'Assertive') } catch {}   # .NET 4.7.1 and later
    [void]$root.Children.Add($script:FcResult)
    # after a threat: the next step, the file selected in Explorer so it can be deleted there
    $script:FcShow = New-Btn 'Mostrar en el Explorador'; $script:FcShow.HorizontalAlignment = 'Left'; $script:FcShow.Margin = '54,8,0,0'; $script:FcShow.Visibility = 'Collapsed'
    $script:FcShow.Add_Click({
        try { Start-Process explorer.exe -ArgumentList "/select,`"$script:FcPath`"" } catch { Write-Log $_.Exception.Message 'WARN'; Set-FcMsg $script:FcFileMsg (T 'No se pudo abrir el Explorador.') }
    })
    [void]$root.Children.Add($script:FcShow)
    $root
}

function New-FcMsg {
    # a red line under a control, hidden while empty, read aloud by screen readers when it changes
    $t = New-Text '' 13 'Red'; $t.Margin = '54,4,0,0'; $t.Visibility = 'Collapsed'
    try { [Windows.Automation.AutomationProperties]::SetLiveSetting($t, 'Polite') } catch {}
    $t
}

function Send-FcLiveChange($El) {
    # LiveSetting alone is silent in WPF: the change has to be raised (.NET 4.7.1 and later), as Set-CanRunStatus does
    try { ([Windows.Automation.Peers.UIElementAutomationPeer]::CreatePeerForElement($El)).RaiseAutomationEvent([Windows.Automation.Peers.AutomationEvents]::LiveRegionChanged) } catch {}
}

function Set-FcMsg($Tb, [string]$Text, [string]$Brush = 'Red') {
    # $Text comes already translated by the caller
    $Tb.Text = $Text
    $Tb.SetResourceReference($FgProp, $Brush)
    $Tb.Visibility = if ($Text) { 'Visible' } else { 'Collapsed' }
    if ($Text) { Send-FcLiveChange $Tb }
}

function Start-FileCheckLinkSearch {
    # the reason goes on screen in Spanish next to the box; the English exception text stays out of it
    if (-not "$($script:FcSearch.Text)".Trim()) { Set-FcMsg $script:FcLinkMsg (T 'Escribe un enlace, un dominio o una IP.'); return }
    try { $u = Get-VtSearchUrl $script:FcSearch.Text }
    catch { Set-FcMsg $script:FcLinkMsg (T 'Eso no es un enlace, un dominio ni una IP (no puede llevar espacios ni pasar de 2048 caracteres).'); return }
    try { Open-VtUrl $u; Set-FcMsg $script:FcLinkMsg '' }
    catch { Write-Log $_.Exception.Message 'WARN'; Set-FcMsg $script:FcLinkMsg (T 'No se pudo abrir el navegador.') }
}

function Set-FileCheckFile([string]$Path) {
    try { $fi = Get-Item -LiteralPath $Path -ErrorAction Stop } catch { Set-FcMsg $script:FcFileMsg (T 'No se pudo leer el archivo. Ciérralo si está abierto en otro programa y vuelve a elegirlo.'); return }
    $script:FcPath = $fi.FullName; $script:FcHash = $null
    $script:FcName.Text = $fi.Name
    $script:FcSize.Text = Format-Size $fi.Length
    $script:FcHashTb.Text = (T 'Calculando el hash...')
    $script:FcCopy.IsEnabled = $false; $script:FcVt.IsEnabled = $false; $script:FcScan.IsEnabled = $true
    $script:FcCopyTimer.Stop(); $script:FcCopy.Content = (T 'Copiar hash')
    $script:FcResult.Text = ''; $script:FcShow.Visibility = 'Collapsed'
    $script:FcInfo.Visibility = 'Visible'
    # MAX_PATH: without long path support Defender (and .NET Framework) may not open it; only a warning, the hash may still work
    if ($script:FcPath.Length -ge 260) { Set-FcMsg $script:FcFileMsg (T 'La ruta de este archivo es muy larga (260 caracteres o más): Defender puede no analizarlo. Cópialo a una carpeta con una ruta más corta.') }
    else { Set-FcMsg $script:FcFileMsg '' }
    # big files take a while: hashed in the background so the window never freezes
    Start-Bg -Work {
        param($A)
        try { @{ Path = $A.Path; Hash = (Get-FileHash -LiteralPath $A.Path -Algorithm SHA256 -ErrorAction Stop).Hash } }
        catch { @{ Path = $A.Path; Err = $_.Exception.Message } }
    } -ArgList @(@{ Path = $script:FcPath }) -Done { param($r) Show-FileCheckHash @($r)[0] }   # @() because $r is $null if the work failed
}

function Show-FileCheckHash($r) {
    if (-not $r) { $script:FcHashTb.Text = (T 'No se pudo leer el archivo. Ciérralo si está abierto en otro programa y vuelve a elegirlo.'); return }
    if ($r.Path -ne $script:FcPath) { return }   # another file was picked meanwhile
    # the .NET exception (in English) goes only to Activity; the screen says what to do
    if (-not $r.Hash) { Write-Log "SHA-256: $($r.Err)" 'WARN'; $script:FcHashTb.Text = (T 'No se pudo leer el archivo. Ciérralo si está abierto en otro programa y vuelve a elegirlo.'); return }
    $script:FcHash = $r.Hash.ToLowerInvariant()
    $script:FcHashTb.Text = $script:FcHash
    $script:FcCopy.IsEnabled = $true; $script:FcVt.IsEnabled = $true
}

function Start-FileCheckScan {
    if (-not $script:FcPath) { return }
    $script:FcScan.IsEnabled = $false; $script:FcShow.Visibility = 'Collapsed'
    $script:FcResult.SetResourceReference($FgProp, 'Muted')
    $script:FcResult.Text = (T 'Comprobando Defender...')
    # first Defender's state: if it isn't the active antivirus there is nothing to run
    Start-Bg -Work {
        param($A)
        try {
            $s = Get-MpComputerStatus -ErrorAction Stop
            @{ Path = $A.Path; Status = [pscustomobject]@{ AntivirusEnabled = [bool]$s.AntivirusEnabled; AMRunningMode = [string]$s.AMRunningMode } }
        }
        catch { @{ Path = $A.Path; Status = $null } }
    } -ArgList @(@{ Path = $script:FcPath }) -Done {
        param($r)
        $r = @($r)[0]
        if ($r -and $r.Path -ne $script:FcPath) { return }   # another file was picked meanwhile: don't scan the old one
        if (-not $r -or (Get-DefenderVerdict $r.Status 0) -eq 'off') { Show-DefenderResult 'off' $null ''; return }
        $script:FcResult.Text = (T 'Defender está analizando el archivo...')
        Start-Bg -Work {
            param($A)
            $exe = Join-Path $env:ProgramFiles 'Windows Defender\MpCmdRun.exe'
            if (-not (Test-Path -LiteralPath $exe)) {
                # newer Defender platforms live in ProgramData\...\Platform\<version>
                $exe = Get-ChildItem -LiteralPath (Join-Path $env:ProgramData 'Microsoft\Windows Defender\Platform') -Directory -ErrorAction SilentlyContinue |
                    Sort-Object { ($_.Name -replace '-.*$', '') -as [version] } -Descending |
                    ForEach-Object { Join-Path $_.FullName 'MpCmdRun.exe' } | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
            }
            if (-not $exe) { return @{ Path = $A.Path; Status = $A.Status; Code = $null; Out = 'MpCmdRun.exe not found' } }
            # the path goes as its own argument, never inside a command line; -DisableRemediation: report only, no quarantine or delete
            $out = & $exe -Scan -ScanType 3 -File $A.Path -DisableRemediation 2>&1 | Out-String
            @{ Path = $A.Path; Status = $A.Status; Code = $LASTEXITCODE; Out = $out }
        } -ArgList @(@{ Path = $r.Path; Status = $r.Status }) -Done {
            # Done runs later from the timer: it can't see the outer $r, so the status travels with the result
            param($x)
            $x = @($x)[0]
            if (-not $x) { Show-DefenderResult 'error' $null ''; return }
            if ($x.Path -ne $script:FcPath) { $script:FcResult.Text = ''; $script:FcScan.IsEnabled = [bool]$script:FcPath; return }   # another file was picked meanwhile
            Show-DefenderResult (Get-DefenderVerdict $x.Status $x.Code $x.Out) $x.Code $x.Out
        }
    }
}

function Show-DefenderResult([string]$Verdict, $Code, [string]$Out) {
    $script:FcScan.IsEnabled = [bool]$script:FcPath
    switch ($Verdict) {
        'clean'  {
            $script:FcResult.SetResourceReference($FgProp, 'Green')
            # "no threats" is not "safe": a new or targeted file can be unknown to Defender
            $script:FcResult.Text = (T 'Defender no ha encontrado amenazas en este archivo.') + "`n" + (T 'Eso no garantiza que sea seguro: mira también VirusTotal.')
        }
        'threat' {
            # with -DisableRemediation the detection is not kept in Windows Security: the name comes from MpCmdRun's output
            $script:FcResult.SetResourceReference($FgProp, 'Red')
            $name = Get-DefenderThreatName $Out
            $script:FcResult.Text = if ($name) { (T 'Defender ha encontrado una amenaza en este archivo: {0}. No lo abras; bórralo desde el Explorador.') -f $name } else { T 'Defender ha encontrado una amenaza en este archivo. No lo abras; bórralo desde el Explorador.' }
            $script:FcShow.Visibility = if ($script:FcPath) { 'Visible' } else { 'Collapsed' }
        }
        'off'    { $script:FcResult.SetResourceReference($FgProp, 'Muted'); $script:FcResult.Text = (T 'Defender está apagado o en modo pasivo (hay otro antivirus). Analiza el archivo con tu antivirus.') }
        default {
            $script:FcResult.SetResourceReference($FgProp, 'Red')
            $last = @("$Out" -split "`r?`n" | Where-Object { $_.Trim() }) | Select-Object -Last 1
            $c = if ($null -eq $Code) { '?' } else { $Code }
            # "open the panel as administrator" only helps if it isn't already
            $msg = if ($script:IsAdmin) { (T 'Defender no pudo analizar el archivo (código {0}). Prueba a copiarlo a otra carpeta y analízalo otra vez.') -f $c }
                   else { (T 'Defender no pudo analizar el archivo (código {0}). Si dice acceso denegado, abre el panel como administrador.') -f $c }
            $script:FcResult.Text = $msg + $(if ($last) { "`n$($last.Trim())" } else { '' })
        }
    }
    Send-FcLiveChange $script:FcResult
    Write-Log $script:FcResult.Text $(if ($Verdict -eq 'clean') { 'OK' } else { 'WARN' })
}

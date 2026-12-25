# Check my PC: what is looked at (Invoke-PcScan, in the background and without changing anything), what is found (Get-CheckFindings)
# and the only things that can be done about it (Invoke-CheckPlan, in a job: Start-PanelJob). No window code.
#
# THE LIMITS. A plan is a list of names of $CheckActions with data: there are no commands in it, so whoever writes it (the page, or the
# optional AI) can only choose among these. And Invoke-CheckPlan trusts nothing it carries: a startup entry has to be one that Windows
# has now, a tweak one of the recommended ones with undo, a file one that is there. Documents, photos and the Recycle Bin are not in the
# list, nothing here turns a protection off, and only Defender decides what is a virus and what happens to it.

$CheckActions = 'defender-on', 'defender-update', 'clean', 'startup', 'tweaks', 'scan-files', 'defender-scan'   # in the order they run: the slowest last

$CheckProgram = '\.(exe|scr|com|pif|vbs|vbe|jse|wsf|hta)$'
$CheckFake = '\.(pdf|docx?|xlsx?|pptx?|txt|jpe?g|png|gif|mp3|mp4|mkv|zip|rar)[\s.]*\.(exe|scr|com|pif|bat|cmd|vbs|vbe|js|jse|wsf|hta|msi|lnk)$'
$CheckSystem = 'svchost', 'lsass', 'csrss', 'winlogon', 'services', 'smss', 'wininit', 'dllhost', 'taskhostw', 'spoolsv', 'explorer', 'RuntimeBroker', 'dwm', 'sihost'

# ---------- looking
# the program of a startup command ('"C:\a b\c.exe" -x', 'C:\a b\c.exe -x', '%APPDATA%\c.exe'), '' if it can't be told
function Get-CommandPath([string]$Command) {
    $c = [Environment]::ExpandEnvironmentVariables($Command).Trim()
    if ($c -match '^"([^"]+)"') { return $Matches[1] }
    if ($c -match '^(.+?\.(exe|scr|com|bat|cmd|vbs|js|ps1|lnk|hta|pif))(\s|$)') { return $Matches[1] }
    ''
}
function Test-Under([string]$Path, [string[]]$Dirs) {
    try { $Path = [IO.Path]::GetFullPath($Path) } catch { return $false }   # C:\Windows\..\x.exe is not in Windows
    foreach ($d in $Dirs) { if ($d -and $Path.StartsWith($d.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase)) { return $true } }
    $false
}
function Get-CheckFolders {
    $down = try { [string](Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders' -ErrorAction Stop).'{374DE290-123F-4565-9164-39C4925E467B}' } catch { '' }
    $down = if ($down) { [Environment]::ExpandEnvironmentVariables($down) } else { Join-Path $env:USERPROFILE 'Downloads' }
    @{ Temp = @([IO.Path]::GetFullPath($env:TEMP), "$env:SystemRoot\Temp"); Downloads = $down
       Loose = @($env:APPDATA, $env:LOCALAPPDATA, $env:ProgramData, $env:PUBLIC)   # programs live in a folder of their own here, never loose
       Shown = @([Environment]::GetFolderPath('Desktop'), $env:TEMP, [Environment]::GetFolderPath('MyDocuments')); Windows = $env:SystemRoot }
}
# files that deserve a second look, by where they are and how they are called. It does not say that they are a virus: Defender does.
# Why: fake (a document that is a program), system (the name of a part of Windows, outside Windows), start (starts with Windows from a
# temporary folder), running (runs from there without a signature), loose (a program alone where none should be)
function Get-OddFiles([object[]]$Startup, [object[]]$Running, [hashtable]$In) {
    $found = [ordered]@{}
    $add = { param($Path, $Why) if ($Path -and -not $found.Contains($Path) -and $found.Count -lt 30) { $found[$Path] = $Why } }
    $signed = { param($Path) try { (Get-AuthenticodeSignature -LiteralPath $Path -ErrorAction Stop).Status -eq 'Valid' } catch { $false } }
    $risky = @($In.Temp) + $In.Downloads
    foreach ($s in $Startup) {
        $p = Get-CommandPath $s.Command
        if ($s.Enabled -and (Test-Under $p $risky) -and [IO.File]::Exists($p)) { & $add $p 'start' }
    }
    foreach ($p in @($Running | Where-Object { $_ } | Select-Object -Unique)) {
        if ($CheckSystem -contains [IO.Path]::GetFileNameWithoutExtension($p) -and -not (Test-Under $p @($In.Windows))) { & $add $p 'system' }
        elseif ((Test-Under $p $risky) -and -not (& $signed $p)) { & $add $p 'running' }
    }
    foreach ($d in @($In.Shown) + $In.Downloads) { try { foreach ($f in [IO.Directory]::EnumerateFiles($d)) { if ($f -match $CheckFake) { & $add $f 'fake' } } } catch {} }
    foreach ($d in $In.Loose) { try { foreach ($f in [IO.Directory]::EnumerateFiles($d)) { if ($f -match $CheckProgram -and -not (& $signed $f)) { & $add $f 'loose' } } } catch {} }
    foreach ($k in $found.Keys) { [pscustomobject]@{ Path = $k; Why = $found[$k] } }
}
# On: $null when Defender does not answer. Other: another antivirus that is on (Windows then turns Defender off, and that is fine)
function Get-CheckDefender {
    $d = @{ On = $null; RealTime = $null; Signatures = $null; Scan = $null; Threats = @(); Other = '' }
    try {
        $s = Get-MpComputerStatus -ErrorAction Stop
        $d.On = [bool]$s.AntivirusEnabled -and (-not $s.AMRunningMode -or $s.AMRunningMode -eq 'Normal'); $d.RealTime = [bool]$s.RealTimeProtectionEnabled
        $d.Signatures = [long]$s.AntivirusSignatureAge
        $d.Scan = [math]::Min([long]$s.QuickScanAge, [long]$s.FullScanAge)   # never = 4294967295
    }
    catch {}
    try { $d.Threats = @(Get-MpThreat -ErrorAction Stop | Where-Object IsActive | ForEach-Object { [string]$_.ThreatName }) } catch {}
    try { $d.Other = [string](Get-CimInstance -Namespace root\SecurityCenter2 -ClassName AntiVirusProduct -ErrorAction Stop | Where-Object { $_.displayName -notmatch 'Defender' -and ($_.productState -band 0x1000) } | Select-Object -First 1).displayName } catch {}
    $d
}
# memory integrity (Core isolation), only to tell: $true running, $false off, $null when Windows does not say. Nothing here changes it
function Get-MemoryIntegrity {
    try { @((Get-CimInstance -Namespace root\Microsoft\Windows\DeviceGuard -ClassName Win32_DeviceGuard -ErrorAction Stop).SecurityServicesRunning) -contains 2 } catch { $null }
}
# $P.Step tells the page what is being looked at. Each part on its own: one that fails leaves its name in Failed and the rest goes on.
# Needs Get-PathBytes and $CleanItems (cleanup), Get-StartupEntries (startup) and Read-CrashEvents (crashes).
function Invoke-PcScan([hashtable]$P) {
    $r = @{ Failed = @() }
    $parts = @(
        @{ Id = 'defender'; Do = { $r.Defender = Get-CheckDefender; $r.Integrity = Get-MemoryIntegrity } }
        @{ Id = 'files'; Do = {
            $r.Startup = @(Get-StartupEntries)
            $r.Odd = @(Get-OddFiles $r.Startup @(Get-Process -ErrorAction SilentlyContinue | ForEach-Object { try { $_.Path } catch {} }) (Get-CheckFolders)) } }
        @{ Id = 'junk'; Do = { $n = [double]0; foreach ($it in $CleanItems | Where-Object On) { foreach ($x in @(& $it.Paths)) { $n += Get-PathBytes $x -Old:([bool]$it.Old) } }; $r.Junk = $n } }
        @{ Id = 'crashes'; Do = { $r.Crashes = Read-CrashEvents 30 } }
        @{ Id = 'disk'; Do = {
            $d = [IO.DriveInfo]::new($env:SystemDrive); $r.Free = $d.AvailableFreeSpace; $r.Size = $d.TotalSize
            $r.Disks = @(Get-CimInstance -Namespace root\Microsoft\Windows\Storage -ClassName MSFT_PhysicalDisk -Property FriendlyName, HealthStatus -ErrorAction Stop | Where-Object { $_.HealthStatus -in 1, 2 } | ForEach-Object { [string]$_.FriendlyName })
            $r.Days = [int][math]::Floor(((Get-Date) - (Get-CimInstance Win32_OperatingSystem -Property LastBootUpTime -ErrorAction Stop).LastBootUpTime).TotalDays) } }
    )
    for ($i = 0; $i -lt $parts.Count; $i++) {
        $P.Step = $i; if ($P.Say) { & $P.Say $i }
        try { . $parts[$i].Do } catch { $r.Failed += $parts[$i].Id }
    }
    $P.Step = $parts.Count
    $r
}

# ---------- what was found, the worst first. Kind: fix (goes in the plan, with Plan and On), info (only told, Page opens where it is seen
# or solved), ok. Key names each one for the AI, which never gets a path with the name of the user (Get-AiReport).
function Get-CheckFindings([hashtable]$R, [object[]]$Recommended, [object[]]$CrashRows) {
    $new = { param($Key, $Kind, $Level, $Icon, $Title, $Text, $Plan, $On, $Page) [pscustomobject]@{ Key = $Key; Kind = $Kind; Level = $Level; Icon = $Icon; Title = $Title; Text = $Text; Plan = $Plan; On = [bool]$On; Page = $Page } }
    $d = $R.Defender
    if ($d) {
        if ($d.Threats.Count) { & $new 'threats' 'fix' 'bad' 'bug' ((T 'Defender ha encontrado un virus: {0}') -f (($d.Threats | Select-Object -First 3) -join ', ')) (T 'Defender lo quita y vuelve a analizar el equipo. Puede tardar unos minutos.') @{ Id = 'defender-scan' } $true }
        if ($d.Other) { & $new 'antivirus' 'ok' '' 'shield-check' ((T 'Te protege {0}') -f $d.Other) (T 'Con otro antivirus activo, Windows apaga Defender. Es lo normal.') }
        elseif ($d.On -eq $false -or $d.RealTime -eq $false) { & $new 'defender-on' 'fix' 'bad' 'shield-slash' (T 'La protección de Windows está apagada') (T 'Se vuelve a encender la protección en tiempo real de Defender.') @{ Id = 'defender-on' } $true }
        elseif ($d.On) {
            if ($d.Signatures -gt 3) { & $new 'defender-update' 'fix' 'warn' 'shield' ((T 'Defender no se actualiza desde hace {0} días') -f $d.Signatures) (T 'Se descarga la lista de virus de hoy.') @{ Id = 'defender-update' } $true }
            if (-not $d.Threats.Count) {
                if ($d.Scan -gt 3650) { & $new 'defender-scan' 'fix' 'warn' 'shield' (T 'Defender nunca ha analizado este equipo') (T 'Un análisis rápido busca virus donde suelen esconderse. Tarda unos minutos.') @{ Id = 'defender-scan' } $true }
                elseif ($d.Scan -gt 7) { & $new 'defender-scan' 'fix' 'warn' 'shield' ((T 'El último análisis de virus fue hace {0} días') -f $d.Scan) (T 'Un análisis rápido busca virus donde suelen esconderse. Tarda unos minutos.') @{ Id = 'defender-scan' } $true }
                else {
                    & $new 'no-threats' 'ok' '' 'shield-check' (T 'Defender está encendido y no ve virus') ($(if ($d.Scan) { (T 'Último análisis hace {0} días.') -f $d.Scan } else { T 'Último análisis hoy.' }))
                    & $new 'defender-scan' 'fix' '' 'shield' (T 'Analizar otra vez en busca de virus') (T 'Un análisis rápido de Defender. Tarda unos minutos.') @{ Id = 'defender-scan' } $false
                }
            }
        }
    }
    if ($R.Integrity -eq $true) { & $new 'memory-integrity' 'ok' '' 'shield-check' (T 'La integridad de memoria está encendida') (T 'Windows no deja que un driver malicioso toque su núcleo.') }
    elseif ($R.Integrity -eq $false) { & $new 'memory-integrity' 'info' '' 'shield' (T 'La integridad de memoria está apagada') (T 'Protege el núcleo de Windows de drivers maliciosos, y algunos antitrampas la piden. Se enciende en Seguridad de Windows > Seguridad del dispositivo > Aislamiento del núcleo.') }
    $odd = @($R.Odd | Where-Object { $_ })
    if ($odd.Count) {
        & $new 'odd' 'fix' 'warn' 'file-text' ((T 'Archivos raros: {0}') -f $odd.Count) (T 'Defender los analiza uno a uno. Si alguno es un virus, lo pone en cuarentena; los demás se quedan donde están.') @{ Id = 'scan-files'; Files = @($odd | ForEach-Object Path) } ($d -and $d.On)
    }
    elseif ('files' -notin $R.Failed) { & $new 'no-odd' 'ok' '' 'files' (T 'Ningún archivo raro') (T 'Ni documentos que son programas, ni programas sueltos donde no deberían estar.') }
    foreach ($n in $R.Disks) { & $new 'disk-health' 'info' 'bad' 'hard-drive' ((T 'El disco {0} avisa de que falla') -f $n) (T 'Haz copia de lo importante hoy. Esto no se arregla con un programa.') $null $false 'hardware' }
    if ($R.Size -and ($R.Free / $R.Size) -lt 0.1) { & $new 'space' 'info' 'warn' 'hard-drive' ((T 'Disco de Windows casi lleno: quedan {0:N0} GB') -f ($R.Free / 1GB)) (T 'Mira qué carpetas ocupan más y decide qué sobra.') $null $false 'disk' }
    if ($R.Junk -ge 200MB) { & $new 'junk' 'fix' '' 'broom' ((T 'Archivos basura: {0}') -f (Format-Size $R.Junk)) (T 'Temporales y restos de actualizaciones. No toca tus archivos ni la papelera. No se puede deshacer.') @{ Id = 'clean' } $true }
    elseif ($null -ne $R.Junk) { & $new 'no-junk' 'ok' '' 'broom' (T 'Casi no hay archivos basura') (Format-Size $R.Junk) }
    $rec = @($Recommended | Where-Object { $_ })
    if ($rec.Count) { & $new 'tweaks' 'fix' '' 'sliders-horizontal' ((T 'Ajustes recomendados sin aplicar: {0}') -f $rec.Count) ((($rec | Select-Object -First 4 | ForEach-Object { T $_.Name }) -join ', ') + $(if ($rec.Count -gt 4) { '...' }) + '. ' + (T 'Se deshacen desde Historial.')) @{ Id = 'tweaks'; Tweaks = @($rec | ForEach-Object Id) } $true }
    foreach ($s in @($R.Startup | Where-Object { $_ -and $_.Enabled })) {
        $p = Get-CommandPath $s.Command
        if (Test-Under $p @($env:SystemRoot, (Join-Path $env:ProgramFiles 'Windows Defender'))) { continue }   # parts of Windows, like the icon of Windows Security
        # only a file of a local drive that is really gone: WindowsApps does not let anybody look inside
        $gone = $p -match '^[A-Za-z]:\\' -and $p -notlike '*\WindowsApps\*' -and (Test-Path -LiteralPath $p.Substring(0, 3)) -and -not [IO.File]::Exists($p)
        & $new "startup:$($s.Name)" 'fix' '' 'sign-in' ((T '{0} se abre con Windows') -f $s.Name) $(if ($gone) { T 'El programa ya no existe: solo queda el aviso de arranque.' } else { T 'Si no lo necesitas nada más encender, quítalo del arranque. Se vuelve a poner en Arranque.' }) @{ Id = 'startup'; Approved = $s.Approved; Name = $(if ($s.FileName) { $s.FileName } else { $s.Name }) } $gone
    }
    foreach ($c in @($CrashRows | Where-Object { $_ -and ($_.Kind -ne 'app' -or $_.Count -ge 3) } | Select-Object -First 4)) { & $new "crash:$($c.Kind)" 'info' $c.Level 'stethoscope' $c.Title $c.Text $null $false 'crashes' }
    if ($R.Crashes -and -not @($CrashRows).Count) { & $new 'no-crashes' 'ok' '' 'stethoscope' (T 'Sin fallos en los últimos 30 días') (T 'Ni pantallas azules, ni apagones, ni programas que se cierren solos.') }
    if ($R.Days -ge 7) { & $new 'uptime' 'info' '' 'power' ((T 'Llevas {0} días sin reiniciar') -f $R.Days) (T 'Reiniciar libera memoria y termina de instalar actualizaciones. Apagar no cuenta: Windows guarda la sesión.') }
}

# ---------- fixing
# newer Defender platforms live in ProgramData\...\Platform\<version>
function Get-MpCmdRun {
    @(Get-ChildItem -LiteralPath (Join-Path $env:ProgramData 'Microsoft\Windows Defender\Platform') -Directory -ErrorAction SilentlyContinue |
        Sort-Object { ($_.Name -replace '-.*$', '') -as [version] } -Descending | ForEach-Object { Join-Path $_.FullName 'MpCmdRun.exe' }) + (Join-Path $env:ProgramFiles 'Windows Defender\MpCmdRun.exe') |
        Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
}
# one result per step: Id, Ok, Value (bytes, names or a count) and Error. A step that fails does not stop the others.
function Invoke-CheckPlan([object[]]$Plan) {
    $todo = @(foreach ($id in $CheckActions) { $Plan | Where-Object { $_ -and "$($_.Id)" -ceq $id } })
    foreach ($x in $Plan) { if ("$($x.Id)" -cnotin $CheckActions) { Write-Log "Revisar mi PC: '$($x.Id)' no está en la lista, no se hace." 'WARN' } }
    $i = 0
    foreach ($p in $todo) {
        $res = @{ Id = $p.Id; Ok = $false; Value = $null; Error = ''; Reboot = $false; Name = '' }; $at = $i++ / $todo.Count
        try {
            switch -CaseSensitive ($p.Id) {
                'defender-on' {
                    Set-JobStage 'Encendiendo la protección de Windows' $at
                    Set-MpPreference -DisableRealtimeMonitoring $false -ErrorAction Stop
                    for ($n = 0; $n -lt 20 -and -not (Get-MpComputerStatus -ErrorAction Stop).RealTimeProtectionEnabled; $n++) { Start-Sleep -Milliseconds 500 }
                    if (-not (Get-MpComputerStatus -ErrorAction Stop).RealTimeProtectionEnabled) { throw (T 'Windows no la ha dejado encender. Ábrela en Seguridad de Windows.') }
                }
                'defender-update' { Set-JobStage 'Actualizando Defender' $at; Update-MpSignature -ErrorAction Stop }
                'clean' {
                    Set-JobStage 'Limpiando archivos basura' $at
                    $w = Get-CleanWork @($CleanItems | Where-Object On); & $CleanJobWork $w.A $w.P
                    foreach ($n in @($w.P.Notes)) { Write-Log $n[0] $n[1] }
                    $res.Value = [double]$w.P.Bytes; Add-History 'cleanup' 'clean' "Limpieza terminada: $(Format-Size $w.P.Bytes) liberados"
                }
                'startup' {
                    $res.Name = "$($p.Name)"
                    $e = Get-StartupEntries | Where-Object { $_.Enabled -and $_.Approved -eq "$($p.Approved)" -and $(if ($_.FileName) { $_.FileName } else { $_.Name }) -eq "$($p.Name)" } | Select-Object -First 1
                    if (-not $e) { throw (T 'Ya no está en el arranque.') }
                    $res.Name = $e.Name; Set-StartupApproved $e.Approved $p.Name $false
                    Write-Log "Inicio: $($e.Name) desactivado" 'OK'; Add-History 'startup' 'toggle' "Inicio: $($e.Name) desactivado"
                }
                'tweaks' {
                    $ids = @($Tweaks | Where-Object { @($p.Tweaks) -contains $_.Id -and $_.Presets -contains 'R' -and -not $_.Irreversible } | ForEach-Object Id)
                    $t = Invoke-TweakChanges $ids @(); $res.Value = $ids.Count - $t.Fails; $res.Reboot = [bool]$t.Reboot
                    if ($t.Fails) { throw ((T 'No se pudieron aplicar: {0}. Mira Actividad.') -f $t.Fails) }
                }
                'scan-files' {
                    $exe = Get-MpCmdRun; if (-not $exe) { throw (T 'Defender no está disponible en este equipo.') }
                    $status = Get-MpComputerStatus -ErrorAction Stop; $bad = @(); $skipped = 0; $files = @($p.Files | Where-Object { $_ -and [IO.File]::Exists("$_") })
                    foreach ($f in $files) {
                        Set-JobStage 'Defender analiza los archivos raros' $at
                        $out = & $exe -Scan -ScanType 3 -File $f 2>&1 | Out-String   # its own argument, never inside a command line
                        switch (Get-DefenderVerdict $status $LASTEXITCODE $out) { 'threat' { $bad += [IO.Path]::GetFileName($f) } 'clean' {} default { $skipped++ } }
                    }
                    $res.Value = $bad; if ($skipped) { throw ((T 'Defender no pudo analizar {0} archivos.') -f $skipped) }
                }
                'defender-scan' {
                    Set-JobStage 'Defender busca virus. Tarda unos minutos y puedes seguir usando el PC' $at
                    Start-MpScan -ScanType QuickScan -ErrorAction Stop
                    $bad = @(Get-MpThreat -ErrorAction SilentlyContinue | Where-Object IsActive | ForEach-Object { [string]$_.ThreatName })
                    if ($bad.Count) { Remove-MpThreat -ErrorAction Stop }
                    $res.Value = $bad
                }
            }
            $res.Ok = $true
        }
        catch { $res.Error = $_.Exception.Message; Write-Log "Revisar mi PC, $($p.Id): $($_.Exception.Message)" 'WARN' }
        [pscustomobject]$res
    }
}
# a job gives back one object: the steps go inside it
function Invoke-CheckAll([object[]]$Plan) { [pscustomobject]@{ Steps = @(Invoke-CheckPlan $Plan) } }

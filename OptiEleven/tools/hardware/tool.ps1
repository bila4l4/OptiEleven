# "PC" module: hardware sheet and the Windows state that matters for gaming

function Get-HardwareReport {
    # $p: only the properties the sheet reads; a full Win32_Processor query computes LoadPercentage and takes ~1 s
    $q = { param($c, $ns, [string[]]$p) try { $a = @{ ClassName = $c; ErrorAction = 'Stop' }; if ($ns) { $a.Namespace = $ns }; if ($p) { $a.Property = $p }; Get-CimInstance @a } catch { $null } }
    $os = & $q Win32_OperatingSystem $null @('Caption'); $cs = & $q Win32_ComputerSystem; $bb = & $q Win32_BaseBoard; $bios = & $q Win32_BIOS
    $cpu = @(& $q Win32_Processor $null @('Name', 'NumberOfCores', 'NumberOfLogicalProcessors', 'MaxClockSpeed'))[0]; $gpus = @(& $q Win32_VideoController); $mem = @(& $q Win32_PhysicalMemory)
    $cv = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion' -ErrorAction SilentlyContinue
    $memTypes = @{ 24 = 'DDR3'; 26 = 'DDR4'; 29 = 'LPDDR3'; 30 = 'LPDDR4'; 34 = 'DDR5'; 35 = 'LPDDR5' }

    $sections = [ordered]@{}
    $sections['Sistema'] = [ordered]@{
        'Windows'      = "$($os.Caption -replace '^Microsoft ', '') $($cv.DisplayVersion), build $($cv.CurrentBuild).$($cv.UBR)"
        'Equipo'       = "$($cs.Manufacturer) $($cs.Model)".Trim()
        'Placa base'   = "$($bb.Manufacturer) $($bb.Product)".Trim()
        'BIOS / UEFI'  = "$($bios.SMBIOSBIOSVersion.Trim()), $(if ($bios.ReleaseDate) { $bios.ReleaseDate.ToString('dd/MM/yyyy') })"
    }
    $sections['Procesador'] = [ordered]@{
        'Modelo'       = $cpu.Name.Trim()
        'Núcleos'      = "$($cpu.NumberOfCores) núcleos, $($cpu.NumberOfLogicalProcessors) hilos"
        'Frecuencia'   = '{0:N2} GHz base' -f ($cpu.MaxClockSpeed / 1000)
    }
    $g = [ordered]@{}
    foreach ($v in $gpus) {
        $date = if ($v.DriverDate) { $v.DriverDate.ToString('dd/MM/yyyy') } else { '' }
        $g[$v.Name] = "driver $($v.DriverVersion), $date"
    }
    $sections['Gráficos'] = $g
    $total = ($mem | Measure-Object Capacity -Sum).Sum
    $speeds = @($mem | ForEach-Object { if ($_.ConfiguredClockSpeed) { $_.ConfiguredClockSpeed } else { $_.Speed } } | Select-Object -Unique)
    $type = @($mem | ForEach-Object { $memTypes[[int]$_.SMBIOSMemoryType] } | Where-Object { $_ } | Select-Object -Unique) -join '/'
    $sections['Memoria'] = [ordered]@{
        'Total'        = '{0:N0} GB {1}' -f ($total / 1GB), $type
        'Velocidad'    = "$($speeds -join ' / ') MT/s"
        'Módulos'      = (($mem | ForEach-Object { '{0:N0} GB' -f ($_.Capacity / 1GB) }) -join ' + ') + "  ($($mem.Count) módulo(s))"
    }
    $d = [ordered]@{}
    $n = 0
    # MSFT_PhysicalDisk straight through CIM: Get-PhysicalDisk loads the Storage module and takes several seconds
    $media = @{ 3 = 'HDD'; 4 = 'SSD'; 5 = 'SCM' }; $bus = @{ 1 = 'SCSI'; 3 = 'ATA'; 7 = 'USB'; 8 = 'RAID'; 10 = 'SAS'; 11 = 'SATA'; 12 = 'SD'; 17 = 'NVMe' }
    foreach ($pd in @(& $q MSFT_PhysicalDisk 'root\Microsoft\Windows\Storage')) {
        $n++; $d["Disco $n"] = '{0}, {1:N0} GB, {2}, {3}' -f $pd.FriendlyName, ($pd.Size / 1GB), $(if ($media[[int]$pd.MediaType]) { $media[[int]$pd.MediaType] } else { '?' }), $(if ($bus[[int]$pd.BusType]) { $bus[[int]$pd.BusType] } else { '?' })
    }
    $c = Get-PSDrive -Name ($env:SystemDrive.TrimEnd(':')) -ErrorAction SilentlyContinue
    if ($c) { $d["Disco del sistema ($env:SystemDrive)"] = '{0:N0} GB libres de {1:N0} GB' -f ($c.Free / 1GB), (($c.Used + $c.Free) / 1GB) }
    $sections['Almacenamiento'] = $d

    $sb = try { if ((Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\SecureBoot\State' -ErrorAction Stop).UEFISecureBootEnabled -eq 1) { 'activado' } else { 'desactivado' } } catch { 'no disponible' }
    # without admin Windows denies the TPM, but takes about 5 s to say so: don't even ask
    $tpm = if ($script:IsAdmin) { & $q Win32_Tpm 'root\cimv2\Security\MicrosoftTpm' } else { $null }
    $tpmTxt = if ($tpm) { "versión $(($tpm.SpecVersion -split ',')[0]), $(if ($tpm.IsEnabled_InitialValue) { 'activado' } else { 'desactivado' })" } elseif (-not $script:IsAdmin) { 'abre el panel como admin para verlo' } else { 'no encontrado' }
    $dg = & $q Win32_DeviceGuard 'root\Microsoft\Windows\DeviceGuard'
    $vbs = switch ([int]$dg.VirtualizationBasedSecurityStatus) { 2 { 'activa (resta algo de rendimiento)' } 1 { 'configurada, no en marcha' } default { 'desactivada' } }
    $hags = try { if ((Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers' -Name HwSchMode -ErrorAction Stop).HwSchMode -eq 2) { 'activada' } else { 'desactivada' } } catch { 'por defecto de Windows' }
    $plan = if ((powercfg /getactivescheme) -match '\((.+)\)') { $Matches[1] } else { '?' }
    $sections['Seguridad y juego'] = [ordered]@{
        'Arranque seguro' = $sb
        'TPM'             = $tpmTxt
        'VBS'             = $vbs
        'GPU por hardware (HAGS)' = $hags
        'Plan de energía' = $plan
    }
    $sections
}

# ---------- gaming check: screens below their refresh rate, a single memory module, an old graphics driver. Only reads.
# not a real card (same list as "Can my PC run it?"): virtual adapters and the basic display driver
function Test-RealAdapter([string]$Pnp, [string]$Inf) { $Pnp -and $Pnp -notmatch 'VEN_1414|VEN_15AD|\A(VMBUS|ROOT|SWD)\\' -and $Inf -ne 'display.inf' }

# a card of its own, not the one inside the processor. By name: Windows doesn't tell them apart
function Test-OwnCard([string]$Name) { $Name -match 'NVIDIA|GeForce|Radeon (\(TM\) )?(RX|PRO W)|Radeon VII|Arc.*\b[AB]\d{3}\b' -and $Name -notmatch 'Vega (\d|1[01])\b' }

function Get-GameCheckData {
    # $null = that part could not be read
    $d = [pscustomobject]@{ Monitors = $null; Memory = $null; Gpus = $null; Power = $null; Disks = $null; Free = $null; Size = $null; Tower = $false }
    try { $d.Monitors = @([GP.Display]::Read()) } catch {}
    try { $d.Memory = @(Get-CimInstance Win32_PhysicalMemory -Property Capacity, PartNumber, ConfiguredClockSpeed, FormFactor -ErrorAction Stop) } catch {}
    try { $d.Gpus = @(Get-CimInstance Win32_VideoController -Property Name, PNPDeviceID, InfFilename, DriverDate -ErrorAction Stop) } catch {}
    try { Add-Type -AssemblyName System.Windows.Forms; $s = [Windows.Forms.SystemInformation]::PowerStatus; if (-not ($s.BatteryChargeStatus -band 128)) { $d.Power = "$($s.PowerLineStatus)" } } catch {}   # 128: no battery
    try { $d.Tower = $null -eq $d.Power -and @((Get-CimInstance Win32_SystemEnclosure -Property ChassisTypes -ErrorAction Stop).ChassisTypes | Where-Object { $_ -in 3, 4, 5, 6, 7 }).Count -gt 0 } catch {}   # not a laptop nor an all-in-one
    try { $d.Disks = @(Get-CimInstance -Namespace root\Microsoft\Windows\Storage -ClassName MSFT_PhysicalDisk -Property FriendlyName, HealthStatus -ErrorAction Stop) } catch {}
    try { $v = [IO.DriveInfo]::new($env:SystemDrive); $d.Free = $v.AvailableFreeSpace; $d.Size = $v.TotalSize } catch {}
    $d
}

# the speed a memory kit for gaming is sold at, from its part number. 0 when it isn't one of these: laptop memory and basic kits
# have no XMP or EXPO profile, so there is nothing to turn on
function Get-RatedSpeed([string]$Part) {
    switch -Regex ($Part.Trim()) {
        '^F[45]-(\d{4})[CJ]' { return [int]$Matches[1] }                      # G.Skill   F4-3200C16D-16GVK, F5-6000J3038F16G
        '^CM(?!SX)\w+M\d[A-Z](\d{4})[CZ]\d' { return [int]$Matches[1] }      # Corsair   CMK32GX5M2B6000C36
        '^(?:KF|HX)[45](\d{2})C' { return 100 * [int]$Matches[1] }           # Kingston  KF432C16BB/8
        '^KHX(\d{4})C' { return [int]$Matches[1] }                           #           KHX3200C16D4/8GX
        '^BL\d+G(\d{2})C\d{2}U' { return 100 * [int]$Matches[1] }            # Crucial   BL8G32C16U4B
        '^TEAMGROUP-UD[45]-(\d{4})' { return [int]$Matches[1] }              # Team      TEAMGROUP-UD4-3600
    }
    0
}

# the drivers page of who made the card, by the maker's number in its PCI id: address and button text; nothing for another maker
function Get-DriverSite([string]$PnpId) {
    $who = switch -Regex ($PnpId) {
        'VEN_10DE' { 'NVIDIA', 'https://www.nvidia.com/en-us/drivers/'; break }
        'VEN_1002' { 'AMD', 'https://www.amd.com/en/support/download/drivers.html'; break }
        'VEN_8086' { 'Intel', 'https://www.intel.com/content/www/us/en/support/detect.html'; break }
    }
    if ($who) { $who[1], ((T 'Web de {0}') -f $who[0]) }
}

# one row per screen, one for the memory and one per card, and the disks. State: ok, warn, bad (a disk that is failing), or unknown
# (never "ok" for something unread)
function Get-GameCheck($Data, [datetime]$Now) {
    $row = { param($Kind, $State, $Title, $Text, $Uri, $Button) [pscustomobject]@{ Kind = $Kind; State = $State; Title = $Title; Text = $Text; Uri = $Uri; Button = $Button } }
    # Windows 11 may stop at Display, one step before Advanced display: the texts say the whole path
    $display = 'ms-settings:display-advanced', 'Abrir pantalla'
    $updates = 'ms-settings:windowsupdate-optionalupdates', 'Ver actualizaciones'

    $screens = @($Data.Monitors | Where-Object { $_ -and (Test-RealAdapter $_.Adapter) })
    if (-not $screens.Count) { & $row 'screen' 'unknown' (T 'Pantalla: sin datos') (T 'Windows no dice a qué frecuencia va. Míralo en Pantalla > Pantalla avanzada.') @display }
    foreach ($m in $screens) {
        $name = "$(if ($m.Primary) { T 'Pantalla principal' } else { T 'Otra pantalla' }) ($($m.Width) x $($m.Height))"
        if ($m.Hz -le 1 -or $m.MaxHz -le 1) {   # 0 and 1 mean "the hardware's default", not a rate
            & $row 'screen' 'unknown' ((T '{0}: sin datos') -f $name) (T 'Windows no dice a qué frecuencia va. Míralo en Pantalla > Pantalla avanzada.') @display
        }
        elseif ($m.MaxHz - $m.Hz -gt 1) {   # 1 Hz apart is the same rate: 59.94 is reported as 59 and as 60
            & $row 'screen' 'warn' ((T '{0}: va a {1} Hz y puede ir a {2} Hz') -f $name, $m.Hz, $m.MaxHz) (T 'Entra en Pantalla > Pantalla avanzada y elige la frecuencia más alta. Si tienes activada la frecuencia dinámica, Windows puede mostrar aquí un valor más bajo y estar bien.') @display
        }
        else { & $row 'screen' 'ok' ("${name}: $($m.Hz) Hz") (T 'Es la frecuencia más alta que ofrece a esta resolución.') }
    }
    # a tower with a graphics card, and the cable of the screen in the socket of the motherboard (the graphics inside the processor).
    # Not in a laptop: there it is how it is built
    if ($Data.Tower) {
        $own = $Data.Gpus | Where-Object { $_ -and (Test-OwnCard $_.Name) } | Select-Object -First 1
        $main = $screens | Where-Object Primary | Select-Object -First 1
        $drives = if ($main) { $Data.Gpus | Where-Object { $_ -and "$($_.PNPDeviceID)".StartsWith($main.Adapter, 'OrdinalIgnoreCase') } | Select-Object -First 1 }
        if ($own -and $drives -and -not (Test-OwnCard $drives.Name)) {
            & $row 'cable' 'warn' (T 'La pantalla está enchufada a la placa base, no a la gráfica') ((T 'Tienes una {0}, pero la imagen sale por {1}. Apaga el PC y pasa el cable de la pantalla a la gráfica: sus salidas están más abajo, por detrás.') -f $own.Name, $drives.Name)
        }
    }

    $ram = @($Data.Memory | Where-Object { $_ -and $_.Capacity -gt 0 })
    if (-not $ram.Count) { & $row 'memory' 'unknown' (T 'Memoria: sin datos') (T 'Windows no dice cuántos módulos hay. Míralo en el Administrador de tareas, en Rendimiento > Memoria.') }
    elseif ($ram.Count -eq 1) {
        & $row 'memory' 'warn' ((T 'Memoria: un solo módulo de {0:N0} GB') -f ($ram[0].Capacity / 1GB)) (T 'Es probable que frene los juegos: con dos módulos iguales la memoria suele ir más rápida (doble canal). No es seguro: algunos portátiles llevan memoria soldada o informan mal de los módulos. Mira en el manual si queda una ranura libre antes de comprar.')
    }
    else { & $row 'memory' 'ok' ((T 'Memoria: {0} módulos') -f $ram.Count) (T 'Hay más de un módulo, lo normal para jugar.') }

    # only desktop modules (8 = DIMM): in a laptop the speed can't be chosen
    $dimms = @($ram | Where-Object { $_.FormFactor -eq 8 -and $_.ConfiguredClockSpeed -gt 0 })
    if ($dimms.Count) {
        $speed = [int]($dimms | Measure-Object ConfiguredClockSpeed -Minimum).Minimum
        $rated = [int]($dimms | ForEach-Object { Get-RatedSpeed $_.PartNumber } | Measure-Object -Minimum).Minimum   # different kits run at the slowest one
        if ($rated -and [math]::Abs($speed * 2 - $rated) -le $rated * 0.05) { $speed *= 2 }   # some boards give the clock, half of the speed on the box
        if (-not $rated) { & $row 'speed' 'unknown' ((T 'Memoria a {0} MT/s') -f $speed) (T 'No se puede saber si es toda su velocidad: compárala con la que pone en su caja. Si va por debajo, activa XMP o EXPO en la BIOS.') }
        elseif ($speed -lt $rated * 0.95) { & $row 'speed' 'warn' ((T 'Memoria: va a {0} MT/s y es de {1} MT/s') -f $speed, $rated) (T 'Es lo normal al montar un PC: hay que activar el perfil XMP o EXPO en la BIOS, y en muchos juegos se nota. Si después el PC se vuelve inestable, vuelve a dejarlo como estaba.') }
        else { & $row 'speed' 'ok' ((T 'Memoria a {0} MT/s') -f $speed) (T 'Va a la velocidad a la que se vende.') }
    }

    if ($Data.Power -eq 'Offline') { & $row 'power' 'warn' (T 'El portátil no está enchufado') (T 'Con la batería, el procesador y la gráfica bajan mucho su velocidad. Enchúfalo para jugar.') }

    $cards = @($Data.Gpus | Where-Object { $_ -and (Test-RealAdapter $_.PNPDeviceID $_.InfFilename) })
    if (-not $cards.Count) { & $row 'driver' 'unknown' (T 'Driver de la gráfica: sin datos') (T 'No se ha encontrado una gráfica con su propio driver. Si tienes una, instala el de la web de NVIDIA, AMD o Intel.') @updates }
    foreach ($g in $cards) {
        $date = $g.DriverDate; $site = Get-DriverSite $g.PNPDeviceID; if (-not $site) { $site = $updates }
        # some drivers carry a made-up date (Windows' own say 2006), and with the clock wrong the date is in the future
        if (-not $date -or $date.Year -lt 2007 -or $date -gt $Now.AddDays(2)) {
            & $row 'driver' 'unknown' ((T '{0}: driver sin fecha fiable') -f $g.Name) (T 'No se puede saber si es antiguo. Compara tu versión con la de la web de NVIDIA, AMD o Intel.') @site; continue
        }
        $title = (T '{0}: driver del {1}') -f $g.Name, $date.ToString('dd/MM/yyyy')
        if ($date.Date -lt $Now.Date.AddMonths(-12)) { & $row 'driver' 'warn' $title (T 'Tiene más de 12 meses. Instala el último desde la web de NVIDIA, AMD o Intel, o desde la del fabricante si es un portátil. Si no hay uno más nuevo para tu gráfica, está bien así.') @site }
        else { & $row 'driver' 'ok' $title (T 'Tiene menos de 12 meses.') }
    }

    # HealthStatus is what the disk says of itself (SMART): 0 = healthy, 1 = warning, 2 = failing, 5 = it doesn't say
    $disks = @($Data.Disks | Where-Object { $_ })
    $ill = @($disks | Where-Object { $_.HealthStatus -in 1, 2 })
    foreach ($x in $ill) { & $row 'disk' 'bad' ((T 'El disco {0} avisa de que está fallando') -f $x.FriendlyName.Trim()) (T 'Haz copia de lo importante ya y cámbialo.') }
    if (-not @($disks | Where-Object { $_.HealthStatus -eq 0 }).Count) { if (-not $ill.Count) { & $row 'disk' 'unknown' (T 'Discos: sin datos') (T 'Windows no dice si están bien.') } }
    elseif (-not $ill.Count) { & $row 'disk' 'ok' (T 'Discos: ninguno avisa de fallos') (T 'Es lo que dicen los propios discos. Aun así, ten copia de lo importante.') }
    # both limits: a tenth of a 2 TB disk is plenty
    if ($Data.Size -and $Data.Free -lt 50GB -and $Data.Free -lt $Data.Size * 0.1) {
        & $row 'space' 'warn' ((T 'Disco de Windows casi lleno: quedan {0:N0} GB') -f ($Data.Free / 1GB)) (T 'Un SSD casi lleno escribe más despacio, y Windows y los juegos necesitan sitio para actualizarse. Mira Limpieza y Espacio en disco.') 'page:cleanup' 'Limpieza'
    }
}

function New-GameCheckCard {
    $script:GcBtn = New-Btn 'Comprobar'
    $script:GcBtn.MinWidth = 96
    $script:GcBody = [Windows.Controls.StackPanel]::new()
    $script:GcBtn.Add_Click({
        $script:GcBtn.IsEnabled = $false
        $script:GcBody.Children.Clear(); [void]$script:GcBody.Children.Add((New-Loader (T 'Comprobando...')))
        $work = [scriptblock]::Create("function Get-GameCheckData {`n${function:Get-GameCheckData}`n}`nGet-GameCheckData")
        Start-Bg $work @() { param($r)
            $script:GcBtn.IsEnabled = $true
            $script:GcBody.Children.Clear()
            foreach ($c in @(Get-GameCheck $r[0] (Get-Date))) { [void]$script:GcBody.Children.Add((New-GameCheckRow $c)) }
            Start-FadeIn $script:GcBody
        }
    })
    $sp = [Windows.Controls.StackPanel]::new(); $sp.Margin = '0,0,0,16'
    [void]$sp.Children.Add((New-ActionRow 'game-controller' 'Revisión para jugar' 'Mira la pantalla, la memoria, el driver de la gráfica y los discos. No cambia nada.' $script:GcBtn))
    [void]$sp.Children.Add($script:GcBody)
    $sp
}

function New-GameCheckRow($c) {
    $chip = switch ($c.State) { 'ok' { New-Chip 'Bien' 'GreenSoft' 'Green' } 'warn' { New-Chip 'Mejorable' 'AmberSoft' 'Amber' } 'bad' { New-Chip 'Urgente' 'RedSoft' 'Red' } default { New-Chip 'Sin datos' 'Paper3' 'Ink2' } }
    $chip.HorizontalAlignment = 'Left'; $chip.VerticalAlignment = 'Top'
    $row = [Windows.Controls.Border]::new(); $row.Style = $window.FindResource('RuleRow')
    $g = New-Cols @('104', '*', 'Auto')
    [void](Add-At $g $chip 0)
    $tx = [Windows.Controls.StackPanel]::new()
    [void]$tx.Children.Add((New-Text $c.Title 14 'Ink' 'SemiBold'))
    $d = New-Text $c.Text 13 'Ink2'; $d.Margin = '0,2,0,0'; [void]$tx.Children.Add($d)
    [void](Add-At $g $tx 1)
    if ($c.Uri) {
        $b = New-Btn $c.Button; $b.Margin = '16,0,0,0'; $b.VerticalAlignment = 'Center'; $b.Tag = $c.Uri
        $b.Add_Click({ param($s) if ($s.Tag -like 'page:*') { Select-NavKey $s.Tag.Substring(5) } else { Start-Process $s.Tag } })   # page: = one of the panel's own
        [void](Add-At $g $b 2)
    }
    $row.Child = $g
    $row
}

function New-HardwarePage {
    $root = [Windows.Controls.StackPanel]::new()
    $bar = New-Cols @('*', 'Auto'); $bar.Margin = '0,0,0,4'
    $t = New-Text 'Para pedir ayuda en un foro, o comprobar que la RAM va a su velocidad y el driver de la GPU está al día.' 14 'Muted'
    $t.VerticalAlignment = 'Center'; $t.Margin = '0,0,16,0'
    [void](Add-At $bar $t 0)
    $bCopy = New-Btn 'Copiar informe' -Primary
    [void](Add-At $bar $bCopy 1)
    [void]$root.Children.Add((New-GameCheckCard))
    [void]$root.Children.Add($bar)

    $bCopy.IsEnabled = $false
    $bCopy.Add_Click({ [Windows.Clipboard]::SetText($script:HwText); Write-Log 'Informe del equipo copiado al portapapeles.' 'OK' })
    $script:HwBody = [Windows.Controls.StackPanel]::new()
    [void]$script:HwBody.Children.Add((New-Loader (T 'Leyendo el equipo...')))
    [void]$root.Children.Add($script:HwBody)
    $script:HwCopy = $bCopy
    # WMI queries take a second or two: in the background, and the sheet is drawn when they arrive
    $work = [scriptblock]::Create("param(`$isAdmin)`n`$script:IsAdmin = `$isAdmin`nfunction Get-HardwareReport {`n${function:Get-HardwareReport}`n}`nGet-HardwareReport")
    Start-Bg $work @($script:IsAdmin) { param($r) Show-HardwareReport $r[0] }
    $root
}

function Show-HardwareReport($report) {
    $script:HwBody.Children.Clear()
    if (-not $report) { [void]$script:HwBody.Children.Add((New-Text 'No se pudo leer el equipo.' 14 'Red')); return }
    $script:HwText = ($report.Keys | ForEach-Object {
        $s = $_; "[$s]"; foreach ($k in $report[$s].Keys) { "  ${k}: $($report[$s][$k])" }; ''
    }) -join "`r`n"
    $script:HwCopy.IsEnabled = $true

    $secIcons = @{ 'Sistema' = 'windows-logo'; 'Procesador' = 'cpu'; 'Gráficos' = 'graphics-card'; 'Memoria' = 'memory'; 'Almacenamiento' = 'hard-drives'; 'Seguridad y juego' = 'shield-check' }
    $grid = New-Cols @('*', '*')   # two columns; each pair of sections in its own auto-height row
    $i = 0
    foreach ($sec in $report.Keys) {
        $col = [Windows.Controls.StackPanel]::new()
        $col.Margin = if ($i % 2 -eq 0) { '0,0,20,8' } else { '20,0,0,8' }
        if ($i % 2 -eq 0) { $rd = [Windows.Controls.RowDefinition]::new(); $rd.Height = [Windows.GridLength]::Auto; $grid.RowDefinitions.Add($rd) }
        [Windows.Controls.Grid]::SetRow($col, [math]::Floor($i / 2)); [Windows.Controls.Grid]::SetColumn($col, $i % 2); $i++
        $hh = New-Cols @('30', '*'); $hh.Margin = '0,22,0,10'
        $hi = New-Icon $secIcons[$sec] 21 'Ink2'; [void](Add-At $hh $hi 0)
        $ht = New-Text $sec 19 'Ink' 'SemiBold'; $ht.FontFamily = $window.FindResource('Display'); [void](Add-At $hh $ht 1)
        [void]$col.Children.Add($hh)
        [void]$col.Children.Add((New-Ruled))
        foreach ($k in $report[$sec].Keys) {
            $rowB = [Windows.Controls.Border]::new(); $rowB.SetResourceReference([Windows.Controls.Border]::BorderBrushProperty, 'Rule'); $rowB.BorderThickness = '0,0,0,1'; $rowB.Padding = '0,9'
            $row = New-Cols @('150', '*')
            [void](Add-At $row (New-Text $k 13.5 'Muted') 0)
            [void](Add-At $row (New-Text ([string]$report[$sec][$k]) 14 'Ink' 'Medium') 1)
            $rowB.Child = $row
            [void]$col.Children.Add($rowB)
        }
        [void]$grid.Children.Add($col)
    }
    [void]$script:HwBody.Children.Add($grid)
    Start-FadeIn $grid
}
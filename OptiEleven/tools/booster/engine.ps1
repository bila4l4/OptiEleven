# Booster engine: what it closes and pauses, how it is put back, and the memory. No window code: the panel runs it in the background
# (Start-PanelJob) and the notification area Boost in its own process.
# The state is saved in boost.json, so it can be restored even if the panel closes.

$BoostApps = @(
    @{ Icon = 'cloud'; Name = 'OneDrive';            Proc = @('OneDrive');                         On = $true;  Desc = 'Sincronización de archivos' }
    @{ Icon = 'microsoft-teams-logo'; Name = 'Microsoft Teams';     Proc = @('ms-teams', 'Teams');                On = $true;  Desc = 'Chat de trabajo' }
    @{ Icon = 'newspaper'; Name = 'Widgets';            Proc = @('Widgets', 'WidgetService');          On = $true;  Desc = 'Noticias y tiempo' }
    @{ Icon = 'device-mobile'; Name = 'Enlace móvil';       Proc = @('PhoneExperienceHost');               On = $true;  Desc = 'Conexión con el móvil' }
    @{ Icon = 'brand-adobecreativecloud'; Name = 'Adobe Creative Cloud'; Proc = @('Creative Cloud', 'CCXProcess', 'AdobeIPCBroker', 'CoreSync'); On = $true; Desc = 'Actualizador y sincronización' }
    @{ Icon = 'brand-docker'; Name = 'Docker Desktop';     Proc = @('Docker Desktop', 'com.docker.backend'); On = $true; Desc = 'Contenedores y su máquina virtual' }
    @{ Icon = 'brand-googledrive'; Name = 'Google Drive';     Proc = @('GoogleDriveFS');                  On = $false; Desc = 'Sincronización de archivos' }
    @{ Icon = 'brand-dropbox'; Name = 'Dropbox';            Proc = @('Dropbox');                       On = $false; Desc = 'Sincronización de archivos' }
    @{ Icon = 'brand-slack'; Name = 'Slack';              Proc = @('slack');                         On = $false; Desc = 'Chat de trabajo' }
    @{ Icon = 'brand-telegram'; Name = 'Telegram';           Proc = @('Telegram');                      On = $false; Desc = 'Mensajes y llamadas' }
    @{ Icon = 'brand-zoom'; Name = 'Zoom';               Proc = @('Zoom');                          On = $false; Desc = 'Corta la reunión si estás en una' }
    @{ Icon = 'images'; Name = 'Wallpaper Engine';   Proc = @('wallpaper32', 'wallpaper64');    On = $false; Desc = 'Fondos de pantalla animados' }
    @{ Icon = 'browsers'; Name = 'Navegadores';        Proc = @('chrome', 'msedge', 'firefox', 'brave', 'opera'); On = $false; Desc = 'Cierra pestañas sin guardar' }
    @{ Icon = 'brand-spotify'; Name = 'Spotify';            Proc = @('Spotify');                           On = $false; Desc = 'Música' }
    @{ Icon = 'brand-discord'; Name = 'Discord';            Proc = @('Discord');                           On = $false; Desc = 'Déjalo abierto si hablas mientras juegas' }
)
$BoostServices = @(
    @{ Icon = 'arrows-clockwise'; Name = 'wuauserv';  Label = 'Windows Update';                 On = $true }
    @{ Icon = 'cloud-arrow-down'; Name = 'BITS';      Label = 'Transferencia en segundo plano';  On = $true }
    @{ Icon = 'share-network'; Name = 'DoSvc';     Label = 'Optimización de distribución';    On = $true }
    @{ Icon = 'files'; Name = 'WSearch';   Label = 'Indexación de búsqueda';          On = $true }
    @{ Icon = 'hard-drives'; Name = 'SysMain';   Label = 'SysMain';                         On = $true }
    @{ Icon = 'printer'; Name = 'Spooler';   Label = 'Cola de impresión';               On = $false }
    @{ Icon = 'broadcast'; Name = 'DiagTrack'; Label = 'Telemetría';                      On = $true }
)
$script:BoostFile = Join-Path $script:Secure 'boost.json'   # admin-only folder: holds the services and paths to reopen

# empty the standby memory list (what ISLC does): NtSetSystemInformation with MemoryPurgeStandbyList
if (-not ('GP.Mem' -as [type])) {
    Add-Type -Namespace GP -Name Mem -MemberDefinition @'
[DllImport("ntdll.dll")] public static extern int NtSetSystemInformation(int infoClass, ref int info, int length);
[DllImport("advapi32.dll", SetLastError = true)] public static extern bool OpenProcessToken(IntPtr h, int access, out IntPtr token);
[DllImport("advapi32.dll", SetLastError = true)] public static extern bool LookupPrivilegeValue(string sys, string name, out long luid);
[StructLayout(LayoutKind.Sequential, Pack = 4)] public struct TokPriv { public int Count; public long Luid; public int Attr; }
[DllImport("advapi32.dll", SetLastError = true)] public static extern bool AdjustTokenPrivileges(IntPtr token, bool disableAll, ref TokPriv newState, int len, IntPtr prev, IntPtr ret);
[DllImport("kernel32.dll")] public static extern IntPtr GetCurrentProcess();
public static int PurgeStandby() {
    IntPtr tok; if (!OpenProcessToken(GetCurrentProcess(), 0x28, out tok)) return -1;
    TokPriv tp = new TokPriv(); tp.Count = 1; tp.Attr = 2;
    if (!LookupPrivilegeValue(null, "SeProfileSingleProcessPrivilege", out tp.Luid)) return -2;
    AdjustTokenPrivileges(tok, false, ref tp, 0, IntPtr.Zero, IntPtr.Zero);
    int cmd = 4; return NtSetSystemInformation(80, ref cmd, 4);
}
'@
}

# trim the working set of running processes (what "RAM boosters" do): Windows moves the pages not in use
# to the standby list, and emptying it afterwards leaves them as free RAM for the game
if (-not ('GP.Ws' -as [type])) {
    Add-Type -Namespace GP -Name Ws -MemberDefinition '[DllImport("psapi.dll")] public static extern bool EmptyWorkingSet(IntPtr h);'
}
function Invoke-TrimWorkingSets {
    $n = 0
    foreach ($p in Get-Process) {
        if ($p.Id -le 4) { continue }
        try { if ([GP.Ws]::EmptyWorkingSet($p.Handle)) { $n++ } } catch {}   # protected processes: no access, skipped
    }
    $n
}
function Get-FreeRam {
    # available RAM in bytes (GlobalMemoryStatusEx through ComputerInfo): the same figure as Win32_OperatingSystem.FreePhysicalMemory,
    # in ~0.1 ms instead of ~200 ms of a full CIM query on the window thread. CIM with one property is the fallback.
    try {
        if (-not $script:MemInfo) { Add-Type -AssemblyName Microsoft.VisualBasic -ErrorAction Stop; $script:MemInfo = [Microsoft.VisualBasic.Devices.ComputerInfo]::new() }
        [double]$script:MemInfo.AvailablePhysicalMemory
    }
    catch { [double](Get-CimInstance Win32_OperatingSystem -Property FreePhysicalMemory).FreePhysicalMemory * 1KB }
}

function Get-BoostState { if ($script:SecureOk -eq $false) { return $null }; if (Test-Path $script:BoostFile) { try { Get-Content $script:BoostFile -Raw -Encoding UTF8 | ConvertFrom-Json } catch { $null } } }

# Closes the apps and pauses the services with these names (from the tables above), and with $Power sets the power mode to maximum.
function Start-BoostSession([string[]]$Apps, [string[]]$Services, [bool]$Power, [bool]$Purge) {
    if ($script:SecureOk -eq $false) { throw (T 'La carpeta segura de OptiEleven no es de fiar: esta acción no se puede hacer ahora. Mira Actividad (activa «Mostrar detalles técnicos»).') }
    # boost.json is written after every change, and again in the finally: if something fails halfway (or the panel
    # is closed), what was already stopped is on record and "Terminar y restaurar" can bring it back
    $closed = @(); $paused = @(); $overlay = $null; $done = $false
    try {
        foreach ($app in $BoostApps | Where-Object { $Apps -contains $_.Name }) {
            $procs = @(Get-Process -Name $app.Proc -ErrorAction SilentlyContinue)
            if (-not $procs) { continue }
            $paths = @($procs | ForEach-Object { try { $_.Path } catch {} } | Where-Object { $_ } | Select-Object -Unique)
            $closed += [pscustomobject]@{ Name = $app.Name; Paths = $paths }
            Save-BoostState $closed $paused $overlay
            $procs | Stop-Process -Force -ErrorAction SilentlyContinue
            Write-Log "Booster: cerrada $($app.Name)"
        }
        foreach ($s in $BoostServices | Where-Object { $Services -contains $_.Name }) {
            $svc = Get-Service -Name $s.Name -ErrorAction SilentlyContinue
            if ($svc -and $svc.Status -eq 'Running') {
                Save-BoostState $closed @($paused + $s.Name) $overlay   # on record before it is stopped
                try { Stop-Service -Name $s.Name -Force -ErrorAction Stop -WarningAction SilentlyContinue; $paused += $s.Name; Write-Log "Booster: pausado $($s.Label)" }
                catch { Write-Log "Booster: no se pudo pausar $($s.Label): $($_.Exception.Message)" 'WARN' }
            }
        }
        if ($Power) {
            try {
                $overlay = Get-OverlayGuid
                Save-BoostState $closed $paused $overlay
                Set-OverlayGuid 'ded574b5-45a0-4f42-8737-46345c09c238'; Write-Log 'Booster: modo de energía en máximo rendimiento'
            } catch { Write-Log "Booster: no se pudo cambiar el modo de energía: $($_.Exception.Message)" 'WARN' }
        }
        if ($Purge) { Invoke-StandbyPurge }
        $done = $true
    }
    finally {
        if ($done -or $closed -or $paused -or $overlay) {
            try { Save-BoostState $closed $paused $overlay } catch { Write-Log "Booster: no se pudo guardar boost.json: $($_.Exception.Message)" 'ERROR' }
        }
    }
    Write-Log 'Booster activado. Pulsa "Terminar y restaurar" al acabar de jugar.' 'OK'
    Add-History 'booster' 'start' 'Booster activado. Pulsa "Terminar y restaurar" al acabar de jugar.'
}

# what "Terminar y restaurar" will bring back (services to start, apps to reopen, the power mode before)
function Save-BoostState($Closed, $Paused, $Overlay) {
    [pscustomobject]@{ Inicio = (Get-Date).ToString('s'); Apps = @($Closed); Servicios = @($Paused | Where-Object { $_ }); Overlay = $Overlay } |
        ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $script:BoostFile -Encoding UTF8
}

function Stop-BoostSession {
    $st = Get-BoostState
    if (-not $st) { return }
    # what can't be restored stays in boost.json, so the button can try again; only a full restore says "como estaba"
    $left = @(); $ovLeft = $null
    foreach ($s in @($st.Servicios)) {
        if (-not $s) { continue }
        if (-not (Get-Service -Name $s -ErrorAction SilentlyContinue)) { Write-Log "Booster: el servicio $s ya no existe" 'WARN'; continue }
        try { Start-Service -Name $s -ErrorAction Stop -WarningAction SilentlyContinue; Write-Log "Booster: reanudado $s" }
        catch { $left += $s; Write-Log "Booster: no se pudo reanudar ${s}: $($_.Exception.Message)" 'ERROR' }
    }
    foreach ($a in @($st.Apps)) {
        foreach ($p in @($a.Paths)) {
            # they are reopened without administrator rights, as Windows would open them (through Explorer)
            if ($p -and (Test-Path -LiteralPath $p)) {
                try { Start-Process explorer.exe -ArgumentList "`"$p`""; Write-Log "Booster: reabierta $($a.Name)" }
                catch { Write-Log "Booster: no se pudo reabrir $($a.Name): $($_.Exception.Message)" 'WARN' }
                break
            }
        }
    }
    if ($st.Overlay) {
        try { Set-OverlayGuid $st.Overlay }
        catch { $ovLeft = $st.Overlay; Write-Log "Booster: no se pudo restaurar el modo de energía: $($_.Exception.Message)" 'ERROR' }
    }
    if ($left -or $ovLeft) {
        Save-BoostState @() $left $ovLeft
        Write-Log 'Booster: no todo se pudo restaurar. Vuelve a pulsar "Terminar y restaurar" o reinicia el equipo.' 'WARN'
        Add-History 'booster' 'stop' 'Booster: no todo se pudo restaurar. Vuelve a pulsar "Terminar y restaurar" o reinicia el equipo.' '' $false
        return
    }
    Remove-Item -LiteralPath $script:BoostFile -Force -ErrorAction SilentlyContinue
    Write-Log 'Booster terminado: todo vuelve a como estaba.' 'OK'
    Add-History 'booster' 'stop' 'Booster terminado: todo vuelve a como estaba.'
}

# The Boost button of the icon next to the clock (OptiEleven.ps1 -QuickBoost). Closes the open apps that were chosen (put back like
# any booster session), frees the memory and does the cleanup marked by default in Cleanup, which leaves the recycle bin alone. No
# services and no power mode: nobody is told to end a session here. With a session already on, nothing else is closed.
function Invoke-QuickBoost([string[]]$Apps) {
    $before = Get-FreeRam; $closed = 0
    $open = @($BoostApps | Where-Object { $Apps -contains $_.Name -and (Get-Process -Name $_.Proc -ErrorAction SilentlyContinue) } | ForEach-Object { $_.Name })
    if ($open -and -not (Get-BoostState)) {
        Set-JobStage 'Cerrando apps...' 0.1
        Start-BoostSession $open @() $false $false
        $closed = @((Get-BoostState).Apps | Where-Object { $_ }).Count
    }
    Set-JobStage 'Liberando memoria RAM...' 0.3
    [void](Invoke-FreeMemory)
    $ram = [math]::Max([double]0, [double]((Get-FreeRam) - $before))
    Set-JobStage 'Limpiando el disco...' 0.5
    $w = Get-CleanWork @($CleanItems | Where-Object { $_.On })
    & $CleanJobWork $w.A $w.P
    foreach ($n in @($w.P.Notes)) { Write-Log $n[0] $n[1] }
    $msg = "Boost rápido: $(Format-Size $ram) más de RAM libre y $(Format-Size $w.P.Bytes) de disco limpiados. Apps cerradas: $closed."
    Write-Log $msg 'OK'; Add-History 'booster' 'quick-boost' $msg
    @{ Ram = $ram; Disk = $w.P.Bytes; Apps = $closed }
}

function Invoke-StandbyPurge {
    $before = Get-FreeRam
    $r = [GP.Mem]::PurgeStandby()
    Start-Sleep -Milliseconds 300
    $after = Get-FreeRam
    if ($r -eq 0) { Write-Log "Memoria en espera vaciada: $(Format-Size ([math]::Max([double]0, [double]($after - $before)))) más de RAM libre." 'OK' }
    else { Write-Log "No se pudo vaciar la memoria en espera (código $r). Necesita administrador." 'WARN' }
}

# trims the open processes and empties the standby memory; with $Dns the DNS cache too. Returns the processes trimmed and the RAM gained.
function Invoke-FreeMemory([switch]$Dns) {
    $before = Get-FreeRam
    $n = Invoke-TrimWorkingSets
    Start-Sleep -Milliseconds 400
    Invoke-StandbyPurge
    $freed = [math]::Max([double]0, [double]((Get-FreeRam) - $before))
    if ($Dns) {
        $dnsOk = $false; try { ipconfig /flushdns | Out-Null; $dnsOk = ($LASTEXITCODE -eq 0) } catch {}   # ipconfig doesn't throw: its exit code tells
        if (-not $dnsOk) { Write-Log 'No se pudo vaciar la caché DNS.' 'WARN' }
    }
    [pscustomobject]@{ Trimmed = $n; Ram = $freed }
}

# everything of a boost except the disk: starts the session if there is none and frees the memory. The RAM gained counts what the closed apps used.
function Invoke-Boost([string[]]$Apps, [string[]]$Services, [bool]$Power) {
    $before = Get-FreeRam
    Set-JobStage 'Cerrando apps y pausando servicios...' 0.08
    if (-not (Get-BoostState)) { Start-BoostSession $Apps $Services $Power $false }
    $st = Get-BoostState
    Set-JobStage 'Liberando memoria RAM...' 0.3
    $m = Invoke-FreeMemory
    $freed = [math]::Max([double]0, [double]((Get-FreeRam) - $before))
    Write-Log "Boost FPS: memoria recortada en $($m.Trimmed) procesos, $(Format-Size $freed) más de RAM libre." 'OK'
    [pscustomobject]@{ Apps = @($st.Apps | Where-Object { $_ }).Count; Services = @($st.Servicios | Where-Object { $_ }).Count; Ram = $freed }
}

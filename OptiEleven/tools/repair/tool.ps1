# "Repair" module: the usual repairs (from WinUtil, Optimizer and the forums), each in its own console
# Admin = $true: the console opens as administrator. From a panel without those rights Windows asks first (UAC); from one that has
# them it doesn't ask again. Admin = $false: they work on the user's own things (the Store cache and the icons of this account, a
# report), so they run as the panel does. Asked for elsewhere, the permission could come from another account: they would then
# repair that account's Store and icons, not the user's. wsreset.exe elevates itself if it needs to (its manifest says so).

$RepairDefs = @(
    @{ Icon = 'first-aid-kit'; Name = 'Reparar archivos de Windows'; Admin = $true; Time = '15 a 30 min'
       Desc = 'DISM repara la imagen del sistema y después SFC sustituye los archivos dañados. La reparación más útil cuando algo falla sin motivo.'
       Run = @('DISM /Online /Cleanup-Image /RestoreHealth', 'sfc /scannow') }
    @{ Icon = 'hard-drive'; Name = 'Comprobar el disco'; Admin = $true; Time = '1 a 5 min'
       Desc = 'Busca errores en el sistema de archivos de C: sin reiniciar. Si encuentra algo, te dirá cómo arreglarlo.'
       Run = @("chkdsk $env:SystemDrive /scan") }
    @{ Icon = 'wifi-x'; Name = 'Restablecer la red'; Admin = $true; Time = '1 min'; Confirm = 'Se reinician Winsock y TCP/IP. Hará falta reiniciar el equipo y puede que tengas que volver a conectarte al Wi-Fi.'
       Desc = 'Para cuando hay conexión pero nada carga, o el ping se ha vuelto loco tras instalar una VPN o un antivirus.'
       Run = @('netsh winsock reset', 'netsh int ip reset', 'ipconfig /flushdns', "Write-Host 'Reinicia el equipo para terminar.' -ForegroundColor Yellow") }
    @{ Icon = 'arrows-counter-clockwise'; Name = 'Restablecer Windows Update'; Admin = $true; Time = '1 min'; Confirm = 'Se paran los servicios de actualización y se renombran sus carpetas de caché. Windows las vuelve a crear.'
       Desc = 'Para actualizaciones que fallan una y otra vez o se quedan atascadas en un porcentaje.'
       # Each folder is renamed first; only if that worked is the previous .old copy removed (rmdir /s removes
       # junctions as links, it doesn't enter them) and the new copy takes its name. The last line says what happened.
       Run = @('Stop-Service wuauserv, bits, cryptsvc, msiserver -Force -ErrorAction SilentlyContinue',
               '$ok = $true',
               "foreach (`$p in '$env:SystemRoot\SoftwareDistribution', '$env:SystemRoot\System32\catroot2') { try { `$tmp = `$p + '.old-' + (Get-Date -Format yyyyMMddHHmmss); Rename-Item -LiteralPath `$p -NewName (Split-Path `$tmp -Leaf) -ErrorAction Stop; if (Test-Path -LiteralPath (`$p + '.old')) { cmd /c rmdir /s /q `"`$p.old`" }; if (-not (Test-Path -LiteralPath (`$p + '.old'))) { Rename-Item -LiteralPath `$tmp -NewName ((Split-Path `$p -Leaf) + '.old') -ErrorAction Stop } } catch { `$ok = `$false; Write-Host `$_.Exception.Message -ForegroundColor Red } }",
               'Start-Service wuauserv, bits, cryptsvc, msiserver -ErrorAction SilentlyContinue',
               "if (`$ok) { Write-Host 'Listo. Vuelve a buscar actualizaciones.' -ForegroundColor Green } else { Write-Host 'No se pudo renombrar todo: reinicia el equipo y vuelve a probar.' -ForegroundColor Yellow }") }
    @{ Icon = 'package'; Name = 'Limpiar componentes antiguos'; Admin = $true; Time = '5 a 15 min'
       Desc = 'Borra versiones viejas de componentes que dejan las actualizaciones (WinSxS). Suele liberar varios GB.'
       Run = @('DISM /Online /Cleanup-Image /StartComponentCleanup') }
    @{ Icon = 'storefront'; Name = 'Reparar la Microsoft Store'; Admin = $false; Time = 'segundos'
       Desc = 'Vacía la caché de la Store. Para descargas que no empiezan o juegos de Game Pass que no se instalan.'
       Run = @('wsreset.exe') }
    @{ Icon = 'image'; Name = 'Reconstruir la caché de iconos'; Admin = $false; Time = 'segundos'
       Desc = 'Para iconos en blanco o equivocados en el escritorio y la barra de tareas. El Explorador se reinicia.'
       # Windows restarts Explorer on its own (AutoRestartShell). It isn't started by hand from this console,
       # which may be running as administrator: that would be a whole desktop with administrator rights.
       Run = @('Stop-Process -Name explorer -Force',
               "Remove-Item `"$env:LOCALAPPDATA\IconCache.db`", `"$env:LOCALAPPDATA\Microsoft\Windows\Explorer\iconcache_*.db`" -Force -ErrorAction SilentlyContinue",
               'for ($i = 0; $i -lt 40 -and -not (Get-Process explorer -ErrorAction SilentlyContinue); $i++) { Start-Sleep -Milliseconds 250 }',
               'if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { runas /trustlevel:0x20000 explorer.exe }') }
    @{ Icon = 'battery-warning'; Name = 'Informe de la batería'; Admin = $false; Time = 'segundos'
       Desc = 'Capacidad original frente a la actual y el historial de uso. Para saber si la batería del portátil está gastada.'
       # opened through Explorer so the browser doesn't inherit administrator rights
       Run = @("powercfg /batteryreport /output `"$env:TEMP\bateria.html`"", "explorer.exe `"$env:TEMP\bateria.html`"") }
)
if ($script:OtherAccount) { $RepairDefs = @($RepairDefs | Where-Object { $_.Icon -ne 'image' }) }   # the icon cache is of one account (Get-OtherAccount in OptiEleven.ps1)

# What the console runs. It says whether it has administrator rights (its own title used to hide it), and without the ones it needs it does nothing.
function Get-ConsoleScript([string]$Title, [string[]]$Commands, [bool]$Admin) {
    # the console speaks the panel's language: the title and every Write-Host '...' text go through T
    $tl = (T $Title) -replace "'", "''"
    $Commands = @($Commands | ForEach-Object {
        [regex]::Replace($_, "Write-Host '((?:[^']|'')+)'", { param($m) "Write-Host '" + ((T ($m.Groups[1].Value -replace "''", "'")) -replace "'", "''") + "'" }) })
    $tx = @{}; foreach ($k in 'Administrador', 'Con permisos de administrador', 'Sin permisos de administrador', 'Esta reparación necesita permisos de administrador y la consola no los tiene: no se ha hecho nada.', 'Terminado. Pulsa Intro para cerrar.') { $tx[$k] = (T $k) -replace "'", "''" }
    # first of all, where modules come from: opened as administrator from a panel that is not, the console gets the list of the user, with Documents in front
    $lines = @('$env:PSModulePath = "$PSHOME\Modules;$([Environment]::GetFolderPath(''ProgramFiles''))\WindowsPowerShell\Modules"', '$adm = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)',
               "`$Host.UI.RawUI.WindowTitle = `$(if (`$adm) { '$($tx['Administrador']): ' }) + 'OptiEleven - $tl'", "Write-Host '$tl' -ForegroundColor Cyan",
               "Write-Host `$(if (`$adm) { '$($tx['Con permisos de administrador'])' } else { '$($tx['Sin permisos de administrador'])' }) -ForegroundColor DarkGray", "Write-Host ''") +
             $(if ($Admin) { "if (-not `$adm) { Write-Host '$($tx['Esta reparación necesita permisos de administrador y la consola no los tiene: no se ha hecho nada.'])' -ForegroundColor Red } else {" }) +
             ($Commands | ForEach-Object { "Write-Host '> $($_ -replace "'", "''")' -ForegroundColor DarkGray"; $_ }) +
             $(if ($Admin) { '}' }) +
             @("Write-Host ''", "Write-Host '$($tx['Terminado. Pulsa Intro para cerrar.'])' -ForegroundColor Green", 'Read-Host | Out-Null')
    $lines -join "`n"
}
function Start-ConsoleTask([string]$Title, [string[]]$Commands, [bool]$Admin) {
    # the commands are encoded in the call itself: there is no .ps1 on disk that another program could change
    $enc = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes((Get-ConsoleScript $Title $Commands $Admin)))
    $script:ConsoleTitle = $Title
    # in the background: Start-Process waits for the answer to the UAC question. 1223 = the user said no
    Start-Bg -Work {
        param($Exe, $Arg, $Admin)
        $verb = @{}; if ($Admin) { $verb.Verb = 'RunAs' }
        try { Start-Process -FilePath $Exe -ArgumentList $Arg @verb -ErrorAction Stop; 'ok' }
        catch { $x = $_.Exception; while ($x.InnerException) { $x = $x.InnerException }; if ($x.NativeErrorCode -eq 1223) { 'no' } else { $x.Message } }
    } -ArgList @("$PSHOME\powershell.exe", "-NoProfile -ExecutionPolicy Bypass -EncodedCommand $enc", $Admin) -Done {
        param($r)
        $r = [string](@($r) | Select-Object -Last 1); $n = $script:ConsoleTitle
        if ($r -eq 'ok') { Write-Log "Reparar: $n"; Add-History 'repair' 'run' "Reparación: $n"; return }
        $msg = if ($r -eq 'no') { "No has dado permiso de administrador: «$(T $n)» no se ha ejecutado y no ha cambiado nada." } else { "No se pudo abrir la consola de «$(T $n)»: $r" }
        Write-Log $msg 'WARN'
        [void][Windows.MessageBox]::Show($window, (T $msg), 'OptiEleven', 'OK', 'Warning')
    }
}

function New-RepairPage {
    $root = [Windows.Controls.StackPanel]::new()
    [void]$root.Children.Add((New-Ruled))
    for ($i = 0; $i -lt $RepairDefs.Count; $i++) {
        $d = $RepairDefs[$i]
        $act = [Windows.Controls.StackPanel]::new(); $act.Orientation = 'Horizontal'
        $tm = New-Text $d.Time 13 'Muted'; $tm.VerticalAlignment = 'Center'; $tm.Margin = '0,0,16,0'; $tm.TextWrapping = 'NoWrap'
        $b = New-Btn 'Ejecutar'; $b.Tag = $i
        if ($d.Admin -and -not $script:IsAdmin) { $b.ToolTip = (T 'Windows te pedirá permiso de administrador') }
        $b.Add_Click({
            param($src, $e)
            $def = $RepairDefs[[int]$src.Tag]
            if ($def.Confirm -and [Windows.MessageBox]::Show($window, (T $def.Confirm), (T $def.Name), 'OKCancel', 'Question') -ne 'OK') { return }
            Start-ConsoleTask $def.Name $def.Run $def.Admin
        })
        [void]$act.Children.Add($tm); [void]$act.Children.Add($b)
        [void]$root.Children.Add((New-ActionRow $d.Icon $d.Name $d.Desc $act))
    }
    $root
}

# Cleanup engine: what can be cleaned, how it is measured and the delete itself. No window code: Cleanup and Home run it in the
# background (Start-CleanJob) and the notification area Boost in its own process.

# An update is being installed, or waits for a restart to finish. IUpdateInstaller.IsBusy and ISystemInformation.RebootRequired are
# the documented questions; neither starts the service. No answer counts as yes: what is not deleted today can be deleted tomorrow.
function Test-UpdateBusy {
    try { (New-Object -ComObject Microsoft.Update.SystemInfo).RebootRequired -or (New-Object -ComObject Microsoft.Update.Installer).IsBusy } catch { $true }
}

# Old = $true: what is from the last 24 hours stays (see Get-CleanTree)
$CleanItems = @(
    @{ Id = 'temp-user'; Icon = 'folder-user'; On = $true; Name = 'Temporales de tu usuario'
       Desc = 'Lo que las apps dejan en %TEMP% y no borran. Lo de las últimas 24 horas no se toca.'
       Paths = { @($env:TEMP) }; Old = $true }
    @{ Id = 'temp-win'; Icon = 'folder-dashed'; On = $true; Admin = $true; Name = 'Temporales de Windows'
       Desc = 'La carpeta C:\Windows\Temp. Lo de las últimas 24 horas no se toca.'
       Paths = { @("$env:SystemRoot\Temp") }; Old = $true }
    @{ Id = 'wu'; Icon = 'download'; On = $true; Admin = $true; Name = 'Descargas de Windows Update'
       Desc = 'Instaladores que Windows ya ha usado o puede volver a descargar. Con una actualización a medias no se toca nada.'
       Paths = { if (-not (Test-UpdateBusy)) { "$env:SystemRoot\SoftwareDistribution\Download" } }; Old = $true; Services = @('wuauserv', 'bits') }
    @{ Id = 'do'; Icon = 'share-network'; On = $true; Admin = $true; Name = 'Caché de Optimización de distribución'
       Desc = 'Copias de actualizaciones guardadas para compartir con otros equipos.'
       Paths = { @("$env:SystemRoot\ServiceProfiles\NetworkService\AppData\Local\Microsoft\Windows\DeliveryOptimization\Cache") }
       Clean = { try { Delete-DeliveryOptimizationCache -Force -ErrorAction Stop } catch { Write-Log "Optimización de distribución: $($_.Exception.Message)" 'WARN' } } }
    @{ Id = 'dumps'; Icon = 'warning-octagon'; On = $false; Admin = $true; Name = 'Volcados e informes de errores'
       Desc = 'Informes de cuelgues de apps y de Windows de hace más de un día. Sirven para averiguar por qué falló algo: bórralos si todo va bien.'
       Paths = { @("$env:LOCALAPPDATA\CrashDumps", "$env:SystemRoot\Minidump", "$env:ProgramData\Microsoft\Windows\WER\ReportArchive", "$env:ProgramData\Microsoft\Windows\WER\ReportQueue") }; Old = $true }
    @{ Id = 'shader'; Icon = 'graphics-card'; On = $false; Name = 'Caché de sombreadores de la GPU'
       Desc = 'DirectX, AMD y NVIDIA. Límpiala tras cambiar de driver; la primera partida de cada juego irá a tirones mientras se rehace.'
       Paths = { @("$env:LOCALAPPDATA\D3DSCache", "$env:LOCALAPPDATA\AMD\DxCache", "$env:LOCALAPPDATA\AMD\DxcCache", "$env:LOCALAPPDATA\AMD\VkCache",
                   "$env:LOCALAPPDATA\AMD\GLCache", "$env:LOCALAPPDATA\NVIDIA\DXCache", "$env:LOCALAPPDATA\NVIDIA\GLCache") } }
    @{ Id = 'browsers'; Icon = 'globe'; On = $false; Name = 'Caché de los navegadores'
       Desc = 'Chrome, Edge, Brave, Opera y Firefox. No toca contraseñas, historial ni sesiones; las webs cargan algo más lentas la primera vez. El navegador que esté abierto se deja como está.'
       Paths = { $l = $env:LOCALAPPDATA   # an open browser would be left with half a cache: its index is locked, the files it names are not
                 $open = @(Get-Process -Name chrome, msedge, brave, opera, firefox -ErrorAction SilentlyContinue | ForEach-Object Name)
                 $b = @(if ($open -notcontains 'chrome') { "$l\Google\Chrome\User Data" }; if ($open -notcontains 'msedge') { "$l\Microsoft\Edge\User Data" }; if ($open -notcontains 'brave') { "$l\BraveSoftware\Brave-Browser\User Data" })
                 foreach ($d in $b) { foreach ($c in 'Cache\Cache_Data', 'Code Cache', 'GPUCache') { Resolve-Path "$d\*\$c" -ErrorAction SilentlyContinue | ForEach-Object Path } }
                 if ($open -notcontains 'opera') { foreach ($o in "$env:APPDATA\Opera Software\Opera Stable", "$env:APPDATA\Opera Software\Opera GX Stable") { foreach ($c in 'Cache\Cache_Data', 'Code Cache', 'GPUCache') { "$o\$c" } } }
                 if ($open -notcontains 'firefox') { Resolve-Path "$l\Mozilla\Firefox\Profiles\*\cache2" -ErrorAction SilentlyContinue | ForEach-Object Path } } }
    @{ Id = 'appcache'; Icon = 'chat-circle-dots'; On = $false; Name = 'Caché de Discord y Steam'
       Desc = 'Imágenes y webs que Discord y el navegador interno de Steam guardan. Se vuelven a descargar al usarlos. Si están abiertos se dejan como están.'
       Paths = { $open = @(Get-Process -Name Discord, steam -ErrorAction SilentlyContinue | ForEach-Object Name)   # like the browsers
                 if ($open -notcontains 'discord') { foreach ($c in 'Cache\Cache_Data', 'Code Cache', 'GPUCache') { "$env:APPDATA\discord\$c" } }
                 if ($open -notcontains 'steam') { "$env:LOCALAPPDATA\Steam\htmlcache"; "${env:ProgramFiles(x86)}\Steam\appcache\httpcache" } } }
    @{ Id = 'winlogs'; Icon = 'file-text'; On = $false; Admin = $true; Name = 'Registros de Windows'
       Desc = 'Logs de instalaciones y reparaciones (CBS, DISM). Solo sirven para diagnosticar fallos antiguos.'
       Paths = { @("$env:SystemRoot\Logs\CBS", "$env:SystemRoot\Logs\DISM", "$env:SystemRoot\Logs\WindowsUpdate") } }
    @{ Id = 'thumbs'; Icon = 'images'; On = $false; Name = 'Miniaturas del Explorador'
       Desc = 'Vistas previas de imágenes y vídeos. Se vuelven a crear al abrir las carpetas.'
       Files = { @(Get-ChildItem "$env:LOCALAPPDATA\Microsoft\Windows\Explorer" -Filter 'thumbcache_*.db' -Force -ErrorAction SilentlyContinue | ForEach-Object FullName) } }
    @{ Id = 'recycle'; Icon = 'trash-simple'; On = $false; Name = 'Papelera de reciclaje'
       Desc = 'Se vacía entera. Lo que haya dentro no se podrá recuperar.'
       Size = { $s = 0; try { foreach ($i in (New-Object -ComObject Shell.Application).NameSpace(10).Items()) { $s += [double]$i.Size } } catch {}; $s }
       Clean = { Clear-RecycleBin -Force -ErrorAction SilentlyContinue } }
)
# opened with another account (Get-OtherAccount in OptiEleven.ps1), these would be the files of that account
if ($script:OtherAccount) { $CleanItems = @($CleanItems | Where-Object { $_.Id -notin 'temp-user', 'shader', 'browsers', 'appcache', 'thumbs', 'recycle' }) }

# Files under $Dir (with -Dirs: its subfolders, deepest first) without ever entering a junction or a symbolic link.
# Windows PowerShell 5.1's Get-ChildItem -Recurse follows them: an elevated clean of C:\Windows\Temp, where any user can
# create a folder, would delete whatever a planted junction points to. Links are skipped (left in place), and so is
# $Dir itself if it is one, or a whole drive (a TEMP that points to D:\). The background jobs get this function as text, so it
# must not use anything of the panel.
# -Old, for the temporary folders: each file or folder right inside $Dir is one unit, and it is listed whole or not at all. It is
# left out if anything in it was written or created in the last 24 hours (an installer extracts files that keep their old write
# date), if part of it cannot be read, or if a program or a library in it is running: whoever uses it needs all its files.
function Get-CleanTree {
    param([string]$Dir, [switch]$Dirs, [switch]$Old)
    $root = [IO.DirectoryInfo]::new($Dir)
    if (-not $root.Exists -or -not $root.Parent -or ($root.Attributes -band [IO.FileAttributes]::ReparsePoint)) { return }
    $limit = [DateTime]::UtcNow.AddHours(-24)
    $found = [Collections.Generic.List[IO.DirectoryInfo]]::new()
    try { $units = $root.GetFileSystemInfos() } catch { return }
    foreach ($u in $units) {
        $unit = [Collections.Generic.List[IO.FileSystemInfo]]::new(); $keep = $false
        $stack = [Collections.Generic.Stack[IO.FileSystemInfo]]::new(); $stack.Push($u)
        while ($stack.Count) {
            $e = $stack.Pop()
            if ($Old -and ($e.LastWriteTimeUtc -gt $limit -or $e.CreationTimeUtc -gt $limit)) { $keep = $true; break }
            if ($e.Attributes -band [IO.FileAttributes]::ReparsePoint) { continue }
            $unit.Add($e)
            if ($e -is [IO.DirectoryInfo]) {
                try { foreach ($x in $e.GetFileSystemInfos()) { $stack.Push($x) } } catch { if ($Old) { $keep = $true; break } }   # access denied: that folder stays as it is
            }
            elseif ($Old -and $e.Extension -in '.exe', '.dll') {   # Windows does not let anyone open for writing what is running
                try { [IO.File]::Open($e.FullName, 'Open', 'ReadWrite', 'ReadWrite, Delete').Dispose() } catch [IO.IOException] { $keep = $true; break } catch {}
            }
        }
        if ($keep) { continue }
        foreach ($e in $unit) { if ($e -is [IO.DirectoryInfo]) { $found.Add($e) } elseif (-not $Dirs) { $e } }
    }
    if ($Dirs) { $found | Sort-Object { $_.FullName.Length } -Descending }
}

# Checked right before each delete: $Path is under $Dir and neither it nor any folder between it and $Dir (nor $Dir)
# is a link NOW. The walk above lists everything first, and in C:\Windows\Temp any user can swap a folder of theirs for
# a junction in the meantime, which would send the delete (run as administrator) to the folder it points to.
# The background job gets this function as text too.
function Test-CleanPath {
    param([string]$Path, [string]$Dir)
    try { $root = [IO.Path]::GetFullPath($Dir).TrimEnd('\') } catch { return $false }   # as Get-CleanTree's FullName has it
    if (-not $Path.StartsWith($root + '\', [StringComparison]::OrdinalIgnoreCase)) { return $false }
    $p = $Path
    while ($p.Length -ge $root.Length) {
        try { if ([IO.File]::GetAttributes($p) -band [IO.FileAttributes]::ReparsePoint) { return $false } } catch { return $false }
        if ($p.Equals($root, [StringComparison]::OrdinalIgnoreCase)) { return $true }
        $p = [IO.Path]::GetDirectoryName($p)
        if (-not $p) { return $false }
    }
    $false
}

function Get-PathBytes([string]$Path, [switch]$Old) {
    try {   # system folders may deny access: they count as 0
        if (-not (Test-Path -LiteralPath $Path -ErrorAction Stop)) { return 0 }
        $it = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
        if (-not $it.PSIsContainer) { return [double]$it.Length }
        $sum = (Get-CleanTree $Path -Old:$Old | Measure-Object Length -Sum).Sum   # what the clean would really reach
        if ($sum) { [double]$sum } else { 0 }
    }
    catch { 0 }
}

# Deletes file by file, so it can count what was freed and show progress. It gets everything as text, so it runs in any runspace.
# $P is the progress table (Current, Index, Count, Files, Bytes, Notes).
$CleanJobWork = {
    param($A, $P)
    . ([scriptblock]::Create("function Get-CleanTree {$($A.Tree)}"))   # the same walker as the panel: never enters links
    . ([scriptblock]::Create("function Test-CleanPath {$($A.Check)}"))
    . ([scriptblock]::Create("function Get-PathBytes {$($A.Measure)}"))
    function Get-JobBytes($j) { if ($j.Size) { return [double](& ([scriptblock]::Create($j.Size))) }; $t = [double]0; foreach ($p in $j.Paths) { $t += Get-PathBytes $p -Old:$j.Old }; $t }
    function Write-Log([string]$Msg, [string]$Level = 'INFO') { [void]$P.Notes.Add(@($Msg, $Level)) }   # the panel's log is not here: it writes them at the end
    foreach ($j in $A.Jobs) {
        $P.Current = $j.Name; $P.CurrentId = $j.Id; $P.Index++
        if ($j.Clean) {
            # recycle bin and delivery cache: their own command; what it freed is what it measured before less what is left
            $b = Get-JobBytes $j; try { & ([scriptblock]::Create($j.Clean)) } catch { Write-Log "$($j.Name): $($_.Exception.Message)" 'WARN' }
            $P.Bytes += [math]::Max([double]0, [double]($b - (Get-JobBytes $j))); continue
        }
        # only the services this job stops are started again: a game session may have paused them on purpose
        $stopped = @(foreach ($svc in $(if ($j.Paths) { $j.Services })) {   # nothing to delete (an update is being installed): nothing to stop
            $s = Get-Service -Name $svc -ErrorAction SilentlyContinue
            if ($s -and $s.Status -eq 'Running') { Stop-Service $svc -Force -ErrorAction SilentlyContinue; $svc }
        })
        try {
            foreach ($path in $j.Paths) {
                $item = Get-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
                if (-not $item) { continue }
                $files = if ($item.PSIsContainer) { Get-CleanTree $path -Old:$j.Old } else { $item }
                $dirs = if ($item.PSIsContainer) { Get-CleanTree $path -Dirs -Old:$j.Old }   # listed before: deleting a file makes its folder recent
                foreach ($file in $files) {
                    if ($item.PSIsContainer -and -not (Test-CleanPath $file.FullName $path)) { continue }   # a link appeared on the way: left alone
                    $len = [double]$file.Length
                    try { [IO.File]::Delete($file.FullName) }
                    catch { try { [IO.File]::SetAttributes($file.FullName, 'Normal'); [IO.File]::Delete($file.FullName) } catch { continue } }   # in use: stays
                    $P.Bytes += $len; $P.Files++
                }
                if ($item.PSIsContainer) {   # folders left empty, deepest first
                    $dirs | ForEach-Object { if (Test-CleanPath $_.FullName $path) { try { [IO.Directory]::Delete($_.FullName) } catch {} } }   # not recursive: only empty ones go
                }
            }
        }
        finally { foreach ($svc in $stopped) { Start-Service $svc -ErrorAction SilentlyContinue } }
    }
}
# what $CleanJobWork needs for these items: its two arguments
function Get-CleanWork([object[]]$Items) {
    $jobs = @(foreach ($it in $Items) {
        $paths = @(); if ($it.Paths) { $paths += @(& $it.Paths) }; if ($it.Files) { $paths += @(& $it.Files) }
        @{ Id = $it.Id; Name = (T $it.Name); Paths = $paths; Old = [bool]$it.Old; Services = @($it.Services | Where-Object { $_ }); Clean = "$($it.Clean)"; Size = "$($it.Size)" }
    })
    @{ A = @{ Jobs = $jobs; Tree = ${function:Get-CleanTree}.ToString(); Check = ${function:Test-CleanPath}.ToString(); Measure = ${function:Get-PathBytes}.ToString() }
       P = [hashtable]::Synchronized(@{ Bytes = [double]0; Files = 0; Current = ''; CurrentId = ''; Index = 0; Count = $jobs.Count; Notes = [Collections.ArrayList]::Synchronized([Collections.ArrayList]::new()) }) }
}

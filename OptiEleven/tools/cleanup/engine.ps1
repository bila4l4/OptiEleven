# Cleanup engine: what can be cleaned, how it is measured and the delete itself. No window code: Cleanup, Boost FPS and Home run it in the
# background (Start-CleanJob) and the notification area Boost in its own process.

$CleanItems = @(
    @{ Id = 'temp-user'; Icon = 'folder-user'; On = $true; Name = 'Temporales de tu usuario'
       Desc = 'Lo que las apps dejan en %TEMP% y no borran.'
       Paths = { @($env:TEMP) } }
    @{ Id = 'temp-win'; Icon = 'folder-dashed'; On = $true; Admin = $true; Name = 'Temporales de Windows'
       Desc = 'La carpeta C:\Windows\Temp.'
       Paths = { @("$env:SystemRoot\Temp") } }
    @{ Id = 'wu'; Icon = 'download'; On = $true; Admin = $true; Name = 'Descargas de Windows Update'
       Desc = 'Instaladores de actualizaciones que ya están aplicadas.'
       Paths = { @("$env:SystemRoot\SoftwareDistribution\Download") }; Services = @('wuauserv', 'bits') }
    @{ Id = 'do'; Icon = 'share-network'; On = $true; Admin = $true; Name = 'Caché de Optimización de distribución'
       Desc = 'Copias de actualizaciones guardadas para compartir con otros equipos.'
       Paths = { @("$env:SystemRoot\ServiceProfiles\NetworkService\AppData\Local\Microsoft\Windows\DeliveryOptimization\Cache") }
       Clean = { try { Delete-DeliveryOptimizationCache -Force -ErrorAction Stop } catch { Write-Log "Optimización de distribución: $($_.Exception.Message)" 'WARN' } } }
    @{ Id = 'dumps'; Icon = 'warning-octagon'; On = $true; Admin = $true; Name = 'Volcados e informes de errores'
       Desc = 'Informes de cuelgues de apps y de Windows que nadie va a leer.'
       Paths = { @("$env:LOCALAPPDATA\CrashDumps", "$env:SystemRoot\Minidump", "$env:ProgramData\Microsoft\Windows\WER\ReportArchive", "$env:ProgramData\Microsoft\Windows\WER\ReportQueue") } }
    @{ Id = 'shader'; Icon = 'graphics-card'; On = $false; Name = 'Caché de sombreadores de la GPU'
       Desc = 'DirectX, AMD y NVIDIA. Límpiala tras cambiar de driver; la primera partida de cada juego irá a tirones mientras se rehace.'
       Paths = { @("$env:LOCALAPPDATA\D3DSCache", "$env:LOCALAPPDATA\AMD\DxCache", "$env:LOCALAPPDATA\AMD\DxcCache", "$env:LOCALAPPDATA\AMD\VkCache",
                   "$env:LOCALAPPDATA\AMD\GLCache", "$env:LOCALAPPDATA\NVIDIA\DXCache", "$env:LOCALAPPDATA\NVIDIA\GLCache") } }
    @{ Id = 'browsers'; Icon = 'globe'; On = $false; Name = 'Caché de los navegadores'
       Desc = 'Chrome, Edge, Brave, Opera y Firefox. No toca contraseñas, historial ni sesiones; las webs cargan algo más lentas la primera vez.'
       Paths = { $l = $env:LOCALAPPDATA
                 @(foreach ($b in "$l\Google\Chrome\User Data", "$l\Microsoft\Edge\User Data", "$l\BraveSoftware\Brave-Browser\User Data") {
                     foreach ($c in 'Cache\Cache_Data', 'Code Cache', 'GPUCache') { Resolve-Path "$b\*\$c" -ErrorAction SilentlyContinue | ForEach-Object Path } })
                 foreach ($o in "$env:APPDATA\Opera Software\Opera Stable", "$env:APPDATA\Opera Software\Opera GX Stable") { foreach ($c in 'Cache\Cache_Data', 'Code Cache', 'GPUCache') { "$o\$c" } }
                 @(Resolve-Path "$l\Mozilla\Firefox\Profiles\*\cache2" -ErrorAction SilentlyContinue | ForEach-Object Path) } }
    @{ Id = 'appcache'; Icon = 'chat-circle-dots'; On = $false; Name = 'Caché de Discord y Steam'
       Desc = 'Imágenes y webs que Discord y el navegador interno de Steam guardan. Se vuelven a descargar al usarlos.'
       Paths = { foreach ($c in 'Cache\Cache_Data', 'Code Cache', 'GPUCache') { "$env:APPDATA\discord\$c" }
                 "$env:LOCALAPPDATA\Steam\htmlcache"; "${env:ProgramFiles(x86)}\Steam\appcache\httpcache" } }
    @{ Id = 'winlogs'; Icon = 'file-text'; On = $true; Admin = $true; Name = 'Registros de Windows'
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

# Files under $Dir (with -Dirs: its subfolders, deepest first) without ever entering a junction or a symbolic link.
# Windows PowerShell 5.1's Get-ChildItem -Recurse follows them: an elevated clean of C:\Windows\Temp, where any user can
# create a folder, would delete whatever a planted junction points to. Links are skipped (left in place), and so is
# $Dir itself if it is one. The background jobs get this function as text, so it must not use anything of the panel.
function Get-CleanTree {
    param([string]$Dir, [switch]$Dirs)
    $root = [IO.DirectoryInfo]::new($Dir)
    if (-not $root.Exists -or ($root.Attributes -band [IO.FileAttributes]::ReparsePoint)) { return }
    $stack = [Collections.Generic.Stack[IO.DirectoryInfo]]::new(); $stack.Push($root)
    $found = [Collections.Generic.List[IO.DirectoryInfo]]::new()
    while ($stack.Count) {
        $d = $stack.Pop()
        try { $entries = $d.GetFileSystemInfos() } catch { continue }   # access denied: that folder stays as it is
        foreach ($e in $entries) {
            if ($e.Attributes -band [IO.FileAttributes]::ReparsePoint) { continue }
            if ($e -is [IO.DirectoryInfo]) { $stack.Push($e); $found.Add($e) }
            elseif (-not $Dirs) { $e }
        }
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

function Get-PathBytes([string]$Path) {
    try {   # system folders may deny access: they count as 0
        if (-not (Test-Path -LiteralPath $Path -ErrorAction Stop)) { return 0 }
        $it = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
        if (-not $it.PSIsContainer) { return [double]$it.Length }
        $sum = (Get-CleanTree $Path | Measure-Object Length -Sum).Sum   # what the clean would really reach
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
    function Get-JobBytes($j) { if ($j.Size) { return [double](& ([scriptblock]::Create($j.Size))) }; $t = [double]0; foreach ($p in $j.Paths) { $t += Get-PathBytes $p }; $t }
    function Write-Log([string]$Msg, [string]$Level = 'INFO') { [void]$P.Notes.Add(@($Msg, $Level)) }   # the panel's log is not here: it writes them at the end
    foreach ($j in $A.Jobs) {
        $P.Current = $j.Name; $P.CurrentId = $j.Id; $P.Index++
        if ($j.Clean) {
            # recycle bin and delivery cache: their own command; what it freed is what it measured before less what is left
            $b = Get-JobBytes $j; try { & ([scriptblock]::Create($j.Clean)) } catch { Write-Log "$($j.Name): $($_.Exception.Message)" 'WARN' }
            $P.Bytes += [math]::Max([double]0, [double]($b - (Get-JobBytes $j))); continue
        }
        # only the services this job stops are started again: Boost FPS may have paused them on purpose
        $stopped = @(foreach ($svc in $j.Services) {
            $s = Get-Service -Name $svc -ErrorAction SilentlyContinue
            if ($s -and $s.Status -eq 'Running') { Stop-Service $svc -Force -ErrorAction SilentlyContinue; $svc }
        })
        try {
            foreach ($path in $j.Paths) {
                $item = Get-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
                if (-not $item) { continue }
                $files = if ($item.PSIsContainer) { Get-CleanTree $path } else { $item }
                foreach ($file in $files) {
                    if ($item.PSIsContainer -and -not (Test-CleanPath $file.FullName $path)) { continue }   # a link appeared on the way: left alone
                    $len = [double]$file.Length
                    try { [IO.File]::Delete($file.FullName) }
                    catch { try { [IO.File]::SetAttributes($file.FullName, 'Normal'); [IO.File]::Delete($file.FullName) } catch { continue } }   # in use: stays
                    $P.Bytes += $len; $P.Files++
                }
                if ($item.PSIsContainer) {   # folders left empty, deepest first
                    Get-CleanTree $path -Dirs | ForEach-Object { if (Test-CleanPath $_.FullName $path) { try { [IO.Directory]::Delete($_.FullName) } catch {} } }   # not recursive: only empty ones go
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
        @{ Id = $it.Id; Name = (T $it.Name); Paths = $paths; Services = @($it.Services | Where-Object { $_ }); Clean = "$($it.Clean)"; Size = "$($it.Size)" }
    })
    @{ A = @{ Jobs = $jobs; Tree = ${function:Get-CleanTree}.ToString(); Check = ${function:Test-CleanPath}.ToString(); Measure = ${function:Get-PathBytes}.ToString() }
       P = [hashtable]::Synchronized(@{ Bytes = [double]0; Files = 0; Current = ''; CurrentId = ''; Index = 0; Count = $jobs.Count; Notes = [Collections.ArrayList]::Synchronized([Collections.ArrayList]::new()) }) }
}

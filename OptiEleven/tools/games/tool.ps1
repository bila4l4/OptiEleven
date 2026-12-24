# "My games" module: finds Steam, Epic and GOG games (and the ones you add by hand) and applies Windows settings per game.
# All of them are reversible: they come off the same way they go on.

# The hand-added list feeds actions an elevated panel takes (IFEO in HKLM), so it lives in secure\ (only Administrators and
# SYSTEM can write there). The old copy in the open ProgramData folder is read once, if an elevated panel wrote it, and kept.
$script:GamesFile    = Join-Path $script:Secure 'games.json'
$script:GamesFileOld = Join-Path $script:Root 'games.json'
$GpuPrefKey = 'HKCU:\Software\Microsoft\DirectX\UserGpuPreferences'
$LayersKey  = 'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers'
$IfeoKey    = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options'
$FsoFlag    = 'DISABLEDXMAXIMIZEDWINDOWEDMODE'
$script:GamesScanning = $false; $script:GamesRescan = $false
$script:GamesQueue = [Collections.Queue]::new(); $script:GamesDupLeaf = @{}

# ---------- pure helpers (they also run in the background scan, so each one is self-contained with its own param block)
function Get-GameExeLeaf {
    # the IFEO key is the bare file name: only a plain "name.exe" is accepted, never "..", a separator or a wildcard
    param([string]$Exe)
    $leaf = try { [IO.Path]::GetFileName($Exe) } catch { '' }
    if ($leaf -and $leaf -match '\A[^\\/:*?"<>|\x00-\x1f]+\.exe\z' -and $leaf -notmatch '\A\.') { $leaf } else { $null }
}

function Test-GameExe {
    # True only for an existing .exe given by a full local path, outside the Windows folder. Store manifests and the
    # hand-added list can be edited by any user, so anything else (relative, "..", network, a system binary) is dropped.
    param([string]$Path)
    try {
        if (-not $Path -or $Path -notmatch '\A[A-Za-z]:\\' -or $Path -notmatch '\.exe\z' -or $Path -match '(\A|\\)\.{1,2}(\\|\z)') { return $false }
        if ($Path.IndexOfAny([IO.Path]::GetInvalidPathChars()) -ge 0) { return $false }
        $full = [IO.Path]::GetFullPath($Path)
        $win = [IO.Path]::GetFullPath($env:SystemRoot).TrimEnd('\') + '\'
        if ($full.StartsWith($win, [StringComparison]::OrdinalIgnoreCase)) { return $false }
        if (-not (Get-GameExeLeaf $full)) { return $false }
        [bool](Test-Path -LiteralPath $full -PathType Leaf)
    }
    catch { $false }
}

function Read-Utf8Text {
    # Steam's .vdf/.acf and Epic's .item files are UTF-8 without BOM: Get-Content would read them as ANSI in PowerShell 5.1
    param([string]$Path)
    [IO.File]::ReadAllText($Path, [Text.Encoding]::UTF8)
}

function Read-SteamLibraries {
    # the Steam folder plus every library listed in libraryfolders.vdf
    param([string]$Steam)
    $libs = @($Steam)
    $vdf = Join-Path $Steam 'steamapps\libraryfolders.vdf'
    if (Test-Path -LiteralPath $vdf) {
        $libs += @([regex]::Matches((Read-Utf8Text $vdf), '"path"\s+"([^"]+)"') | ForEach-Object { $_.Groups[1].Value -replace '\\\\', '\' })
    }
    @($libs | Where-Object { $_ } | Select-Object -Unique)
}

function Find-MainExe {
    param([string]$Dir)
    if (-not $Dir -or -not (Test-Path -LiteralPath $Dir)) { return $null }
    $skip = 'unins|crash|setup|redist|dxsetup|vcredist|vc_redist|easyanticheat|eac_|beservice|battleye|report|helper|uploader|cef|ue4prereq|dotnet|installer|update|touchup|launcherpatcher|7za?|python'
    $exes = Get-ChildItem -LiteralPath $Dir -Filter *.exe -Recurse -Depth 3 -File -ErrorAction SilentlyContinue | Where-Object { $_.BaseName -notmatch $skip }
    ($exes | Sort-Object Length -Descending | Select-Object -First 1).FullName
}

function Read-ManualGames {
    # one entry at a time: a broken entry is counted in Bad and skipped, the good ones stay
    param([string]$File)
    $items = @(); $bad = 0
    if (-not $File -or -not (Test-Path -LiteralPath $File -PathType Leaf)) { return @{ Items = @(); Bad = 0 } }
    try { $raw = Get-Content -LiteralPath $File -Raw -Encoding UTF8 | ConvertFrom-Json }
    catch { return @{ Items = @(); Bad = 1 } }
    foreach ($m in @($raw)) {   # $raw in a variable first: piping ConvertFrom-Json straight on would pass the whole array as one item
        if ($null -eq $m) { continue }   # an empty list "[]"
        try {
            if (-not $m.Name -or -not $m.Exe) { throw 'incomplete entry' }
            $exe = [string]$m.Exe
            $items += [pscustomobject]@{ Name = [string]$m.Name; Store = 'Manual'; Exe = $exe; Dir = [IO.Path]::GetDirectoryName($exe); Manual = $true }
        }
        catch { $bad++ }
    }
    @{ Items = $items; Bad = $bad }
}

function Select-GameList {
    # only valid .exe files; the same .exe found twice is shown once, but two games with the same name are both kept
    param([object[]]$Games)
    $seen = @{}
    @(@($Games) | Where-Object { $_ -and (Test-GameExe ([string]$_.Exe)) } |
        Where-Object { $k = ([string]$_.Exe).ToLowerInvariant(); if ($seen.ContainsKey($k)) { $false } else { $seen[$k] = $true; $true } } |
        Sort-Object Name, Store)
}

# the letters of the drives that are a mechanical hard disk; a disk that doesn't say what it is (USB, RAID) is left out
function Select-SlowDrive([object[]]$Disks, [object[]]$Partitions) {
    $hdd = @($Disks | Where-Object { $_.MediaType -eq 3 } | ForEach-Object { [string]$_.DeviceId })
    @($Partitions | Where-Object { [int][char]$_.DriveLetter -and $hdd -contains [string]$_.DiskNumber } | ForEach-Object { [string]$_.DriveLetter })
}
function Get-SlowDrive {
    $ns = 'root/Microsoft/Windows/Storage'
    try {
        Select-SlowDrive @(Get-CimInstance -Namespace $ns -ClassName MSFT_PhysicalDisk -Property DeviceId, MediaType -ErrorAction Stop) `
            @(Get-CimInstance -Namespace $ns -ClassName MSFT_Partition -Property DriveLetter, DiskNumber -ErrorAction Stop)
    }
    catch {}
}

function Get-InstalledGames {
    # runs in the background (Start-Bg): $ManualFile is '' when the secure folder can't be trusted
    param([string]$ManualFile)
    $games = @()
    # Steam
    try {
        $steam = (Get-ItemProperty 'HKCU:\Software\Valve\Steam' -ErrorAction Stop).SteamPath -replace '/', '\'
        foreach ($lib in (Read-SteamLibraries $steam)) {
            foreach ($acf in Get-ChildItem -LiteralPath (Join-Path $lib 'steamapps') -Filter 'appmanifest_*.acf' -ErrorAction SilentlyContinue) {
                try {
                    $txt = Read-Utf8Text $acf.FullName
                    $name = [regex]::Match($txt, '"name"\s+"([^"]+)"').Groups[1].Value
                    $dir = [regex]::Match($txt, '"installdir"\s+"([^"]+)"').Groups[1].Value
                    if (-not $name -or -not $dir -or $name -match 'Steamworks|Redistributable|Proton|Steam Linux Runtime') { continue }
                    $full = Join-Path $lib "steamapps\common\$dir"
                    $games += [pscustomobject]@{ Name = $name; Store = 'Steam'; Exe = (Find-MainExe $full); Dir = $full; Manual = $false }
                }
                catch {}
            }
        }
    }
    catch {}
    # Epic
    foreach ($item in Get-ChildItem -LiteralPath "$env:ProgramData\Epic\EpicGamesLauncher\Data\Manifests" -Filter *.item -ErrorAction SilentlyContinue) {
        try {
            $j = Read-Utf8Text $item.FullName | ConvertFrom-Json
            if (-not $j.DisplayName -or -not $j.InstallLocation) { continue }
            $exe = if ($j.LaunchExecutable) { Join-Path $j.InstallLocation $j.LaunchExecutable } else { Find-MainExe $j.InstallLocation }
            $games += [pscustomobject]@{ Name = $j.DisplayName; Store = 'Epic'; Exe = $exe; Dir = $j.InstallLocation; Manual = $false }
        }
        catch {}
    }
    # GOG
    foreach ($k in Get-ChildItem 'HKLM:\SOFTWARE\WOW6432Node\GOG.com\Games' -ErrorAction SilentlyContinue) {
        $p = Get-ItemProperty $k.PSPath -ErrorAction SilentlyContinue
        if (-not $p.gameName) { continue }
        $exe = if ($p.exe) { $p.exe } elseif ($p.path -and $p.exeFile) { Join-Path $p.path $p.exeFile } else { $null }
        $games += [pscustomobject]@{ Name = $p.gameName; Store = 'GOG'; Exe = $exe; Dir = $p.path; Manual = $false }
    }
    # added by hand
    $man = Read-ManualGames $ManualFile
    $games += @($man.Items)
    @{ Games = @(Select-GameList $games); Bad = $man.Bad; Slow = @(Get-SlowDrive) }
}

function Read-GameListFile {
    # the hand-added list as it is on disk ({Name, Exe} entries); throws if the file can't be read, so nobody overwrites it
    param([string]$File)
    if (-not (Test-Path -LiteralPath $File -PathType Leaf)) { return @() }
    $raw = Get-Content -LiteralPath $File -Raw -Encoding UTF8 | ConvertFrom-Json
    @(@($raw) | Where-Object { $_ } | Select-Object Name, Exe)
}

function Remove-ManualGame {
    param([object[]]$List, [string]$Exe)
    @(@($List) | Where-Object { $_ -and [string]$_.Exe -ne $Exe } | Select-Object Name, Exe)
}

function Save-GameListFile {
    # written next to it first and then swapped in, so a failure never leaves half a file
    param([string]$File, [object[]]$List)
    $json = ConvertTo-Json @(@($List) | Where-Object { $_ } | Select-Object Name, Exe) -Depth 3
    if (-not $json) { $json = '[]' }
    $tmp = "$File.tmp"
    [IO.File]::WriteAllText($tmp, $json, [Text.UTF8Encoding]::new($true))
    if (Test-Path -LiteralPath $File) { [IO.File]::Replace($tmp, $File, [NullString]::Value) } else { [IO.File]::Move($tmp, $File) }
}

function Import-OldGameList([string]$Old, [string]$New) {
    # one-time move of the old list (open ProgramData folder) to secure\, only as administrator. It is used only if an
    # elevated panel wrote it; the new file, even empty, marks the move as done. The old file is left where it is.
    if (-not $script:IsAdmin -or -not $script:SecureOk -or (Test-Path -LiteralPath $New) -or -not (Test-Path -LiteralPath $Old -PathType Leaf)) { return }
    $keep = @()
    if ((Test-TrustedItem $Old) -and (Get-Item -LiteralPath $Old -Force).Length -lt 1MB) {
        $keep = @((Read-ManualGames $Old).Items | Where-Object { Test-GameExe $_.Exe })
    }
    else { Write-Log 'Lista antigua de juegos ignorada: no la escribió el panel como administrador.' 'WARN' }
    try { Save-GameListFile $New $keep; Write-Log ((T 'Juegos añadidos a mano pasados a la carpeta segura: {0}.') -f $keep.Count) 'OK' }
    catch { Write-Log ((T 'No se pudo pasar la lista de juegos a la carpeta segura: {0}') -f $_.Exception.Message) 'ERROR' }
}

# --- the three per-game settings
function Get-RegString([string]$Key, [string]$Name) { try { [string](Get-Item -LiteralPath $Key -ErrorAction Stop).GetValue($Name) } catch { '' } }

function Test-GameGpu([string]$Exe) { (Get-RegString $GpuPrefKey $Exe) -match 'GpuPreference=2;' }
# the registry string for UserGpuPreferences ('' = remove the value). Off puts back the preference the user had
# before ($Prev, e.g. 'GpuPreference=1;' = power saving, set in Settings > Display > Graphics), not "let Windows decide".
function Get-GpuPrefValue([string]$Current, [bool]$On, [string]$Prev) {
    $rest = $Current -replace 'GpuPreference=\d;', ''
    if ($On) { return "GpuPreference=2;$rest" }
    if ($Prev -match '\AGpuPreference=[01];\z') { return "$Prev$rest" }
    $rest
}
function Set-GameGpu([string]$Exe, [bool]$On) {
    $cur = Get-RegString $GpuPrefKey $Exe
    $id = "game-gpu|$Exe"   # not a tweak id: the tweak engine and the v1 import never read it
    $prev = ''
    if ($On) {
        # saved before the change, and only once: a preference other than "high performance" that the user chose
        $m = [regex]::Match($cur, 'GpuPreference=[01];')
        if ($m.Success -and -not (Get-Backup $id)) { Save-Backup $id ([pscustomobject]@{ Time = (Get-Date).ToString('s'); Pref = $m.Value }) }
    }
    else { $bk = Get-Backup $id; if ($bk) { $prev = [string]$bk.Pref } }
    $v = Get-GpuPrefValue $cur $On $prev
    if ($v) { Set-RegValue $GpuPrefKey $Exe $v 'String' } else { Remove-RegValue $GpuPrefKey $Exe }
    if (-not $On -and (Get-Backup $id)) { Remove-Backup $id }
}

function Test-GameFso([string]$Exe) { (Get-RegString $LayersKey $Exe) -match $FsoFlag }
function Set-GameFso([string]$Exe, [bool]$On) {
    $tokens = @((Get-RegString $LayersKey $Exe) -split '\s+' | Where-Object { $_ -and $_ -ne '~' -and $_ -ne $FsoFlag })
    if ($On) { $tokens += $FsoFlag }
    if ($tokens) { Set-RegValue $LayersKey $Exe ('~ ' + ($tokens -join ' ')) 'String' } else { Remove-RegValue $LayersKey $Exe }
}

function Test-GamePrio([string]$Exe) {
    $leaf = Get-GameExeLeaf $Exe; if (-not $leaf) { return $false }
    try { (Get-ItemProperty -LiteralPath "$IfeoKey\$leaf\PerfOptions" -Name CpuPriorityClass -ErrorAction Stop).CpuPriorityClass -eq 3 } catch { $false }
}
function Set-GamePrio([string]$Exe, [bool]$On) {
    $leaf = Get-GameExeLeaf $Exe
    if (-not $leaf) { throw "Not a plain .exe name: $Exe" }   # never builds an IFEO path from "..", a separator or a wildcard
    $k = "$IfeoKey\$leaf"
    if ($On) { Set-RegValue "$k\PerfOptions" 'CpuPriorityClass' 3 'DWord'; return }
    Remove-RegValue "$k\PerfOptions" 'CpuPriorityClass'
    foreach ($kk in "$k\PerfOptions", $k) {   # cleans up only what was left empty
        $it = Get-Item -LiteralPath $kk -ErrorAction SilentlyContinue
        if ($it -and $it.ValueCount -eq 0 -and $it.SubKeyCount -eq 0) { Remove-Item -LiteralPath $kk -ErrorAction SilentlyContinue }
    }
}

function Invoke-GameSetting([string]$Exe, [string]$Kind, [bool]$On) {
    # applies one setting and writes it to the log and History; $false if it failed (the caller tells the user)
    try {
        switch ($Kind) { 'gpu' { Set-GameGpu $Exe $On } 'fso' { Set-GameFso $Exe $On } 'prio' { Set-GamePrio $Exe $On } }
        $what = @{ gpu = 'GPU de alto rendimiento'; fso = 'sin optimizaciones de pantalla completa'; prio = 'prioridad alta' }[$Kind]
        Write-Log ("{0}: {1} {2}" -f (Split-Path $Exe -Leaf), $what, $(if ($On) { 'activado' } else { 'quitado' })) 'OK'
        Add-History 'games' 'toggle' ("{0}: {1} {2}" -f (Split-Path $Exe -Leaf), $what, $(if ($On) { 'activado' } else { 'quitado' }))
        $true
    }
    catch { Write-Log "No se pudo cambiar $($Exe): $($_.Exception.Message)" 'ERROR'; $false }
}

# ---------- page
function Set-GamesNote([string]$Text, [string]$Brush = 'Red') {
    # the page's own message line (the log is only visible with "Show technical details" on); $Text comes already translated
    $script:GamesNote.Text = $Text
    $script:GamesNote.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, $Brush)
    $script:GamesNote.Visibility = if ($Text) { 'Visible' } else { 'Collapsed' }
    if ($Text) { try { ([Windows.Automation.Peers.UIElementAutomationPeer]::CreatePeerForElement($script:GamesNote)).RaiseAutomationEvent([Windows.Automation.Peers.AutomationEvents]::LiveRegionChanged) } catch {} }
}

function New-GameSwitch([string]$Exe, [string]$Name, [string]$Kind, [bool]$Checked) {
    $sw = New-Switch; $sw.IsChecked = $Checked
    $sw.Tag = @{ Exe = $Exe; Name = $Name; Kind = $Kind }
    $sw.Add_Click({
        param($src, $e)
        if (-not (Confirm-Admin)) { $src.IsChecked = -not $src.IsChecked; return }
        $t = $src.Tag; $on = [bool]$src.IsChecked
        if (Invoke-GameSetting $t.Exe $t.Kind $on) { Set-GamesNote '' }
        else { $src.IsChecked = -not $on; Set-GamesNote ((T 'No se pudo cambiar el ajuste de {0}.') -f $t.Name) }
    })
    $sw
}

function New-GameSetting($Game, [string]$Kind, [string]$Label, [string]$Tip, [bool]$Checked, [string]$OffTip = '') {
    # one switch with its own label and explanation; $Label, $Tip and $OffTip come already translated.
    # Without administrator rights the switch stays active: Confirm-Admin offers to reopen the panel.
    $sp = [Windows.Controls.StackPanel]::new(); $sp.Orientation = 'Horizontal'; $sp.Margin = '0,0,24,6'; $sp.Background = [Windows.Media.Brushes]::Transparent
    $sw = New-GameSwitch $Game.Exe $Game.Name $Kind $Checked
    [Windows.Automation.AutomationProperties]::SetName($sw, ('{0}: {1}' -f $Label, $Game.Name))
    [Windows.Automation.AutomationProperties]::SetHelpText($sw, $(if ($OffTip) { $OffTip } else { $Tip }))
    $lb = [Windows.Controls.TextBlock]::new(); $lb.Text = $Label; $lb.FontSize = 13.5; $lb.TextWrapping = 'NoWrap'; $lb.Margin = '8,0,0,0'; $lb.VerticalAlignment = 'Center'
    $lb.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, 'Ink2')
    $sp.ToolTip = $Tip; $sw.ToolTip = $Tip
    if ($OffTip) {
        # the same .exe name is in another row (RC-13): IFEO is per file name, so it would change both games
        $sw.IsEnabled = $false; $sp.ToolTip = $OffTip; $sw.ToolTip = $OffTip
        [Windows.Controls.ToolTipService]::SetShowOnDisabled($sw, $true)
    }
    [void]$sp.Children.Add($sw); [void]$sp.Children.Add($lb)
    $sp
}

function New-GameRow($Game) {
    $row = [Windows.Controls.Border]::new(); $row.Style = $window.FindResource('RuleRow'); $row.Padding = '0,10'
    $g = New-Cols @('40', '*', 'Auto')
    $ic = Get-ExeIcon $Game.Exe 28
    if (-not $ic) { $ic = New-Icon 'game-controller' 24 'Ink2' }
    $ic.VerticalAlignment = 'Top'; $ic.HorizontalAlignment = 'Left'; $ic.Margin = '0,2,0,0'
    [void](Add-At $g $ic 0)

    $sp = [Windows.Controls.StackPanel]::new(); $sp.VerticalAlignment = 'Center'
    # name and store chip: the name gets what's left and is cut with "..." on a narrow window, the chip stays next to it
    $head = [Windows.Controls.DockPanel]::new(); $head.HorizontalAlignment = 'Left'
    $chip = New-Chip $Game.Store 'Paper3' 'Ink2'; $chip.Margin = '10,0,0,0'
    if ($script:GamesSlow -contains "$($Game.Exe)".Substring(0, 1)) {
        $slow = New-Chip 'Disco lento' 'AmberSoft' 'Amber'; $slow.Margin = '8,0,0,0'
        $slow.ToolTip = T 'Está en un disco duro mecánico: tarda más en cargar y algunos juegos dan tirones. Si tienes un SSD con sitio, muévelo desde su tienda (en Steam: Propiedades > Archivos instalados).'
        [Windows.Controls.DockPanel]::SetDock($slow, 'Right'); [void]$head.Children.Add($slow)
    }
    [Windows.Controls.DockPanel]::SetDock($chip, 'Right'); [void]$head.Children.Add($chip)
    $nm = [Windows.Controls.TextBlock]::new(); $nm.Text = $Game.Name; $nm.FontSize = 15; $nm.FontWeight = 'Medium'
    $nm.TextWrapping = 'NoWrap'; $nm.TextTrimming = 'CharacterEllipsis'; $nm.VerticalAlignment = 'Center'
    $nm.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, 'Ink')
    # the .exe the settings go to, always visible on hover: it can be a launcher, or not what the list says
    $nm.ToolTip = (T 'Se aplica a: {0}. Si no es el .exe del juego, usa Añadir un juego y elige el correcto.') -f $Game.Exe
    [void]$head.Children.Add($nm)
    [void]$sp.Children.Add($head)
    if ($script:Pro) { $ex = New-Mono '' 12 'Muted'; $ex.Text = $Game.Exe; $ex.TextTrimming = 'CharacterEllipsis'; $ex.ToolTip = $Game.Exe; $ex.Margin = '0,2,0,0'; [void]$sp.Children.Add($ex) }

    $sets = [Windows.Controls.WrapPanel]::new(); $sets.Margin = '0,8,0,0'
    [void]$sets.Children.Add((New-GameSetting $Game 'gpu' (T 'GPU alta') (T 'Usa la gráfica más potente para este juego (como en Configuración > Pantalla > Gráficos).') (Test-GameGpu $Game.Exe)))
    $leaf = Get-GameExeLeaf $Game.Exe
    $prioOn = Test-GamePrio $Game.Exe
    # a shared .exe name only blocks turning priority ON: if it is already on, the switch stays usable so it can be taken off
    $off = if ($leaf -and $script:GamesDupLeaf.ContainsKey($leaf) -and -not $prioOn) { (T 'Otro juego de la lista también usa {0}: Windows aplica la prioridad por nombre de .exe y cambiaría los dos.') -f $leaf } else { '' }
    [void]$sets.Children.Add((New-GameSetting $Game 'prio' (T 'Prioridad alta') (T 'Windows le da más CPU al juego cuando se abre. Necesita administrador.') $prioOn $off))
    [void]$sets.Children.Add((New-GameSetting $Game 'fso' (T 'Pantalla completa sin optimizar') (T 'Pantalla completa: quita la capa de Windows que convierte la pantalla completa en ventana sin bordes.') (Test-GameFso $Game.Exe)))
    [void]$sp.Children.Add($sets)
    [void](Add-At $g $sp 1)

    # secondary actions in a "..." menu; a left click doesn't open a ContextMenu by itself
    $more = New-Btn ''; $more.Padding = '10,0'; $more.VerticalAlignment = 'Top'; $more.Margin = '12,0,0,0'
    $more.Content = (New-BtnIcon 0xE712 16)
    $more.ToolTip = (T 'Más opciones'); [Windows.Automation.AutomationProperties]::SetName($more, ('{0}: {1}' -f (T 'Más opciones'), $Game.Name))
    $cm = [Windows.Controls.ContextMenu]::new(); $cm.Placement = 'Bottom'
    if ($Pages.Contains('fps')) {
        $mi = [Windows.Controls.MenuItem]::new(); $mi.Header = (T 'Medir FPS')
        $mi.Add_Click({ Select-NavKey 'fps' })
        [void]$cm.Items.Add($mi)
    }
    $canRun = $false; try { $canRun = [bool]$Pages.Contains('canrun') } catch {}
    if ($canRun) {
        $mi = [Windows.Controls.MenuItem]::new(); $mi.Header = (T '¿Lo mueve mi PC?'); $mi.Tag = $Game
        # only fills in the name: the search starts when the user presses Search (Steam consent)
        $mi.Add_Click({ param($s) $script:CrPrefill = [string]$s.Tag.Name; Select-NavKey 'canrun' })
        [void]$cm.Items.Add($mi)
    }
    $mi = [Windows.Controls.MenuItem]::new(); $mi.Header = (T 'Abrir la carpeta del juego'); $mi.Tag = $Game
    $mi.Add_Click({ param($s) try { Start-Process -FilePath 'explorer.exe' -ArgumentList ('/select,"{0}"' -f $s.Tag.Exe) } catch { Write-Log "explorer: $($_.Exception.Message)" 'WARN' } })
    [void]$cm.Items.Add($mi)
    if ($Game.Manual) {
        $mi = [Windows.Controls.MenuItem]::new(); $mi.Header = (T 'Quitar de la lista'); $mi.Tag = $Game
        $mi.Add_Click({ param($s) Remove-GameFromList $s.Tag })
        [void]$cm.Items.Add($mi)
    }
    $more.ContextMenu = $cm
    $more.Add_Click({ param($s) $s.ContextMenu.PlacementTarget = $s; $s.ContextMenu.IsOpen = $true })
    [void](Add-At $g $more 2)
    $row.Child = $g
    $row
}

function Add-GameRows {
    # a few rows at a time, so the window keeps answering while icons and settings are read
    $n = 0
    while ($script:GamesQueue.Count -and $n -lt 10) {
        $n++; $gm = $script:GamesQueue.Dequeue()
        try { [void]$script:GamesList.Children.Add((New-GameRow $gm)) } catch { Write-Log "$($gm.Name): $($_.Exception.Message)" 'WARN' }
    }
    if ($script:GamesQueue.Count) { [void]$window.Dispatcher.BeginInvoke([Action] { Add-GameRows }, [System.Windows.Threading.DispatcherPriority]::Background) }
}

function Show-GamesResult($Res) {
    $script:GamesScanning = $false; $script:GamesScan.IsEnabled = $true
    if ($script:GamesRescan) { $script:GamesRescan = $false; Update-GamesList; return }   # the list changed while it was searching
    $script:GamesList.Children.Clear()
    if ($null -eq $Res -or $null -eq $Res.Games) { $script:GamesStatus.Text = (T 'No se pudieron buscar los juegos. Pulsa Buscar de nuevo.'); return }
    $games = @($Res.Games)
    if ($Res.Bad) { Write-Log ((T 'Juegos añadidos a mano no válidos: {0}. Se han saltado.') -f $Res.Bad) 'WARN' }
    $script:GamesStatus.Text = if ($games.Count) { (T '{0} juegos encontrados. Los cambios valen desde la próxima vez que abras el juego: si está abierto, ciérralo y vuelve a abrirlo. Se quitan igual.') -f $games.Count }
                               else { T 'No he encontrado juegos de Steam, Epic ni GOG. Añade el .exe de un juego a mano.' }
    $script:GamesSlow = @($Res.Slow)
    $script:GamesDupLeaf = @{}
    foreach ($grp in @($games | Group-Object { Get-GameExeLeaf $_.Exe } | Where-Object { $_.Name -and $_.Count -gt 1 })) { $script:GamesDupLeaf[$grp.Name] = $true }
    foreach ($gm in $games) { $script:GamesQueue.Enqueue($gm) }
    Add-GameRows
}

function Update-GamesList {
    # the search runs in the background; while it runs, "Search again" is off and a second call only asks for one more pass
    if ($script:GamesScanning) { $script:GamesRescan = $true; return }
    $script:GamesScanning = $true; $script:GamesScan.IsEnabled = $false
    $script:GamesQueue.Clear(); $script:GamesList.Children.Clear()
    $script:GamesStatus.Text = (T 'Buscando juegos en Steam, Epic y GOG...')
    [void]$script:GamesList.Children.Add((New-Loader 'Buscando juegos en Steam, Epic y GOG...'))
    $file = if ($script:SecureOk) { $script:GamesFile } else { '' }   # an untrusted secure folder is not read
    $fns = 'Get-GameExeLeaf', 'Test-GameExe', 'Read-Utf8Text', 'Read-SteamLibraries', 'Find-MainExe', 'Read-ManualGames', 'Select-GameList', 'Select-SlowDrive', 'Get-SlowDrive', 'Get-InstalledGames'
    $src = ($fns | ForEach-Object { "function $_ {`n$((Get-Item -LiteralPath "function:$_").ScriptBlock.ToString())`n}" }) -join "`n"
    $work = [scriptblock]::Create("$src`nGet-InstalledGames `$args[0]")
    try { Start-Bg $work @($file) { param($r) Show-GamesResult @($r)[0] } }
    catch { $script:GamesScanning = $false; $script:GamesScan.IsEnabled = $true; Write-Log "Mis juegos: $($_.Exception.Message)" 'ERROR'; Show-GamesResult $null }
}

function Test-GamesStore {
    # the hand-added list is only read and written in a trusted secure folder
    if ($script:SecureOk) { return $true }
    Set-GamesNote (T 'La carpeta segura de OptiEleven no es de fiar: los juegos añadidos a mano no se leen ni se guardan. Mira Actividad (activa «Mostrar detalles técnicos»).')
    $false
}

function Add-GameToList {
    if (-not (Confirm-Admin)) { return }
    if (-not (Test-GamesStore)) { return }
    $dlg = New-Object Microsoft.Win32.OpenFileDialog; $dlg.Filter = T 'Ejecutable del juego (*.exe)|*.exe'
    if (-not $dlg.ShowDialog($window)) { return }
    $exe = $dlg.FileName
    if (-not (Test-GameExe $exe)) { Set-GamesNote (T 'Ese archivo no vale: elige el .exe de un juego en un disco de este PC, fuera de la carpeta de Windows.'); return }
    try {
        $list = @(Read-GameListFile $script:GamesFile)
        if (@($list | Where-Object { [string]$_.Exe -eq $exe }).Count) { Set-GamesNote ((T '{0} ya está en la lista.') -f [IO.Path]::GetFileName($exe)) 'Muted'; return }
        $list += [pscustomobject]@{ Name = [IO.Path]::GetFileNameWithoutExtension($exe); Exe = $exe }
        Save-GameListFile $script:GamesFile $list
        Write-Log ((T 'Juego añadido a la lista: {0}') -f $exe) 'OK'
    }
    catch {
        Write-Log ((T 'No se pudo guardar la lista de juegos: {0}') -f $_.Exception.Message) 'ERROR'
        Set-GamesNote (T 'No se pudo guardar la lista de juegos. Mira Actividad (activa «Mostrar detalles técnicos»).'); return
    }
    Set-GamesNote ''
    Update-GamesList
}

function Remove-GameFromList($Game) {
    if (-not (Confirm-Admin)) { return }
    if (-not (Test-GamesStore)) { return }
    # its settings go too, or nothing would be left to turn them off (priority only if no other game shares the .exe name)
    $leaf = Get-GameExeLeaf $Game.Exe
    $on = @()
    if (Test-GameGpu $Game.Exe) { $on += 'gpu' }
    if (Test-GameFso $Game.Exe) { $on += 'fso' }
    if ($leaf -and -not $script:GamesDupLeaf.ContainsKey($leaf) -and (Test-GamePrio $Game.Exe)) { $on += 'prio' }
    if ($on.Count) {
        $ask = (T '¿Quitar {0} de la lista? Se quitan también sus ajustes de GPU, prioridad y pantalla completa.') -f $Game.Name
        if ([Windows.MessageBox]::Show($window, $ask, 'OptiEleven', 'OKCancel', 'Question') -ne 'OK') { return }
        $failed = @($on | Where-Object { -not (Invoke-GameSetting $Game.Exe $_ $false) })
        if ($failed.Count) { Set-GamesNote ((T 'No se pudo cambiar el ajuste de {0}.') -f $Game.Name); Update-GamesList; return }   # stays listed, so its switches can still undo it
    }
    try {
        Save-GameListFile $script:GamesFile (Remove-ManualGame @(Read-GameListFile $script:GamesFile) $Game.Exe)
        Write-Log ((T 'Juego quitado de la lista: {0}') -f $Game.Exe) 'OK'
    }
    catch {
        Write-Log ((T 'No se pudo guardar la lista de juegos: {0}') -f $_.Exception.Message) 'ERROR'
        Set-GamesNote (T 'No se pudo guardar la lista de juegos. Mira Actividad (activa «Mostrar detalles técnicos»).'); return
    }
    Set-GamesNote ''
    Update-GamesList
}

function New-GamesPage {
    $root = [Windows.Controls.StackPanel]::new()
    # header: the buttons wrap on a narrow window, the status line has the full width below them
    $bar = [Windows.Controls.StackPanel]::new(); $bar.Margin = '0,0,0,16'
    $btns = [Windows.Controls.WrapPanel]::new()
    $bAdd = New-Btn 'Añadir un juego' -Primary; $bAdd.Margin = '0,0,8,8'
    $bAdd.Add_Click({ Add-GameToList })
    $script:GamesScan = New-Btn 'Buscar de nuevo'; $script:GamesScan.Margin = '0,0,8,8'
    $script:GamesScan.Add_Click({ Update-GamesList })
    # shortcut to the canrun page, empty; each game's "..." menu opens it with the name filled in. Select-NavKey ignores
    # the key if that tool is not loaded
    $bCan = New-Btn ''; $bCan.Margin = '0,0,8,8'
    $cc = [Windows.Controls.StackPanel]::new(); $cc.Orientation = 'Horizontal'
    $ci = New-BtnIcon 'gauge' 16; $ci.Margin = '0,0,7,0'
    $cl = [Windows.Controls.TextBlock]::new(); $cl.Text = T '¿Lo mueve mi PC?'; $cl.VerticalAlignment = 'Center'
    [void]$cc.Children.Add($ci); [void]$cc.Children.Add($cl); $bCan.Content = $cc
    [Windows.Automation.AutomationProperties]::SetName($bCan, $cl.Text)
    $bCan.Add_Click({ $script:CrPrefill = $null; Select-NavKey 'canrun' })
    [void]$btns.Children.Add($bAdd); [void]$btns.Children.Add($script:GamesScan); [void]$btns.Children.Add($bCan)
    [void]$bar.Children.Add($btns)
    $script:GamesStatus = New-Text '' 14 'Muted'; $script:GamesStatus.Margin = '0,4,0,0'
    try { [Windows.Automation.AutomationProperties]::SetLiveSetting($script:GamesStatus, 'Polite') } catch {}   # .NET 4.7.1 and later
    [void]$bar.Children.Add($script:GamesStatus)
    $script:GamesNote = New-Text '' 14 'Red'; $script:GamesNote.Margin = '0,6,0,0'; $script:GamesNote.Visibility = 'Collapsed'
    try { [Windows.Automation.AutomationProperties]::SetLiveSetting($script:GamesNote, 'Assertive') } catch {}
    [void]$bar.Children.Add($script:GamesNote)
    [void]$root.Children.Add($bar)
    $script:GamesList = [Windows.Controls.StackPanel]::new()
    [void]$root.Children.Add($script:GamesList)

    try { Import-OldGameList $script:GamesFileOld $script:GamesFile } catch { Write-Log "Mis juegos: $($_.Exception.Message)" 'WARN' }
    # without administrator the folder may simply not exist yet: that is not "untrusted", so the red note is only for admins
    if ($script:IsAdmin -and -not $script:SecureOk) { [void](Test-GamesStore) }
    Update-GamesList
    $root
}

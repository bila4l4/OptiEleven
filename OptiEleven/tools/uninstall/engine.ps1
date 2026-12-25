# Uninstaller engine: lists the installed programs, finds what each one leaves behind and removes it with a backup.
# No window code and no core functions (only GP.ClassScan, compiled by OptiEleven.ps1): tool.ps1 also runs this file's text in the background, and the tests load it alone.
# Levels: safe (proven by a path inside the program's folder), moderate (exact name match), advanced (similar name or publisher).

# The Windows folder from the API, not from $env:SystemRoot, which the environment of the process can change.
$WinDir = Split-Path -Parent ([Environment]::SystemDirectory)

function Get-NormName([string]$s) {
    if (-not $s) { return '' }
    $s = $s.ToLowerInvariant() -replace '\((x64|x86|64-bit|32-bit|user|machine)[^)]*\)|\b(x64|x86|64-bit|32-bit|64 bit|32 bit|version)\b', '' -replace '\bv?\d+(\.\d+)+\S*', ''
    $s -replace '[^\p{L}\p{Nd}]', ''
}
function Get-NormPath([string]$p) {
    $p = ([string]$p).Trim().Trim('"').Trim()
    if ($p -notmatch '^[A-Za-z]:[\\/]' -or $p -match '[*?<>|"]') { return '' }
    try { $f = [IO.Path]::GetFullPath($p) } catch { return '' }
    if ($f.Length -gt 3) { $f.TrimEnd('\') } else { $f }
}
# is $Path the folder $Base or something inside it
function Test-Inside([string]$Path, [string]$Base) {
    if (-not $Path -or -not $Base) { return $false }
    $Path.Equals($Base, 'OrdinalIgnoreCase') -or $Path.StartsWith($Base.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase)
}

# "C:\Program Files\App\un.exe" /S  ->  File and Args (also without quotes; MSI entries always become /x)
function Split-UninstallCommand([string]$Cmd) {
    $c = [Environment]::ExpandEnvironmentVariables(([string]$Cmd).Trim())
    if (-not $c) { return $null }
    if ($c -match '(?i)msiexec(\.exe)?"?\s.*?(\{[0-9A-F]{8}(-[0-9A-F]{4}){3}-[0-9A-F]{12}\})') {
        return @{ File = "$([Environment]::SystemDirectory)\msiexec.exe"; Args = "/x $($Matches[2])" }
    }
    if ($c -match '^"([^"]+)"\s*(.*)$') { return @{ File = $Matches[1]; Args = $Matches[2] } }
    if ($c -match '(?i)^(.+?\.(exe|com|bat|cmd))(?:\s+(.*))?$') { return @{ File = $Matches[1]; Args = [string]$Matches[3] } }
    $null
}
# The command that uninstalls without showing the program's own window, or nothing when it is not known for sure.
# Only known cases: what the program itself declares, Windows Installer, Inno Setup, NSIS, Squirrel, winget and a few with a
# documented switch (Chromium browsers, WinRAR, Visual Studio, Docker Desktop). An unknown uninstaller
# never gets a made-up switch: it could ignore it or do something else.
function Get-QuietCommand($App) {
    $msi = @{ File = "$([Environment]::SystemDirectory)\msiexec.exe"; Args = '' }
    if ($App.Msi) { $msi.Args = "/x $($App.KeyName) /qn /norestart"; return $msi }
    $c = Split-UninstallCommand $App.Uninstall
    if ($c -and $c.File -eq $msi.File) { $msi.Args = "$($c.Args) /qn /norestart"; return $msi }
    $inno = { param($x) $rest = ([string]$x.Args -replace '(?i)\s*/(VERY)?SILENT\b', '').Trim(); @{ File = $x.File; Args = "$rest /VERYSILENT /SUPPRESSMSGBOXES /NORESTART".Trim() } }
    # winget's portable apps; only per-user entries, which run without administrator rights (winget.exe is in a folder the user can write to)
    if ($App.Scope -eq 'user' -and $App.Uninstall -match '^winget uninstall --product-code ([\w.+-]+)$') {
        return @{ File = "$env:LOCALAPPDATA\Microsoft\WindowsApps\winget.exe"; Args = "uninstall --product-code $($Matches[1]) --silent --disable-interactivity --accept-source-agreements" }
    }
    $q = Split-UninstallCommand $App.Quiet
    if ($q -and $q.File -eq $msi.File) { $msi.Args = "$($q.Args) /qn /norestart"; return $msi }
    if ($q -and (Test-Path -LiteralPath $q.File)) { if ($q.Args -match '(?i)/SILENT\b' -and $q.File -match '(?i)\\unins\d+\.exe$') { return (& $inno $q) }; return $q }
    if (-not $c -or -not (Test-Path -LiteralPath $c.File) -or $c.File -notmatch '(?i)\.exe$') { return $null }
    if ($c.File -match '(?i)\\Update\.exe$' -and $c.Args -match '(?i)^--uninstall\b') { return @{ File = $c.File; Args = "$($c.Args) -s" } }
    if ($c.File -match '(?i)\\Application\\[\d.]+\\Installer\\setup\.exe$' -and $c.Args -match '--uninstall\b') { return @{ File = $c.File; Args = "$($c.Args) --force-uninstall" } }
    if ($App.Publisher -match '^win\.rar GmbH' -and $c.File -match '(?i)\\uninstall\.exe$') { return @{ File = $c.File; Args = '/S' } }
    if ($c.File -match '(?i)\\Microsoft Visual Studio\\Installer\\setup\.exe$' -and $c.Args -match '^uninstall --installPath') { return @{ File = $c.File; Args = "$($c.Args) --quiet --norestart" } }
    if ($c.File -match '(?i)\\Docker Desktop Installer\.exe$') { return @{ File = $c.File; Args = 'uninstall --quiet' } }
    $kind = ''
    try {   # the installer's name is written inside the .exe
        $fs = [IO.File]::OpenRead($c.File)
        try { $buf = New-Object byte[] ([int][math]::Min($fs.Length, 8MB)); $read = $fs.Read($buf, 0, $buf.Length) } finally { $fs.Dispose() }
        $txt = [Text.Encoding]::GetEncoding(28591).GetString($buf, 0, $read)
        if ($txt.Contains('Nullsoft.NSIS.exehead') -or $txt.Contains('Nullsoft Install System')) { $kind = 'nsis' }
        elseif ($txt.Contains('Inno Setup') -or $txt.Contains("I`0n`0n`0o`0 `0S`0e`0t`0u`0p")) { $kind = 'inno' }
    } catch { }
    switch ($kind) {
        'nsis' { return @{ File = $c.File; Args = "$($c.Args) /S".Trim() } }
        'inno' { if ((Split-Path $c.File -Leaf) -match '(?i)^unins\d+\.exe$') { return (& $inno $c) } }
    }
    $null
}
# path of the program in a command line (service, task, Run value)
function Get-CommandPath([string]$Cmd) {
    $c = [Environment]::ExpandEnvironmentVariables(([string]$Cmd).Trim()) -replace '^\\\?\?\\', '' -replace '^(?i)\\SystemRoot\\', "$WinDir\"
    if ($c -match '^"([^"]+)"') { return Get-NormPath $Matches[1] }
    if ($c -match '(?i)^(.+?\.(exe|dll|sys|com|bat|cmd|ocx))\b') { return Get-NormPath $Matches[1] }
    Get-NormPath $c
}

# InstallDate is always yyyyMMdd in the Gregorian calendar, whatever the user's culture (th-TH, ar-SA use others)
function ConvertFrom-InstallDate([string]$Date) {
    if ($Date -notmatch '\A\d{8}\z') { return $null }
    try { [datetime]::ParseExact($Date, 'yyyyMMdd', [Globalization.CultureInfo]::InvariantCulture) } catch { $null }
}
# where the user really keeps a known folder (Downloads and Saved Games can be moved to another drive or to OneDrive)
function Get-UserShellFolder([string]$Id) {
    try { [Environment]::ExpandEnvironmentVariables([string](Get-ItemProperty -LiteralPath 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders' -Name $Id -ErrorAction Stop).$Id) } catch { '' }
}
$DownloadsId = '{374DE290-123F-4565-9164-39C4925E467B}'; $SavedGamesId = '{4C5C32FF-BB9D-43B0-B5B4-2D72E54EAAA4}'

$UninstallRoots = @(
    @{ Key = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall'; Scope = 'machine' }
    @{ Key = 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall'; Scope = 'machine' }
    @{ Key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'; Scope = 'user' }
)
if ($script:OtherAccount) { $UninstallRoots = @($UninstallRoots | Where-Object { $_.Scope -ne 'user' }) }   # it would list the programs of another account
function Get-InstalledPrograms($Roots = $UninstallRoots) {
    foreach ($r in $Roots) {
        if (-not (Test-Path -LiteralPath $r.Key)) { continue }
        foreach ($k in Get-ChildItem -LiteralPath $r.Key -ErrorAction SilentlyContinue) {
            $name = [string]$k.GetValue('DisplayName')
            if (-not $name) { continue }
            $icon = Get-NormPath (([string]$k.GetValue('DisplayIcon')) -replace ',-?\d+$', '')
            $un = [string]$k.GetValue('UninstallString')
            $cmd = Split-UninstallCommand $un
            $loc = Get-NormPath ([Environment]::ExpandEnvironmentVariables([string]$k.GetValue('InstallLocation')))
            $dir = $loc
            if (-not $dir) {   # no InstallLocation: the folder of its icon or its uninstaller
                foreach ($f in $icon, $(if ($cmd) { Get-NormPath $cmd.File })) {
                    if (-not $f -or (Test-Inside $f $WinDir) -or $f -match '(?i)\\(Package Cache|InstallShield Installation Information|Temp)\\') { continue }
                    $dir = [IO.Path]::GetDirectoryName($f)
                    if ((Split-Path $dir -Leaf) -match '(?i)^(unins\w*|bin|_?uninst\w*)$') { $dir = [IO.Path]::GetDirectoryName($dir) }
                    break
                }
            }
            $date = [string]$k.GetValue('InstallDate')
            [pscustomobject]@{
                Name = $name.Trim(); Publisher = ([string]$k.GetValue('Publisher')).Trim(); Version = [string]$k.GetValue('DisplayVersion')
                Size = [double](1024 * [double]$(try { [uint32]$k.GetValue('EstimatedSize', 0) } catch { 0 }))
                Date = (ConvertFrom-InstallDate $date)
                Key = "$($r.Key)\$($k.PSChildName)"; KeyName = $k.PSChildName; Scope = $r.Scope
                Dir = $dir; Icon = $icon; Uninstall = $un; Quiet = [string]$k.GetValue('QuietUninstallString'); Msi = [bool]($k.GetValue('WindowsInstaller') -eq 1 -and $k.PSChildName -match '^\{[0-9A-Fa-f-]{36}\}$')
                Hidden = [bool]($k.GetValue('SystemComponent') -eq 1 -or $k.GetValue('ParentKeyName') -or $k.GetValue('ReleaseType') -match 'Update|Hotfix')
            }
        }
    }
}

# ---------- what can never be removed
$ProtectedFolders = $null
function Get-ProtectedFolders {
    if ($script:ProtectedFolders) { return $script:ProtectedFolders }
    $e = [Environment]
    $script:ProtectedFolders = @(@(
        $WinDir, $env:ProgramFiles, ${env:ProgramFiles(x86)}, $env:ProgramW6432, $env:CommonProgramFiles, ${env:CommonProgramFiles(x86)}, $env:ProgramData, $env:PUBLIC
        $env:USERPROFILE, (Split-Path $env:USERPROFILE), $env:APPDATA, $env:LOCALAPPDATA, "$env:USERPROFILE\AppData\LocalLow", "$env:LOCALAPPDATA\Programs", "$env:LOCALAPPDATA\Temp"
        "$env:LOCALAPPDATA\Packages", "$env:LOCALAPPDATA\Microsoft", "$env:APPDATA\Microsoft", "$env:USERPROFILE\AppData\LocalLow\Microsoft", "$env:ProgramData\Microsoft", "$env:ProgramData\Package Cache", "$env:ProgramData\Packages"
        "$env:ProgramFiles\WindowsApps", "$env:ProgramFiles\Windows Defender", "$env:ProgramFiles\Microsoft", "${env:ProgramFiles(x86)}\Microsoft", "${env:ProgramFiles(x86)}\Microsoft\Edge", "${env:ProgramFiles(x86)}\Microsoft\EdgeWebView"
        "$env:CommonProgramFiles\Microsoft Shared", "$env:CommonProgramFiles\System", "$env:CommonProgramFiles\Services", "${env:CommonProgramFiles(x86)}\Microsoft Shared", "${env:CommonProgramFiles(x86)}\System", "${env:CommonProgramFiles(x86)}\Services", "$env:ProgramFiles\dotnet", "$env:ProgramFiles\Internet Explorer", "$env:ProgramFiles\Windows NT", "$env:ProgramFiles\WindowsPowerShell", "$env:ProgramFiles\Reference Assemblies", "$env:ProgramFiles\MSBuild", "${env:ProgramFiles(x86)}\Google", "$env:ProgramFiles\Google", "$env:LOCALAPPDATA\Google", "$env:ProgramData\OptiEleven", "$env:LOCALAPPDATA\OptiEleven", "$env:USERPROFILE\OneDrive", $env:OneDrive, "$env:USERPROFILE\Downloads", "$env:USERPROFILE\Saved Games"
        (Get-UserShellFolder $DownloadsId), (Get-UserShellFolder $SavedGamesId)
        # Windows on ARM64: its own Program Files for native programs
        ${env:ProgramFiles(Arm)}, ${env:CommonProgramFiles(Arm)}, "$env:SystemDrive\Program Files (Arm)", "$env:SystemDrive\Program Files (Arm)\Common Files"
        foreach ($f in 'Desktop', 'MyDocuments', 'MyMusic', 'MyPictures', 'MyVideos', 'StartMenu', 'Programs', 'Startup', 'CommonStartMenu', 'CommonPrograms', 'CommonStartup', 'CommonDesktopDirectory', 'CommonDocuments') { $e::GetFolderPath($f) }
    ) | Where-Object { $_ } | ForEach-Object { Get-NormPath $_ } | Where-Object { $_ } | Select-Object -Unique)
    $script:ProtectedFolders
}
$SharedInside = @('Windows', 'Microsoft', 'WindowsApps', 'Packages', 'Package Cache', 'OptiEleven', 'OptiEleven.secure')
# folders whose whole content belongs to Windows or to the panel (only a .pf in Prefetch is allowed)
function Test-SystemOwned([string]$p) {
    foreach ($d in $WinDir, "$env:ProgramData\Microsoft", "$env:LOCALAPPDATA\Microsoft\Windows", "$env:APPDATA\Microsoft\Windows", "$env:ProgramFiles\WindowsApps", "$env:LOCALAPPDATA\Packages", "$env:ProgramData\OptiEleven", "$env:LOCALAPPDATA\OptiEleven",
        "$env:SystemDrive\`$Recycle.Bin", "$env:SystemDrive\System Volume Information", "$env:SystemDrive\Recovery", "$env:SystemDrive\Boot") {
        if (Test-Inside $p (Get-NormPath $d)) { return $true }
    }
    $false
}
# a junction or symlink anywhere in the path could send the operation to another folder
function Test-ReparsePath([string]$Path) {
    $p = $Path
    while ($p -and $p.Length -gt 3) {
        try { if ([IO.File]::GetAttributes($p) -band [IO.FileAttributes]::ReparsePoint) { return $true } } catch [IO.FileNotFoundException], [IO.DirectoryNotFoundException] { } catch { return $true }
        $p = [IO.Path]::GetDirectoryName($p)
    }
    $false
}
# can this file or folder be removed at all, whatever the match says
function Test-RemovablePath([string]$Path, [string[]]$OtherDirs = @()) {
    $p = Get-NormPath $Path
    if (-not $p -or $p.Length -le 3) { return $false }
    if ($p -match ('(?i)^' + [regex]::Escape("$WinDir\Prefetch\") + '[^\\]+\.pf$')) { return -not (Test-ReparsePath $p) }
    # shortcuts live in the Start menu, inside a system-owned folder
    $isLink = $p -match '(?i)\.lnk$'
    if (-not $isLink -and (Test-SystemOwned $p)) { return $false }
    if ($isLink -and (Test-Inside $p $WinDir)) { return $false }
    foreach ($f in Get-ProtectedFolders) { if (Test-Inside $f $p) { return $false } }          # it is, or contains, a protected folder
    foreach ($o in $OtherDirs) { if ($o -and (Test-Inside $o $p)) { return $false } }           # another program lives there
    -not (Test-ReparsePath $p)
}
function Test-RemovableKey([string]$Key) {
    if ($Key -match '[*?]' -or $Key -match '\\\\|\\\.\.?\\') { return $false }
    if ($Key -match '^(?i)(HKLM|HKCU):\\SOFTWARE\\(WOW6432Node\\)?Microsoft\\Windows\\CurrentVersion\\(Uninstall|App Paths)\\[^\\]+$') { return $true }
    if ($Key -match '^(?i)(HKLM|HKCU):\\SOFTWARE\\(WOW6432Node\\)?Classes\\(WOW6432Node\\)?CLSID\\\{[0-9A-F-]{36}\}$') { return $true }
    if ($Key -match '^(?i)(HKLM|HKCU):\\SOFTWARE\\Classes\\(Applications\\[^\\]+|[^\\.*{][^\\]*)$') {
        return $Key -notmatch '(?i)\\(CLSID|Interface|TypeLib|AppID|Applications|WOW6432Node|Directory|Drive|Folder|AllFilesystemObjects|Network|Installer|Local Settings|MIME|PROTOCOLS|SystemFileAssociations|Extensions|ActivatableClasses|AppX[^\\]*|Media Type|Unknown|[a-z0-9]{2,6}file|InternetShortcut|CompressedFolder|Paint\.Picture|PhotoViewer\.[^\\]*|WMP11\.[^\\]*|https?|ftp|mailto|tel|sms|file|ms-[^\\]*)$'
    }
    if ($Key -match '^(?i)HKLM:\\SYSTEM\\CurrentControlSet\\Services\\[^\\]+$') { return $true }
    # vendor keys: Software\X or Software\X\Y, never Windows' own
    if ($Key -match '^(?i)(HKLM|HKCU):\\SOFTWARE\\(WOW6432Node\\)?([^\\]+)(\\[^\\]+)?$') {
        return $Matches[3] -notmatch '^(?i)(Microsoft|Classes|Policies|WOW6432Node|Clients|RegisteredApplications|ODBC|OEM|Windows|Intel|AMD|NVIDIA Corporation|Realtek|Khronos|OpenSSH|AppDataLow|Partner|Setup|SyncIntegrationClients|OptiEleven)$' -or
               ($Matches[4] -and $Matches[3] -match '^(?i)(Intel|AMD|NVIDIA Corporation|Realtek)$')
    }
    $false
}
# an uninstaller that runs as administrator should live where only administrators can write
function Test-ProtectedLocation([string]$File) {
    $p = Get-NormPath $File
    if (-not $p) { return $false }
    foreach ($d in $env:ProgramFiles, ${env:ProgramFiles(x86)}, $env:ProgramW6432, ${env:ProgramFiles(Arm)}, $WinDir) {
        $n = Get-NormPath $d
        if ($n -and $n.Length -gt 3 -and (Test-Inside $p $n)) { return $true }
    }
    $false
}
# a .reg file of a copy may only write the key it was exported from, and what is under it; never delete a key
function Test-RegFileScope([string]$File, [string]$Key) {
    $root = $Key -replace '^HKLM:\\', 'HKEY_LOCAL_MACHINE\' -replace '^HKCU:\\', 'HKEY_CURRENT_USER\'
    if ($root -notmatch '^HKEY_(LOCAL_MACHINE|CURRENT_USER)\\[^\\]' -or $root -match '\\\\|\\$') { return $false }
    $n = 0
    foreach ($line in [IO.File]::ReadAllLines($File)) {
        if ($line -notmatch '^\s*\[') { continue }   # values and their continuation lines
        if ($line -notmatch '^\[(.+)\]\s*$') { return $false }
        $k = $Matches[1]
        if ($k.StartsWith('-')) { return $false }
        if (-not ($k.Equals($root, [StringComparison]::OrdinalIgnoreCase) -or $k.StartsWith("$root\", [StringComparison]::OrdinalIgnoreCase))) { return $false }
        $n++
    }
    $n -gt 0
}
function Test-RemovableItem($Item, [string[]]$OtherDirs = @()) {
    switch ($Item.Kind) {
        { $_ -in 'Folder', 'File' } { return Test-RemovablePath $Item.Path $OtherDirs }
        'RegKey'   { return Test-RemovableKey $Item.Path }
        'RegValue' { return $Item.Path -match '^(?i)(HKLM|HKCU):\\SOFTWARE\\(WOW6432Node\\)?Microsoft\\Windows\\CurrentVersion\\Run(Once)?$' -or
                            $Item.Path -eq 'HKLM:\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules' }
        'Service'  { return $Item.Path -match '^[^\\/*?]+$' -and $Item.Path -notmatch '^\.+$' }   # '..' would point at the Services key itself
        'Task'     { return $Item.Path -like '\*' -and $Item.Path -notlike '\Microsoft\*' }
    }
    $false
}

# ---------- what belongs to a program
# Read it BEFORE uninstalling too: afterwards the folder is gone and its .exe names are no longer known.
function Get-ProgramFacts($App, $All) {
    $norm = Get-NormName $App.Name; $pub = Get-NormName ($App.Publisher -replace '(?i)[,.]?\s*\b(inc|llc|ltd|gmbh|corp|corporation|co|s\.?a\.?|s\.?l\.?|ab|as|bv|limited|software|foundation)\b\.?', '')
    $names = @($norm)
    if ($pub.Length -ge 3 -and $norm.StartsWith($pub) -and $norm.Length - $pub.Length -ge 4) { $names += $norm.Substring($pub.Length) }
    if ($App.KeyName -notmatch '^\{') { $names += Get-NormName ($App.KeyName -replace '_is1$', '') }
    $others = @($All | Where-Object { $_.Key -ne $App.Key })
    # a word that names nothing in particular, or another installed program's name, is no proof
    $generic = 'microsoft|windows|common|commonfiles|google|intel|amd|nvidia|temp|cache|data|bin|update|updater|setup|install|installer|uninstall|driver|drivers|tools|games|game|launcher|client|server|java|python|adobe|apple|mozilla|programs|software|default|system|user|users|microsoftshared|crashdumps|logs'
    $otherNames = @($others | ForEach-Object { Get-NormName $_.Name })
    $names = @($names | Where-Object { $_.Length -ge 4 -and $_ -notmatch "^($generic)$" -and $otherNames -notcontains $_ } | Select-Object -Unique)
    $dir = $App.Dir
    $exes = @()
    if ($dir -and (Test-RemovablePath $dir) -and (Test-Path -LiteralPath $dir)) {
        $exes = @(Get-ChildItem -LiteralPath $dir -Filter *.exe -Recurse -Depth 3 -File -ErrorAction SilentlyContinue | Select-Object -First 200 | ForEach-Object Name)
    }
    [pscustomobject]@{
        Names = $names; Pub = $(if ($pub.Length -ge 4 -and $pub -notmatch "^($generic)$") { $pub } else { '' })
        PubAlone = -not @($others | Where-Object { $pub -and (Get-NormName $_.Publisher).StartsWith($pub) }).Count
        Quiet = (Get-QuietCommand $App); Dir = $dir; Exes = $exes; Others = @($others | ForEach-Object Dir | Where-Object { $_ } | Select-Object -Unique)
    }
}

# level of the program's own folder: only a folder that carries its name is certain
function Get-DirLevel($App, $F) {
    $leaf = Get-NormName (Split-Path $F.Dir -Leaf); $parent = Split-Path (Split-Path $F.Dir -Parent) -Leaf
    $named = $leaf.Length -ge 3 -and $leaf -eq (Get-NormName $App.Name)
    if (-not $named) { $named = @($F.Names | Where-Object { $leaf -and ($leaf.Contains($_) -or ($leaf.Length -ge 4 -and $_.Contains($leaf))) }).Count -gt 0 }
    if (-not $named -and $parent) { $pn = Get-NormName $parent; $named = $F.Names -contains $pn }
    $home_ = Get-NormPath $env:USERPROFILE
    foreach ($d in 'Desktop', 'MyDocuments', 'MyMusic', 'MyPictures', 'MyVideos') { if (Test-Inside $F.Dir (Get-NormPath ([Environment]::GetFolderPath($d)))) { return 'moderate' } }
    foreach ($d in "$home_\Downloads", (Get-UserShellFolder $DownloadsId), (Get-UserShellFolder $SavedGamesId)) { $d = Get-NormPath $d; if ($d -and (Test-Inside $F.Dir $d)) { return 'moderate' } }
    # any program can write its own user entry: it does not get to pick a folder outside the profile
    if ($App.Scope -eq 'user' -and -not (Test-Inside $F.Dir $home_)) { return 'moderate' }
    if ($named) { 'safe' } else { 'moderate' }
}

# adds up a folder without following links
function Get-FolderBytes([string]$Path) {
    $sum = [double]0; $q = [Collections.Generic.Stack[IO.DirectoryInfo]]::new(); $q.Push([IO.DirectoryInfo]$Path)
    while ($q.Count) {
        try { foreach ($i in $q.Pop().GetFileSystemInfos()) { if ($i -is [IO.FileInfo]) { $sum += $i.Length } elseif (-not ($i.Attributes -band [IO.FileAttributes]::ReparsePoint)) { $q.Push($i) } } } catch { }
    }
    $sum
}
function Find-Leftovers($App, $F, $Progress) {
    $found = [ordered]@{}
    $add = {
        param($Kind, $Path, $Level, $Why, $Name)
        $it = [pscustomobject]@{ Kind = $Kind; Path = $Path; Name = $Name; Level = $Level; Why = $Why; Size = [double]0 }
        $id = "$Kind|$Path|$Name".ToLowerInvariant()
        if (-not $found.Contains($id) -and (Test-RemovableItem $it $F.Others)) { $found[$id] = $it }
    }
    $step = { param($t) if ($Progress) { $Progress.Step = $t } }
    $dir = $F.Dir; $useDir = $dir -and (Test-RemovablePath $dir $F.Others)
    $dl = if ($useDir) { Get-DirLevel $App $F }
    $inDir = { param($p) $useDir -and $p -and (Test-Inside $p $dir) }
    $proof = if ($dl -eq 'safe') { 'safe' } else { 'moderate' }

    & $step 'files'
    if ($useDir -and (Test-Path -LiteralPath $dir)) { & $add 'Folder' $dir $dl 'dir' }
    if ($dl -eq 'safe') {
        Get-ChildItem -LiteralPath "$WinDir\Prefetch" -Filter *.pf -File -ErrorAction SilentlyContinue | Where-Object { $F.Exes -contains ($_.BaseName -replace '-[0-9A-F]+$', '') } |
            ForEach-Object { & $add 'File' $_.FullName $(if ($_.BaseName -match '^(?i)(setup|install|uninstall|unins\d*|update|updater|launcher|helper|crashpad_handler|python|node|java|javaw)\.exe-') { 'moderate' } else { 'safe' }) 'prefetch' }
    }
    # folders with its name where programs keep their data
    $roots = @($env:APPDATA, $env:LOCALAPPDATA, "$env:LOCALAPPDATA\Programs", "$env:USERPROFILE\AppData\LocalLow", $env:ProgramData, $env:ProgramFiles, ${env:ProgramFiles(x86)}, $env:CommonProgramFiles, ${env:CommonProgramFiles(x86)}, "$env:LOCALAPPDATA\Temp", "$env:LOCALAPPDATA\VirtualStore\Program Files (x86)") | Where-Object { $_ } | Select-Object -Unique
    foreach ($r in $roots) {
        foreach ($d in Get-ChildItem -LiteralPath $r -Directory -Force -ErrorAction SilentlyContinue) {
            if ($SharedInside -contains $d.Name) { continue }
            $n = Get-NormName $d.Name
            if (-not $n) { continue }
            if ($F.Names -contains $n) { & $add 'Folder' $d.FullName 'moderate' 'name'; continue }
            if ($F.Pub -and $n -eq $F.Pub) {
                foreach ($s in Get-ChildItem -LiteralPath $d.FullName -Directory -Force -ErrorAction SilentlyContinue) { if ($F.Names -contains (Get-NormName $s.Name)) { & $add 'Folder' $s.FullName 'moderate' 'name' } }
                if ($F.PubAlone) { & $add 'Folder' $d.FullName 'advanced' 'publisher' }
            }
            elseif (@($F.Names | Where-Object { $_.Length -ge 6 -and $n.Length -ge 6 -and ($n.StartsWith($_) -or ($_.StartsWith($n) -and $n.Length -ge 0.75 * $_.Length)) }).Count) { & $add 'Folder' $d.FullName 'advanced' 'similar' }
        }
    }

    & $step 'shortcuts'
    $sh = New-Object -ComObject WScript.Shell
    foreach ($m in 'Programs', 'CommonPrograms', 'Desktop', 'CommonDesktopDirectory', 'Startup', 'CommonStartup') {
        $mp = [Environment]::GetFolderPath($m); if (-not $mp) { continue }
        foreach ($l in Get-ChildItem -LiteralPath $mp -Filter *.lnk -Recurse -File -ErrorAction SilentlyContinue) {
            $tg = try { Get-NormPath $sh.CreateShortcut($l.FullName).TargetPath } catch { '' }
            if (& $inDir $tg) { & $add 'File' $l.FullName $proof 'shortcut' }
        }
    }
    $pin = "$env:APPDATA\Microsoft\Internet Explorer\Quick Launch"
    foreach ($l in Get-ChildItem -LiteralPath $pin -Filter *.lnk -Recurse -File -ErrorAction SilentlyContinue) {
        $tg = try { Get-NormPath $sh.CreateShortcut($l.FullName).TargetPath } catch { '' }
        if (& $inDir $tg) { & $add 'File' $l.FullName $proof 'shortcut' }
    }

    & $step 'services'
    foreach ($s in Get-ChildItem -LiteralPath 'HKLM:\SYSTEM\CurrentControlSet\Services' -ErrorAction SilentlyContinue) {
        $ip = $s.GetValue('ImagePath'); if (-not $ip) { continue }
        if (& $inDir (Get-CommandPath $ip)) { & $add 'Service' $s.PSChildName $(if ([int]$s.GetValue('Type', 16) -lt 16) { 'moderate' } else { $proof }) 'service' }
    }
    if ($useDir) {
        foreach ($t in Get-ScheduledTask -ErrorAction SilentlyContinue) {
            if (@($t.Actions | Where-Object { & $inDir (Get-CommandPath $_.Execute) }).Count) { & $add 'Task' "$($t.TaskPath)$($t.TaskName)" $proof 'task' }
        }
    }

    & $step 'registry'
    if (Test-Path -LiteralPath $App.Key) { & $add 'RegKey' $App.Key 'safe' 'entry' }
    foreach ($base in 'HKLM:\SOFTWARE', 'HKLM:\SOFTWARE\WOW6432Node', 'HKCU:\Software') {
        foreach ($rk in 'Run', 'RunOnce') {
            $k = Get-Item -LiteralPath "$base\Microsoft\Windows\CurrentVersion\$rk" -ErrorAction SilentlyContinue
            if ($k) { foreach ($v in $k.GetValueNames()) { if (& $inDir (Get-CommandPath ([string]$k.GetValue($v)))) { & $add 'RegValue' "$base\Microsoft\Windows\CurrentVersion\$rk" $proof 'run' $v } } }
        }
        foreach ($k in Get-ChildItem -LiteralPath "$base\Microsoft\Windows\CurrentVersion\App Paths" -ErrorAction SilentlyContinue) {
            if (& $inDir (Get-CommandPath ([string]$k.GetValue('')))) { & $add 'RegKey' "$base\Microsoft\Windows\CurrentVersion\App Paths\$($k.PSChildName)" $proof 'apppath' }
        }
        foreach ($k in Get-ChildItem -LiteralPath $base -ErrorAction SilentlyContinue) {
            $n = Get-NormName $k.PSChildName; if (-not $n) { continue }
            $full = "$base\$($k.PSChildName)"
            if ($F.Names -contains $n) { & $add 'RegKey' $full 'moderate' 'name' }
            elseif ($F.Pub -and $n.StartsWith($F.Pub)) {
                foreach ($s in $k.GetSubKeyNames()) { if ($F.Names -contains (Get-NormName $s)) { & $add 'RegKey' "$full\$s" 'moderate' 'name' } }
                if ($F.PubAlone) { & $add 'RegKey' $full 'advanced' 'publisher' }
            }
        }
    }
    if ($useDir) {
        $fw = 'HKLM:\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules'
        $k = Get-Item -LiteralPath $fw -ErrorAction SilentlyContinue
        if ($k) { foreach ($v in $k.GetValueNames()) { if ([string]$k.GetValue($v) -match '\|App=([^|]+)\|' -and (& $inDir (Get-CommandPath $Matches[1]))) { & $add 'RegValue' $fw $proof 'firewall' $v } } }
        # COM components, file types and web protocols that point at its folder (compiled, in OptiEleven.ps1: in PowerShell it takes minutes)
        foreach ($c in 'HKLM:\SOFTWARE\Classes', 'HKCU:\Software\Classes') {
            $hive = if ($c -like 'HKLM*') { [Microsoft.Win32.Registry]::LocalMachine } else { [Microsoft.Win32.Registry]::CurrentUser }
            foreach ($h in [GP.ClassScan]::Find($hive, 'SOFTWARE\Classes', $dir)) {
                $sub, $v = $h -split "`t", 2
                if (-not (& $inDir (Get-CommandPath $v))) { continue }
                if ($sub -like '*CLSID\*') { & $add 'RegKey' "$c\$sub" $proof 'com'; continue }
                # a type without the program's name may belong to Windows or to another program that it took over
                $gn = Get-NormName ($sub -replace '^(?i)Applications\\', ''); $own = @(@($F.Names) + @($F.Exes | ForEach-Object { Get-NormName ([IO.Path]::GetFileNameWithoutExtension($_)) }) | Where-Object { $_.Length -ge 4 -and $gn.StartsWith($_) }).Count
                & $add 'RegKey' "$c\$sub" $(if ($own) { $proof } else { 'moderate' }) 'filetype'
            }
        }
    }
    & $step 'sizes'
    # an item inside a folder that is also listed would be counted and moved twice
    $list = @($found.Values)
    $folders = @($list | Where-Object Kind -eq 'Folder')
    foreach ($it in $list) {
        if ($it.Kind -in 'Folder', 'File') {
            $outer = $folders | Where-Object { $_ -ne $it -and (Test-Inside $it.Path $_.Path) } | Select-Object -First 1
            # a certain item inside an uncertain folder stays on its own; the rest goes with the folder
            if ($outer -and $outer.Level -eq $it.Level) { continue }
            if ($it.Kind -eq 'Folder') { $it.Size = Get-FolderBytes $it.Path }
            else { $it.Size = [double](Get-Item -LiteralPath $it.Path -Force -ErrorAction SilentlyContinue).Length }
        }
        $it
    }
}

# ---------- removing, with a backup of everything
# Files go to <backup>\files (same drive: instant), registry keys to .reg files, tasks to XML, values to backup.json.
function ConvertTo-RegExe([string]$Key) { $Key -replace '^HKLM:\\', 'HKLM\' -replace '^HKCU:\\', 'HKCU\' }
# runs a Windows command without output; with 'Stop', PowerShell 5.1 takes anything written to stderr (reg import's "OK") as an error
function Invoke-Quiet([string]$Exe) { $ErrorActionPreference = 'Continue'; & "$([Environment]::SystemDirectory)\$Exe" @args *> $null }
function Export-RegKey([string]$Key, [string]$File) {
    Invoke-Quiet reg.exe export (ConvertTo-RegExe $Key) $File /y
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $File)) { throw "reg export: $Key" }
}
function Move-Any([string]$From, [string]$To) {
    if ([IO.Directory]::Exists($From)) {
        if ([IO.Path]::GetPathRoot($From) -eq [IO.Path]::GetPathRoot($To)) { [IO.Directory]::Move($From, $To) }
        else { Copy-ThenDelete $From $To }
    }
    else { [IO.File]::Move($From, $To) }   # Windows copies a file to another drive and deletes it only when the copy is whole
}
# another drive: copy everything first and only then delete the original.
# Once the copy is whole, a failed delete (a locked file) leaves the original half deleted: the error starts with "partial:"
# so the caller keeps the copy, which is then the only full one.
function Copy-ThenDelete([string]$From, [string]$To) {
    Invoke-Quiet robocopy.exe $From $To /E /COPY:DAT /XJ /R:0 /W:0 /NFL /NDL /NJH /NJS /NP
    if ($LASTEXITCODE -ge 8) { if ([IO.Directory]::Exists($To)) { [IO.Directory]::Delete($To, $true) }; throw "robocopy $LASTEXITCODE" }
    try { [IO.Directory]::Delete($From, $true) } catch { throw [IO.IOException]::new("partial: $($_.Exception.Message)", $_.Exception) }
}
# puts a half-deleted folder back together: copies only what is missing (never overwrites). A file of the copy is dropped
# only when the original now has the same file (same size and time, 2 s for FAT drives); one that differs (changed since,
# or made again by a reinstall, e.g. a fresh settings file) stays in the copy and the error keeps the entry, so the
# user's version is never lost. Links inside the copy are never entered.
# The folder in place is often one other users can write (C:\Games\X, a ProgramData folder): a junction they put there
# would send the copy, made as administrator, into another folder (robocopy writes through junctions on the destination).
# So it is copied here file by file, and each folder on both sides is checked for links right before it is used.
function Merge-Back([string]$From, [string]$To) {
    $From = $From.TrimEnd('\'); $To = $To.TrimEnd('\')
    $kept = 0
    $stack = [Collections.Generic.Stack[string]]::new(); $stack.Push('')
    while ($stack.Count) {
        $rel = $stack.Pop(); $src = $From + $rel; $dst = $To + $rel
        if ((Test-ReparsePath $src) -or (Test-ReparsePath $dst)) { $kept++; continue }
        if (-not [IO.Directory]::Exists($dst)) { [void][IO.Directory]::CreateDirectory($dst) }
        foreach ($e in [IO.DirectoryInfo]::new($src).GetFileSystemInfos()) {
            if ($e.Attributes -band [IO.FileAttributes]::ReparsePoint) { $kept++; continue }
            if ($e -is [IO.DirectoryInfo]) { $stack.Push("$rel\$($e.Name)"); continue }
            $t = [IO.FileInfo]::new("$dst\$($e.Name)")
            if (-not $t.Exists) {   # missing: copied (never over anything), keeping its time, then judged like the others
                if (Test-ReparsePath $dst) { $kept++; continue }
                try { [IO.File]::Copy($e.FullName, $t.FullName, $false); $t.Refresh() } catch { $kept++; continue }
            }
            if ($t.Exists -and -not ($t.Attributes -band [IO.FileAttributes]::ReparsePoint) -and $t.Length -eq $e.Length -and [Math]::Abs(($t.LastWriteTimeUtc - $e.LastWriteTimeUtc).TotalSeconds) -le 2) { [IO.File]::Delete($e.FullName) }
            else { $kept++ }
        }
    }
    if ($kept) { throw "exists: $To ($kept differ from the copy, which keeps them)" }
    [IO.Directory]::Delete($From, $true)
}
# backup folder names: date (always the Gregorian calendar), time and 6 random hex digits
function New-BackupName { (Get-Date).ToString('yyyyMMdd-HHmmss', [Globalization.CultureInfo]::InvariantCulture) + '-' + [guid]::NewGuid().ToString('N').Substring(0, 6) }
function Test-BackupName([string]$Name) { $Name -cmatch '\A\d{8}-\d{6}-[0-9a-f]{6}\z' }
# is there anything at all in this folder (a file or a subfolder)
function Test-FolderHasContent([string]$Path) {
    if (-not [IO.Directory]::Exists($Path)) { return $false }
    $e = [IO.Directory]::EnumerateFileSystemEntries($Path).GetEnumerator()
    try { $e.MoveNext() } finally { $e.Dispose() }
}

function Remove-Leftovers($App, $Items, $F, [string]$BackupRoot, $Progress) {
    $bk = Join-Path $BackupRoot (New-BackupName)
    New-Item -ItemType Directory -Path (Join-Path $bk 'files') -Force | Out-Null
    $done = [Collections.Generic.List[object]]::new(); $fail = [Collections.Generic.List[object]]::new()
    $manifest = Join-Path $bk 'backup.json'
    $save = { [IO.File]::WriteAllText($manifest, (@{ app = $App.Name; time = (Get-Date).ToString('s'); items = @($done) } | ConvertTo-Json -Depth 5), [Text.Encoding]::UTF8) }
    & $save
    # its own entry in the list goes last, and only if nothing failed: that way the program can still be picked again
    $order = @{ Task = 0; Service = 1; RegValue = 2; RegKey = 3; File = 4; Folder = 5 }
    $entry = @($Items | Where-Object { $_.Why -eq 'entry' })
    $todo = @($Items | Where-Object { $_.Why -ne 'entry' } | Sort-Object { $order[$_.Kind] }, { -$_.Path.Length }) + $entry
    # what is still running from those folders would keep them locked
    foreach ($d in @($Items | Where-Object Kind -eq 'Folder')) {
        Get-Process | Where-Object { $_.Id -ne $PID -and $_.Path -and (Test-Inside $_.Path $d.Path) } | Stop-Process -Force -ErrorAction SilentlyContinue
    }
    $n = 0
    foreach ($it in $todo) {
        $n++; if ($Progress) { $Progress.Index = $n; $Progress.Count = $todo.Count; $Progress.Current = $it.Path }
        if ($it.Why -eq 'entry' -and $fail.Count) { continue }
        $rec = @{ kind = $it.Kind; path = $it.Path; name = $it.Name; file = ''; size = $it.Size }
        try {
            if (-not (Test-RemovableItem $it $F.Others)) { throw 'protected' }   # checked again: things may have changed since the scan
            switch ($it.Kind) {
                { $_ -in 'Folder', 'File' } {
                    if (-not (Test-Path -LiteralPath $it.Path)) { break }
                    $rec.file = "files\$n"
                    $done.Add($rec); & $save   # noted before moving, so a crash in the middle can be undone
                    try { Move-Any $it.Path (Join-Path $bk $rec.file) }
                    catch {
                        # copied whole but the original is only partly deleted: the copy is now the only full one, so it stays noted
                        if ($_.Exception.Message -like 'partial:*') { $rec.partial = $true } else { [void]$done.Remove($rec) }
                        & $save; throw
                    }
                }
                'RegKey' {
                    if (-not (Test-Path -LiteralPath $it.Path)) { break }
                    $rec.file = "$n.reg"; Export-RegKey $it.Path (Join-Path $bk $rec.file)
                    $done.Add($rec); & $save
                    Remove-Item -LiteralPath $it.Path -Recurse -Force -ErrorAction Stop
                }
                'RegValue' {
                    $k = Get-Item -LiteralPath $it.Path -ErrorAction Stop
                    if ($k.GetValueNames() -notcontains $it.Name) { break }
                    $rec.value = [string]$k.GetValue($it.Name, '', 'DoNotExpandEnvironmentNames'); $rec.type = [string]$k.GetValueKind($it.Name)
                    if ($rec.type -notin 'String', 'ExpandString') { throw $rec.type }
                    $done.Add($rec); & $save
                    Remove-ItemProperty -LiteralPath $it.Path -Name $it.Name -Force -ErrorAction Stop
                }
                'Service' {
                    $key = "HKLM:\SYSTEM\CurrentControlSet\Services\$($it.Path)"
                    if (-not (Test-Path -LiteralPath $key)) { break }
                    $rec.file = "$n.reg"; Export-RegKey $key (Join-Path $bk $rec.file)
                    $done.Add($rec); & $save
                    Stop-Service -Name $it.Path -Force -ErrorAction SilentlyContinue
                    Invoke-Quiet sc.exe delete $it.Path
                    if ($LASTEXITCODE -ne 0) { throw "sc delete $LASTEXITCODE" }
                }
                'Task' {
                    $i = $it.Path.LastIndexOf('\'); $tp = $it.Path.Substring(0, $i + 1); $tn = $it.Path.Substring($i + 1)
                    $rec.file = "$n.xml"; [IO.File]::WriteAllText((Join-Path $bk $rec.file), (Export-ScheduledTask -TaskPath $tp -TaskName $tn -ErrorAction Stop), [Text.Encoding]::Unicode)
                    $done.Add($rec); & $save
                    Unregister-ScheduledTask -TaskPath $tp -TaskName $tn -Confirm:$false -ErrorAction Stop
                }
            }
        }
        catch { $fail.Add(@{ path = $it.Path; error = $_.Exception.Message }) }
    }
    & $save
    # the copy goes only when nothing was noted AND nothing was moved into files\ (a failed move may have left part of a folder there)
    if (-not $done.Count -and -not (Test-FolderHasContent (Join-Path $bk 'files'))) { [IO.Directory]::Delete($bk, $true); $bk = '' }
    $label = { param($r) if ($r.kind -eq 'RegValue') { "$($r.path)\$($r.name)" } else { $r.path } }
    [pscustomobject]@{
        Backup = $bk; Done = @($done | Where-Object { -not $_.partial }).Count; Failed = $fail.ToArray(); Bytes = [double]($done | ForEach-Object { $_.size } | Measure-Object -Sum).Sum
        DonePaths = @($done | Where-Object { -not $_.partial } | ForEach-Object { & $label $_ }); PartialPaths = @($done | Where-Object { $_.partial } | ForEach-Object { & $label $_ })
    }
}

function Get-LeftoverBackups([string]$BackupRoot) {
    foreach ($d in Get-ChildItem -LiteralPath $BackupRoot -Directory -ErrorAction SilentlyContinue | Sort-Object Name -Descending) {
        # only folders this engine made (same name pattern since 1.x), never a link
        if (-not (Test-BackupName $d.Name) -or ($d.Attributes -band [IO.FileAttributes]::ReparsePoint)) { continue }
        try {
            $j = [IO.File]::ReadAllText((Join-Path $d.FullName 'backup.json'), [Text.Encoding]::UTF8) | ConvertFrom-Json
            [pscustomobject]@{ Path = $d.FullName; App = [string]$j.app; Time = [datetime]$j.time; Items = @($j.items)
                               Size = [double](@($j.items) | ForEach-Object { $_.size } | Measure-Object -Sum).Sum }
        } catch { }
    }
}
# puts everything back; what cannot be put back stays in the copy. The copy is only data: each entry is checked with the same
# rules as removing (Test-RemovableItem), and a .reg file may only write its own key. $Notes (a list) gets 'reboot' when a
# service came back: Windows only loads it again after a restart.
function Restore-Leftovers([string]$Backup, $Notes = $null) {
    $file = Join-Path $Backup 'backup.json'
    $j = [IO.File]::ReadAllText($file, [Text.Encoding]::UTF8) | ConvertFrom-Json
    $left = [Collections.Generic.List[object]]::new(); $errs = [Collections.Generic.List[string]]::new()
    $items = @($j.items); [array]::Reverse($items)   # folders before the registry entries that point at them
    $fileOf = @{ Folder = '^files\\\d+$'; File = '^files\\\d+$'; RegKey = '^\d+\.reg$'; Service = '^\d+\.reg$'; Task = '^\d+\.xml$'; RegValue = '^$' }
    foreach ($r in $items) {
        try {
            $kind = [string]$r.kind
            if (-not $fileOf.ContainsKey($kind) -or [string]$r.file -notmatch $fileOf[$kind]) { throw "bad file $($r.file)" }
            if (-not (Test-RemovableItem ([pscustomobject]@{ Kind = $kind; Path = [string]$r.path; Name = [string]$r.name }))) { throw 'protected' }
            $src = if ($r.file) { Join-Path $Backup $r.file }
            switch ($r.kind) {
                { $_ -in 'Folder', 'File' } {
                    if (-not (Test-Path -LiteralPath $src)) { break }
                    if (-not (Test-RemovablePath $r.path)) { throw 'protected' }   # same rules as removing: no system folder, no junction in the way
                    if (Test-Path -LiteralPath $r.path) {
                        # a folder that could only be partly deleted (a locked file): put back what is missing, overwrite nothing
                        if ($r.partial -and [IO.Directory]::Exists($r.path) -and [IO.Directory]::Exists($src)) { Merge-Back $src $r.path; break }
                        throw "exists: $($r.path)"
                    }
                    $parent = [IO.Path]::GetDirectoryName($r.path)
                    if (-not [IO.Directory]::Exists($parent)) { [void][IO.Directory]::CreateDirectory($parent) }
                    Move-Any $src $r.path
                }
                { $_ -in 'RegKey', 'Service' } {
                    $key = if ($kind -eq 'Service') { "HKLM:\SYSTEM\CurrentControlSet\Services\$($r.path)" } else { [string]$r.path }
                    if (-not (Test-RegFileScope $src $key)) { throw "the .reg writes outside $key" }
                    Invoke-Quiet reg.exe import $src; if ($LASTEXITCODE -ne 0) { throw "reg import $($r.path)" }
                    if ($kind -eq 'Service' -and $null -ne $Notes) { [void]$Notes.Add('reboot') }
                }
                'RegValue' {
                    if ([string]$r.type -notin 'String', 'ExpandString' -or -not $r.name) { throw "type $($r.type)" }   # removing only ever saves these
                    if (-not (Test-Path -LiteralPath $r.path)) { New-Item -Path $r.path -Force | Out-Null }
                    New-ItemProperty -LiteralPath $r.path -Name $r.name -Value $r.value -PropertyType $r.type -Force -ErrorAction Stop | Out-Null
                }
                'Task' {
                    $i = $r.path.LastIndexOf('\')
                    Register-ScheduledTask -TaskPath $r.path.Substring(0, $i + 1) -TaskName $r.path.Substring($i + 1) -Xml ([IO.File]::ReadAllText($src)) -Force -ErrorAction Stop | Out-Null
                }
            }
        }
        catch { $left.Add($r); $errs.Add("$($r.path): $($_.Exception.Message)") }
    }
    if ($left.Count) { $j.items = $left.ToArray(); [IO.File]::WriteAllText($file, ($j | ConvertTo-Json -Depth 5), [Text.Encoding]::UTF8) }
    else { [IO.Directory]::Delete($Backup, $true) }
    $errs.ToArray()
}
# for good: deletes the copy, without following links
function Remove-LeftoverBackup([string]$Backup, [string]$BackupRoot) {
    $b = Get-NormPath $Backup; $r = Get-NormPath $BackupRoot
    if (-not $b -or -not $r -or [IO.Path]::GetDirectoryName($b) -ne $r) { throw 'outside the backup folder' }
    # the name goes into a cmd.exe line: only the engine's own pattern (no & ^ % "), and never a link
    if (-not (Test-BackupName ([IO.Path]::GetFileName($b)))) { throw 'not a backup folder' }
    foreach ($p in $b, $r) { if ([IO.File]::GetAttributes($p) -band [IO.FileAttributes]::ReparsePoint) { throw 'link' } }
    foreach ($f in [IO.Directory]::GetFiles($b, '*', 'TopDirectoryOnly')) { [IO.File]::SetAttributes($f, 'Normal') }
    Invoke-Quiet cmd.exe /c rd /s /q "$b"
    if ([IO.Directory]::Exists($b)) { throw 'in use' }
}

# runs the program's own uninstaller (without its window with -Quiet) and waits for it; returns its exit code. A per-user entry can be written by any program without permissions,
# so from an administrator panel it runs through a task WITHOUT administrator rights.
function Start-ProgramUninstaller($App, [bool]$Elevated, [bool]$Quiet, $Progress) {
    $c = if ($Quiet) { Get-QuietCommand $App } else { Split-UninstallCommand $App.Uninstall }
    if (-not $c -or -not (Test-Path -LiteralPath $c.File)) { throw 'no uninstaller' }
    if ($App.Scope -eq 'user' -and $Elevated) {
        $name = 'OptiEleven-Uninstall-' + [guid]::NewGuid().ToString('N')
        $arg = @{ Execute = "`"$($c.File)`"" }; if ($c.Args) { $arg.Argument = $c.Args }
        $pr = New-ScheduledTaskPrincipal -UserId ([Security.Principal.WindowsIdentity]::GetCurrent().Name) -LogonType Interactive -RunLevel Limited
        Register-ScheduledTask -TaskName $name -Action (New-ScheduledTaskAction @arg) -Principal $pr -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries) -Force -ErrorAction Stop | Out-Null
        try {
            Start-ScheduledTask -TaskName $name
            $t0 = [DateTime]::Now
            # 0x41301 = running, 0x41303 = not run yet: a task that never starts (Task Scheduler off) is waited for a minute, then
            # its 0x41303 is returned as is, and the window says it could not be started (not an exit code of the uninstaller)
            do {
                if ($Progress -and $Progress.Stop) { return -1 }
                Start-Sleep -Milliseconds 700
                $t = Get-ScheduledTask -TaskName $name
                $res = [uint32]($t | Get-ScheduledTaskInfo).LastTaskResult
                $run = [string]$t.State -in 'Running', 'Queued' -or $res -eq 0x41301
            } while ($run -or ($res -eq 0x41303 -and ([DateTime]::Now - $t0).TotalSeconds -lt 60))
            $code = [int64]$res
        }
        finally { Unregister-ScheduledTask -TaskName $name -Confirm:$false -ErrorAction SilentlyContinue }
        return $code
    }
    $p = @{ FilePath = $c.File; PassThru = $true }; if ($c.Args) { $p.ArgumentList = $c.Args }
    $proc = Start-Process @p
    $null = $proc.Handle   # PowerShell 5.1 keeps the exit code only if the handle is read while the process is still running
    $exe = [IO.Path]::GetFileNameWithoutExtension($c.File)
    # many uninstallers copy themselves to a temp folder and close the first process: wait for its children too
    $ids = [Collections.Generic.HashSet[int]]::new(); [void]$ids.Add($proc.Id)
    do {
        if ($Progress -and $Progress.Stop) { return -1 }
        Start-Sleep -Milliseconds 700
        $all = @(); try { $all = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId -ErrorAction Stop) } catch { }
        if ($all.Count) {
            foreach ($x in $all) { if ($ids.Contains([int]$x.ParentProcessId) -and $x.ProcessId -ne $PID) { [void]$ids.Add([int]$x.ProcessId) } }
            $alive = @($all | Where-Object { $ids.Contains([int]$_.ProcessId) }).Count
        }
        else {
            # WMI is not answering: an empty list never means "finished". Wait for the process itself and for anything with its
            # name (msiexec always runs as a service, so for it only the process counts)
            $alive = try { -not $proc.HasExited } catch { $false }
            if (-not $alive -and $exe -ne 'msiexec') { $alive = @(Get-Process -Name $exe -ErrorAction SilentlyContinue | Where-Object { $_.Id -ne $PID }).Count -gt 0 }
        }
    } while ($alive)
    try { $proc.ExitCode } catch { 0 }
}

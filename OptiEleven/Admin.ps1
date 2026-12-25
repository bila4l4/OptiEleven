# One administrator permission instead of one for every click. Only functions; it needs Update.ps1 and Desktop.ps1 loaded before.
#
# OptiEleven-Setup.exe puts the app in Program Files\OptiEleven\app and makes a task in Task Scheduler for this user (Setup.ps1). From then
# on OptiEleven.exe and the icon next to the clock start that task, and Windows opens the panel as administrator without asking again.
# A copy in the user's folder (%LOCALAPPDATA%\OptiEleven\app: the PowerShell line, or who said no to the installer) does the same the first
# time it opens elevated, but it only says which version: the files are downloaded again and checked, never taken from that folder.
#
# Why Program Files: what a task like this opens must be out of reach of the other programs of the user, or any of them could change it
# and become administrator without a question. That is also why the task only starts OptiEleven-Admin.exe of that folder (launcher\admin.c),
# which opens OptiEleven.exe with none of the environment variables of the user, why Launcher.cs lets few arguments through, and why there is
# no task for someone who told Windows to always ask.

function Get-OEUserCopy { Join-Path $script:OEDataDir 'app' }

# "Always notify" in the User Account Control settings: that user wants to be asked every time
function Test-OEAlwaysAsk([string]$Key = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System') {
    try { (Get-ItemProperty -LiteralPath $Key -Name ConsentPromptBehaviorAdmin -ErrorAction Stop).ConsentPromptBehaviorAdmin -eq 2 } catch { $false }
}

# ---------- the task: \OptiEleven\Panel <SID>. Everyone has their own, and only they (and the administrators) can start it
function Get-OETaskName { "Panel $([Security.Principal.WindowsIdentity]::GetCurrent().User.Value)" }
function Get-OETask {
    try { $s = New-Object -ComObject Schedule.Service; $s.Connect(); $s.GetFolder('\OptiEleven').GetTask((Get-OETaskName)) } catch { $null }
}
$script:OETaskArgs = '-FromTask $(Arg0)'
# Does this task start what it should, and nothing else? Those of 2.7 and 2.8 don't: they start OptiEleven.exe itself
function Test-OETaskAction($Task, [string]$AppDir = (Get-OEInstalledApp)) {
    $exe = Join-Path $AppDir 'OptiEleven-Admin.exe'
    try {
        $a = $Task.Definition.Actions
        if (-not (Test-Path -LiteralPath $exe) -or $a.Count -ne 1) { return $false }
        $x = $a.Item(1); [bool]($x.Type -eq 0 -and $x.Path -eq $exe -and $x.Arguments -eq $script:OETaskArgs)
    }
    catch { $false }
}
# The tasks of all the users that start something else go. Each user gets the right one the next time they open it as administrator
function Remove-OEWrongTasks([string]$AppDir = (Get-OEInstalledApp)) {
    try { $s = New-Object -ComObject Schedule.Service; $s.Connect(); $f = $s.GetFolder('\OptiEleven') } catch { return }
    foreach ($t in @($f.GetTasks(1))) { if (-not (Test-OETaskAction $t $AppDir)) { Write-OELog "task removed, it did not start OptiEleven-Admin.exe: $($t.Name)"; $f.DeleteTask($t.Name, 0) } }
}
# Leaves the task of this user as it has to be. Each start checks it, so turning the question off in Windows or in the settings of the panel is
# enough. A copy without OptiEleven-Admin.exe (a build without MSVC, or the antivirus took it) has no task, and Windows asks
function Sync-OETask([string]$AppDir = (Get-OEInstalledApp)) {
    Remove-OEWrongTasks $AppDir
    if (Test-OEAlwaysAsk) { Unregister-OETask }
    elseif (-not (Test-OEAsk) -and -not (Get-OETask) -and (Test-Path -LiteralPath (Join-Path $AppDir 'OptiEleven-Admin.exe'))) { Register-OETask $AppDir }
}
function Register-OETask([string]$AppDir = (Get-OEInstalledApp)) {
    $exe = Join-Path $AppDir 'OptiEleven-Admin.exe'
    if (-not (Test-Path -LiteralPath $exe)) { throw "$exe is missing" }
    $sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    $acl = "O:BAG:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;0x1200a9;;;$sid)"   # the user reads it and starts it, and can't change it
    $s = New-Object -ComObject Schedule.Service; $s.Connect()
    $d = $s.NewTask(0)
    $d.RegistrationInfo.Description = 'Opens OptiEleven as administrator without asking every time. OptiEleven makes it; it can be turned off in its settings.'
    $d.Principal.UserId = $sid; $d.Principal.LogonType = 3; $d.Principal.RunLevel = 1   # in the user's session, with the highest rights
    $c = $d.Settings
    $c.AllowDemandStart = $true; $c.DisallowStartIfOnBatteries = $false; $c.StopIfGoingOnBatteries = $false
    $c.ExecutionTimeLimit = 'PT0S'; $c.MultipleInstances = 0   # a Boost while the panel is open
    $c.Priority = 5   # the usual one of a program; tasks get a lower one
    $a = $d.Actions.Create(0)
    $a.Path = $exe; $a.Arguments = $script:OETaskArgs; $a.WorkingDirectory = [Environment]::SystemDirectory
    try { $f = $s.GetFolder('\OptiEleven') } catch { $f = $s.GetFolder('\').CreateFolder('OptiEleven', 'O:BAG:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;0x1200a9;;;AU)') }
    [void]$f.RegisterTaskDefinition((Get-OETaskName), $d, 6, $null, $null, 3, $acl)
}
function Unregister-OETask([switch]$All) {
    try { $s = New-Object -ComObject Schedule.Service; $s.Connect(); $f = $s.GetFolder('\OptiEleven') } catch { return }
    foreach ($n in $(if ($All) { @($f.GetTasks(1)) | ForEach-Object { $_.Name } } else { Get-OETaskName })) { try { $f.DeleteTask($n, 0) } catch {} }
    try { if (-not @($f.GetTasks(1)).Count) { $s.GetFolder('\').DeleteFolder('OptiEleven', 0) } } catch {}
}

# "Open without asking every time" in the settings of the panel. Kept where only administrators write: another program must not turn it on again
$script:OEAskKey = 'HKLM:\SOFTWARE\OptiEleven'
function Get-OEAskName { "Ask $([Security.Principal.WindowsIdentity]::GetCurrent().User.Value)" }
function Test-OEAsk { $null -ne (Get-ItemProperty -LiteralPath $script:OEAskKey -Name (Get-OEAskName) -ErrorAction SilentlyContinue) }
function Set-OEAsk([bool]$Ask) {
    if ($Ask) {
        if (-not (Test-Path -LiteralPath $script:OEAskKey)) { New-Item -Path $script:OEAskKey -Force | Out-Null }
        Set-ItemProperty -LiteralPath $script:OEAskKey -Name (Get-OEAskName) -Value 1 -Type DWord
        Unregister-OETask
    }
    else { Remove-ItemProperty -LiteralPath $script:OEAskKey -Name (Get-OEAskName) -ErrorAction SilentlyContinue; Register-OETask }
}

# ---------- the copy in Program Files

# Only administrators write in it: not even this user, whose other programs have the same rights. OW is the owner of a file, who
# could otherwise change its permissions.
function Protect-OEInstallDir([string]$Dir) {
    [void][IO.Directory]::CreateDirectory($Dir)
    if ((Get-Item -LiteralPath $Dir -Force).LinkType) { throw "$Dir is a link to another place" }
    $acl = New-Object Security.AccessControl.DirectorySecurity
    $acl.SetSecurityDescriptorSddlForm('O:BAG:BAD:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)')
    [IO.Directory]::SetAccessControl($Dir, $acl)
}

# Puts the unpacked release $From in $To: a new folder, or in place of an older one as an automatic update does. $From has to be beside it, where
# only administrators write: what is in a folder of the user may have been changed by any of their programs, and would stay here as administrator.
# Returns 'installed', 'newer' (the copy there is newer: it stays) or 'open' (it is being used: another day). Throws if it can't.
function Install-OEProtected([string]$From, [string]$To = (Get-OEInstalledApp)) {
    $p = Get-OEPaths $To
    $From = [IO.Path]::GetFullPath($From).TrimEnd('\')
    if (-not $From.StartsWith("$($p.Parent)\", [StringComparison]::OrdinalIgnoreCase)) { throw "$From is not in $($p.Parent)" }
    $v = Get-OEVersionAt $From; $there = Get-OEVersionAt $p.App
    if ($there -and (-not $v -or (Test-OENewer $there $v))) { return 'newer' }   # nor a test build, with no version, over a release
    if ((Test-OEMutex $p.App 'panel') -or (Test-OEMutex $p.App 'helper')) { return 'open' }
    Protect-OEInstallDir $p.Parent
    if ($From -ne $p.Next) {
        if (-not (Remove-OEOwnDir $p.Next)) { throw "can't replace $($p.Next)" }
        if (-not (Rename-OEDir $From $p.Next 8)) { throw "can't write in $($p.Parent)" }
    }
    $list = Test-Path -LiteralPath (Join-Path $p.App 'files.txt')
    if ($v -and $there -and $list) {
        $r = Invoke-OESwap $p.App 8 -Any
        if ($r -eq 'swapped') { return 'installed' }
        if ($r -in 'locked', 'busy') { return 'open' }
        throw "the new version could not go in ($r)"
    }
    if (Test-Path -LiteralPath $p.App) {
        # damaged, or what an uninstall left there because it is the user's: the whole folder is replaced
        if ($list) { Copy-OEExtras $p.App $p.Next }
        [void](Stop-OETray $p.App)
        $old = "$($p.App).old-$([guid]::NewGuid().ToString('N'))"
        if (-not (Rename-OEDir $p.App $old 8)) { return 'open' }
        if (-not (Rename-OEDir $p.Next $p.App 8)) { [void](Rename-OEDir $old $p.App 8); throw "can't write in $($p.Parent)" }
        [void](Remove-OEOwnDir $old)   # it stays if there are only files of the user in it
        return 'installed'
    }
    if (-not (Rename-OEDir $p.Next $p.App 8)) { throw "can't write in $($p.Parent)" }
    'installed'
}

# The release $Version, from GitHub and checked like an update (Save-OEUpdate), in $To
function Install-OERelease([string]$Version, [string]$To = (Get-OEInstalledApp)) {
    if (-not $Version) { throw 'this copy has no version' }
    $p = Get-OEPaths $To; $there = Get-OEVersionAt $To
    if ($there -and -not (Test-OENewer $Version $there)) { return 'newer' }
    if ((Test-OEMutex $p.App 'panel') -or (Test-OEMutex $p.App 'helper')) { return 'open' }   # before the download, which would be for nothing
    Protect-OEInstallDir $p.Parent
    [void](Save-OEUpdate (Get-OEReleaseInfo $Version) $To)
    Install-OEProtected $p.Next $To
}

# Takes away the copy in the user's folder. It is only deleted: nothing in it is ever used from here. If there are files of the user in it, or that
# can't be known, it stays as it is: as administrator they could be a tool or a tweak put there by another program, so they don't go to Program Files.
# Nor does a newer version go. The settings, beside it, stay.
function Remove-OEUserCopy([string]$App = (Get-OEInstalledApp)) {
    $old = Get-OEUserCopy; $o = Get-OEPaths $old
    if ((Test-OEMutex $old 'panel') -or (Test-OEMutex $old 'helper') -or -not (Stop-OETray $old)) { return }
    $dirs = @($o.Next, $o.Prev, $o.Failed, (Join-Path $o.Parent 'next'), (Join-Path $o.Parent 'app.old'))
    if (Test-Path -LiteralPath $o.App) {
        $x = Get-OEExtras $o.App
        if ($null -eq $x -or $x.Count -or (Test-OENewer (Get-OEVersionAt $o.App) (Get-OEVersionAt $App))) { Write-OELog "$($o.App) stays: it has files of the user, or a newer version" }
        else { $dirs += $o.App }
    }
    foreach ($d in $dirs) { [void](Remove-OEOwnDir $d) }
    if (-not (Test-Path -LiteralPath $o.App)) { foreach ($f in 'version.txt', 'Uninstall.exe') { try { [IO.File]::Delete((Join-Path $o.Parent $f)) } catch {} } }
}

# The shortcuts that opened the old copy open the new one: the Start menu, the desktop, the taskbar and the start with Windows
function Move-OELinks([string]$From, [string]$To, [string[]]$Folders = @(@('Programs', 'Startup', 'DesktopDirectory' | ForEach-Object { [Environment]::GetFolderPath($_) }) +
            (Join-Path ([Environment]::GetFolderPath('ApplicationData')) 'Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar'))) {
    foreach ($l in @($Folders | Where-Object { $_ -and (Test-Path -LiteralPath $_) } | ForEach-Object { Get-ChildItem -LiteralPath $_ -Filter '*.lnk' -Recurse -File -ErrorAction SilentlyContinue })) {
        try {
            $t = [GP.Link]::Target($l.FullName)
            if (-not "$t".StartsWith("$From\", [StringComparison]::OrdinalIgnoreCase)) { continue }
            $new = Join-Path $To $t.Substring($From.Length + 1)
            if (-not (Test-Path -LiteralPath $new)) { continue }
            $tray = (Split-Path -Leaf $new) -eq 'OptiEleven-Tray.exe'
            [GP.Link]::Save($l.FullName, $new, $(if ($tray) { 'OptiEleven Boost' } else { 'OptiEleven' }), $(if ($tray) { $null } else { 'OptiEleven.Panel' }))
        }
        catch { Write-OELog "shortcut left as it was: $($l.FullName): $($_.Exception.Message)" }
    }
}

# Where Windows looks for what is typed in Win+R ("optieleven"): next to the entry of Settings > Apps, or inside it when that one is of a test
function Get-OEAppPathKey([string]$Key) { "$($Key -replace '\\Uninstall\\OptiEleven$', '')\App Paths\OptiEleven.exe" }

# The entry in Settings > Apps, and Win+R. $Exe is what takes OptiEleven out
function Register-OEInstalled([string]$AppDir, [string]$Exe = (Join-Path $AppDir 'OptiEleven.exe'), [string]$Key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\OptiEleven') {
    # the day it was installed stays: without it Windows shows the last time this was written, which is every start
    $day = "$((Get-ItemProperty -LiteralPath $Key -Name InstallDate -ErrorAction SilentlyContinue).InstallDate)"; if ($day -notmatch '^\d{8}$') { $day = [DateTime]::Now.ToString('yyyyMMdd', [Globalization.CultureInfo]::InvariantCulture) }
    New-Item -Path $Key -Force | Out-Null
    $kb = [int]((Get-ChildItem -LiteralPath $AppDir -Recurse -File -Force | Measure-Object Length -Sum).Sum / 1KB)
    $text = @{ DisplayName = 'OptiEleven'; DisplayVersion = "$(Get-OEVersionAt $AppDir)".TrimStart('v'); Publisher = 'OptiEleven'; URLInfoAbout = 'https://optieleven.app'; HelpLink = 'https://github.com/bila4l4/OptiEleven/issues'; InstallDate = $day
        DisplayIcon = (Join-Path $AppDir 'OptiEleven.exe'); InstallLocation = $AppDir; UninstallString = "`"$exe`" -Uninstall"; QuietUninstallString = "`"$exe`" -Uninstall -Quiet" }
    foreach ($n in $text.Keys) { Set-ItemProperty -LiteralPath $Key -Name $n -Value $text[$n] }
    foreach ($n in @(@('NoModify', 1), @('NoRepair', 1), @('EstimatedSize', $kb))) { Set-ItemProperty -LiteralPath $Key -Name $n[0] -Value $n[1] -Type DWord }
    $run = Get-OEAppPathKey $Key; New-Item -Path $run -Force -Value (Join-Path $AppDir 'OptiEleven.exe') | Out-Null; Set-ItemProperty -LiteralPath $run -Name Path -Value $AppDir
}

# What the panel calls once its window is open. Returns the folder to use from now on: Program Files if this version is there.
# A zip that the user opened from a folder of theirs stays where it is, and asks for permission as always.
function Invoke-OEOnePermission([string]$AppDir) {
    $to = Get-OEInstalledApp; $here = (Get-OEPaths $AppDir).App
    if (-not (Test-OEAdmin) -or -not (Test-OEOwnDesktop)) { return $here }   # with the password of another account, Windows has to ask
    if ($here -eq $to) { Remove-OEUserCopy $to }   # the copy it came from is no longer needed
    elseif ($here -ne (Get-OEUserCopy)) { return $here }
    else {
        $r = Install-OERelease (Get-OEVersionAt $here) $to
        if ($r -eq 'open') { return $here }
        Move-OELinks $here $to
        [void](Stop-OETray $here)
        Write-OELog "$here -> $to ($r)"
    }
    Sync-OETask $to
    Register-OEInstalled $to
    $to
}

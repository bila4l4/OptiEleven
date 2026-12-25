# One administrator permission instead of one for every click. Only functions; it needs Update.ps1 and Desktop.ps1 loaded before.
#
# The first time an elevated panel opens from the user's folder (%LOCALAPPDATA%\OptiEleven\app), it puts a copy in
# Program Files\OptiEleven\app and makes a task in Task Scheduler for this user. From then on OptiEleven.exe and the icon next to
# the clock start that task, and Windows opens the panel as administrator without asking again.
#
# Why Program Files: what a task like this opens must be out of reach of the other programs of the user, or any of them could change it
# and become administrator without a question. That is also why the task only opens OptiEleven.exe of that folder with the few
# arguments that Launcher.cs lets through, and why there is no task for someone who told Windows to always ask.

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
function Register-OETask([string]$AppDir = (Get-OEInstalledApp)) {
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
    $a.Path = Join-Path $AppDir 'OptiEleven.exe'; $a.Arguments = '-FromTask $(Arg0)'; $a.WorkingDirectory = [Environment]::SystemDirectory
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

# ---------- one panel: opened again, the page goes to the one that is open. The page is in the folder that only administrators write, and
# the open panel deletes it when it reads it: another program that holds an event of this name can't keep the panel from opening
$script:OEPageFile = Join-Path ([Environment]::GetFolderPath('CommonApplicationData')) 'OptiEleven.secure\page.txt'
function New-OEPageEvent([string]$AppDir) { try { New-Object Threading.EventWaitHandle $false, 'AutoReset', (Get-OEMutexName $AppDir 'page') } catch { $null } }
function Send-OEPage([string]$AppDir, [string]$Page, [int]$WaitMs = 2000) {
    if ($Page -notmatch '\A[A-Za-z0-9_-]{1,40}\z') { return $false }
    try { $ev = [Threading.EventWaitHandle]::OpenExisting((Get-OEMutexName $AppDir 'page')) } catch { return $false }
    try {
        [IO.File]::WriteAllText($script:OEPageFile, $Page); [void]$ev.Set()
        for ($i = 0; $i -lt $WaitMs; $i += 50) { Start-Sleep -Milliseconds 50; if (-not [IO.File]::Exists($script:OEPageFile)) { return $true } }
        [IO.File]::Delete($script:OEPageFile)
    }
    catch {}
    finally { $ev.Dispose() }
    $false
}
function Receive-OEPage {
    try { $p = [IO.File]::ReadAllText($script:OEPageFile); [IO.File]::Delete($script:OEPageFile); if ($p -match '\A[A-Za-z0-9_-]{1,40}\z') { return $p } } catch {}
    ''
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

# Puts this version ($From) in $To: a new folder, or in place of an older one as an automatic update does. File by file and never
# moving the folder, because what is moved keeps the permissions it had.
# Returns 'installed', 'newer' (the copy there is newer: it stays) or 'open' (it is being used: another day). Throws if it can't.
function Install-OEProtected([string]$From, [string]$To = (Get-OEInstalledApp)) {
    $p = Get-OEPaths $To
    $v = Get-OEVersionAt $From
    if (-not $v) { throw 'this copy has no version' }
    if ((Test-OEMutex $p.App 'panel') -or (Test-OEMutex $p.App 'helper')) { return 'open' }
    if (Test-OENewer (Get-OEVersionAt $p.App) $v) { return 'newer' }
    $extra = Get-OEExtras $From
    if ($null -eq $extra) { throw 'this folder has links or many other files in it' }
    Protect-OEInstallDir $p.Parent
    if (-not (Remove-OEOwnDir $p.Next)) { throw "can't replace $($p.Next)" }
    foreach ($rel in @([IO.File]::ReadAllLines((Join-Path $From 'files.txt'), [Text.Encoding]::UTF8)) + 'version.txt' + @($extra) | Select-Object -Unique) {
        if (-not $rel -or $rel -match '(^|[\\/])\.\.([\\/]|$)|:|^[\\/]') { continue }   # only inside the folder
        $src = Join-Path $From $rel; $dst = Join-Path $p.Next $rel
        if (-not [IO.File]::Exists($src)) { continue }
        [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($dst))
        [IO.File]::Copy($src, $dst, $true)
    }
    if (-not (Test-Path -LiteralPath $p.App)) {
        if (-not (Rename-OEDir $p.Next $p.App 8)) { throw "can't write in $($p.Parent)" }
        return 'installed'
    }
    $r = Invoke-OESwap $p.App 8 -Any
    if ($r -eq 'swapped') { return 'installed' }
    if ($r -in 'locked', 'busy') { return 'open' }
    throw "the new version could not go in ($r)"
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

# The entry in Settings > Apps. $Exe is what takes OptiEleven out
function Register-OEInstalled([string]$AppDir, [string]$Exe = (Join-Path $AppDir 'OptiEleven.exe'), [string]$Key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\OptiEleven') {
    New-Item -Path $Key -Force | Out-Null
    $kb = [int]((Get-ChildItem -LiteralPath $AppDir -Recurse -File -Force | Measure-Object Length -Sum).Sum / 1KB)
    $text = @{ DisplayName = 'OptiEleven'; DisplayVersion = "$(Get-OEVersionAt $AppDir)".TrimStart('v'); Publisher = 'OptiEleven'; URLInfoAbout = 'https://optieleven.app'
        DisplayIcon = (Join-Path $AppDir 'OptiEleven.exe'); InstallLocation = $AppDir; UninstallString = "`"$exe`" -Uninstall"; QuietUninstallString = "`"$exe`" -Uninstall -Quiet" }
    foreach ($n in $text.Keys) { Set-ItemProperty -LiteralPath $Key -Name $n -Value $text[$n] }
    foreach ($n in @(@('NoModify', 1), @('NoRepair', 1), @('EstimatedSize', $kb))) { Set-ItemProperty -LiteralPath $Key -Name $n[0] -Value $n[1] -Type DWord }
}

# What the panel calls once its window is open. Returns the folder to use from now on: Program Files if this version is there.
# A zip that the user opened from a folder of theirs stays where it is, and asks for permission as always.
function Invoke-OEOnePermission([string]$AppDir) {
    $to = Get-OEInstalledApp; $here = (Get-OEPaths $AppDir).App
    if (-not (Test-OEAdmin) -or -not (Test-OEOwnDesktop)) { return $here }   # with the password of another account, Windows has to ask
    if ($here -eq $to) {
        # the copy it came from is no longer needed. It is only deleted: nothing in it is ever used from here
        $old = Get-OEUserCopy; $o = Get-OEPaths $old
        if (-not (Test-OEMutex $old 'panel') -and -not (Test-OEMutex $old 'helper') -and (Stop-OETray $old)) {
            foreach ($d in $o.App, $o.Next, $o.Prev, $o.Failed, (Join-Path $o.Parent 'next'), (Join-Path $o.Parent 'app.old')) { [void](Remove-OEOwnDir $d) }
            if (-not (Test-Path -LiteralPath $o.App)) { foreach ($f in 'version.txt', 'Uninstall.exe') { try { [IO.File]::Delete((Join-Path $o.Parent $f)) } catch {} } }
        }
    }
    elseif ($here -ne (Get-OEUserCopy)) { return $here }
    else {
        $r = Install-OEProtected $here $to
        if ($r -eq 'open') { return $here }
        Move-OELinks $here $to
        [void](Stop-OETray $here)
        Write-OELog "$here -> $to ($r)"
    }
    # each start checks it, so turning the question off in Windows or in the settings of the panel is enough
    if (Test-OEAlwaysAsk) { Unregister-OETask }
    elseif (-not (Test-OEAsk) -and -not (Get-OETask)) { Register-OETask $to }
    Register-OEInstalled $to
    $to
}

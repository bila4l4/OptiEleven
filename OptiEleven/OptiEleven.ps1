#Requires -Version 5.1
<#
  OptiEleven - reversible optimizations for Windows 11
  - Each tweak saves the original state the first time it is applied
    (%ProgramData%\OptiEleven.secure\backup.json) and "Revert" restores it.
  - Usage:
      .\OptiEleven.ps1                          -> opens the panel
      .\OptiEleven.ps1 -Page cleanup            -> opens a section directly (the id in its tool.json: install, startup, cleanup, network, hardware, tools...)
      .\OptiEleven.ps1 -Status                  -> shows the state of each tweak (changes nothing)
      .\OptiEleven.ps1 -Preset Recomendado -NoGui  -> applies a preset without the UI (needs admin)
      .\OptiEleven.ps1 -Config profile.json -NoGui -> applies a profile exported from the panel (needs admin)
#>
param(
    [ValidateSet('Recomendado', 'Avanzado', 'Competitivo')] [string]$Preset,
    [string]$Config,
    [string]$Page = 'home',
    [switch]$NoGui,
    [switch]$Status,
    [switch]$StatusData,  # internal: the panel runs itself with this in the background to check every tweak without freezing the window
    [hashtable]$PanelJob, # internal: and with this to run one action that changes the PC (Start-PanelJob)
    [ValidateSet('run', 'undo', 'memory', 'game', 'sizes', 'clean', 'check', 'fps')] [string]$QuickBoost,   # internal: what the window of OptiEleven-Tray.exe asks for, as administrator; no window (Quick.ps1)
    [string]$CleanIds,   # with -QuickBoost clean: ids of tools\cleanup\engine.ps1
    [string]$BoostToken,
    [string]$CloseApps
)

$ErrorActionPreference = 'Stop'

# ---------- can this PowerShell run the panel? (nothing before this line may need a .NET type)
if ($ExecutionContext.SessionState.LanguageMode -ne 'FullLanguage') {
    # OptiEleven.exe shows this text in a message box; a console prints it
    if ($PSUICulture -like 'es*') { throw 'Una directiva de este PC (AppLocker o Control de aplicaciones) limita PowerShell y OptiEleven no puede abrirse. Es habitual en equipos de empresa: pregunta a quien lo administra.' }
    throw 'A policy on this PC (AppLocker or App Control) restricts PowerShell, so OptiEleven cannot open. This is common on company computers: ask whoever manages it.'
}
# a 32-bit PowerShell sees another registry and another System32: open again with the 64-bit one
if ([Environment]::Is64BitOperatingSystem -and -not [Environment]::Is64BitProcess) {
    $ps64 = Join-Path ([Environment]::GetFolderPath('Windows')) 'sysnative\WindowsPowerShell\v1.0\powershell.exe'
    if (Test-Path -LiteralPath $ps64) {
        $a64 = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"")
        foreach ($k in $PSBoundParameters.Keys) {
            $v = $PSBoundParameters[$k]
            if ($v -is [switch]) { if ($v) { $a64 += "-$k" } } else { $a64 += "-$k"; $a64 += '"' + ("$v" -replace '"').TrimEnd('\') + '"' }
        }
        if ($NoGui -or $Status -or $StatusData) { $p64 = Start-Process -FilePath $ps64 -ArgumentList $a64 -NoNewWindow -Wait -PassThru; exit $p64.ExitCode }
        Start-Process -FilePath $ps64 -ArgumentList (@('-WindowStyle', 'Hidden') + $a64) -WindowStyle Hidden
        return
    }
}
$script:IsAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
# Elevated, modules load only from Windows and Program Files: the usual list starts in Documents, where any program of the
# user can leave a module with the name of a Windows one. Not in an open console, which would keep the change.
if ($script:IsAdmin -and ([Diagnostics.Process]::GetCurrentProcess().ProcessName -eq 'OptiEleven' -or @([Environment]::GetCommandLineArgs()) -match '^[-/]f(i(le?)?)?$')) {
    $mods = "$PSHOME\Modules", "$([Environment]::GetFolderPath('ProgramFiles'))\WindowsPowerShell\Modules"   # not $env:ProgramFiles: a program of the user can change it
    # with exactly the value of the computer, every PowerShell that starts from here would put Documents in front again
    $env:PSModulePath = if (($mods -join ';') -eq [Environment]::GetEnvironmentVariable('PSModulePath', 'Machine')) { "$($mods[1]);$($mods[0])" } else { $mods -join ';' }
}

# ---------- automatic updates (Update.ps1), before anything else loads: a new version downloaded earlier goes in,
# or a new version that keeps failing to open is rolled back. A helper process does it once this one has ended.
$script:UpdateLib = Join-Path $PSScriptRoot 'Update.ps1'
$script:UpdateReady = $false
if (-not ($NoGui -or $Status -or $StatusData -or $PanelJob -or $QuickBoost -or $Preset -or $Config) -and (Test-Path -LiteralPath $script:UpdateLib)) {
    try {
        . $script:UpdateLib; . (Join-Path $PSScriptRoot 'Desktop.ps1'); . (Join-Path $PSScriptRoot 'Admin.ps1')
        $script:UpdateReady = $true
        if ((Invoke-OEStartup -AppDir $PSScriptRoot -Page $Page) -eq 'handoff') { return }
        # opened with a double click, the current folder is the app's: Windows would not rename it, nor while a program opened from here runs
        if (Test-OEOwnProcess) { Set-Location -LiteralPath $env:windir; [Environment]::CurrentDirectory = $env:windir }
        $script:UpdateJob = Start-OEUpdateJob $PSScriptRoot
    }
    catch { $script:UpdateError = $_.Exception.Message }   # an update problem never keeps the panel from opening
}
# From OptiEleven.exe (launcher\): the notice it shows while this loads, and the events that keep a single panel open. Not there with powershell.exe
$script:Splash = 'OptiEleven.Splash' -as [type]; $script:One = 'OptiEleven.Panel' -as [type]

$script:Root       = Join-Path ([Environment]::GetFolderPath('CommonApplicationData')) 'OptiEleven'
# Every account reads it (the icon next to the clock takes the language and the theme from there), and only administrators write in it: see
# Protect-Data. Without those rights the log, the history and the preferences go to the user's folder. Both are read (Read-Pref, Get-History).
$script:Shared     = $script:Root; $script:OwnData = "$env:LOCALAPPDATA\OptiEleven\data"
# a link there may have been put by another account: nothing is written through it
$script:RootLink = $null
try { if (([IO.File]::GetAttributes($script:Root)) -band [IO.FileAttributes]::ReparsePoint) { $script:RootLink = $script:Root } } catch {}   # it does not exist yet
if ($script:RootLink) { $script:Root = $script:OwnData }
# What the elevated panel reads and uses to change the system (backups, booster state) goes in a folder that
# only Administrators and SYSTEM can write; otherwise an unprivileged program could edit it and get
# the panel to write whatever it wants to the registry on "revert". It is next to the data folder and not inside it: whoever
# made the data folder (any account can, before the first use) could rename a folder in it and put another in its place, but
# nobody can do that to a folder of Administrators that is directly in ProgramData.
$script:Secure     = Join-Path ([Environment]::GetFolderPath('CommonApplicationData')) 'OptiEleven.secure'
$script:BackupFile = Join-Path $script:Secure 'backup.json'
$script:LogBox     = $null
# True only for an existing item that is not a link or junction (nor is its folder) and whose owner is Administrators
# or SYSTEM, i.e. something an elevated panel made. Never throws: anything it cannot check is untrusted.
function Test-TrustedItem([string]$Path) {
    try {
        if (-not $Path) { return $false }
        $it = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
        if ($it.Attributes -band [IO.FileAttributes]::ReparsePoint) { return $false }
        $dir = [IO.Path]::GetDirectoryName($it.FullName)
        if ($dir -and ((Get-Item -LiteralPath $dir -Force -ErrorAction Stop).Attributes -band [IO.FileAttributes]::ReparsePoint)) { return $false }
        $owner = (Get-Acl -LiteralPath $it.FullName -ErrorAction Stop).GetOwner([Security.Principal.SecurityIdentifier]).Value
        return ($owner -eq 'S-1-5-32-544' -or $owner -eq 'S-1-5-18')
    }
    catch { return $false }
}
# Is it really gone? Asked to its folder's list: an item that denies access to everyone must not pass for a missing one.
function Test-Gone([string]$Path) {
    try { -not @(Get-ChildItem -LiteralPath ([IO.Path]::GetDirectoryName($Path)) -Force -ErrorAction Stop | Where-Object { $_.FullName -eq $Path }).Count } catch { $false }
}
function Protect-Folder([string]$Path, [switch]$Again) {
    # A folder someone else made beforehand, or with anything of theirs inside, is set aside (renamed, never deleted)
    # and a new one is made. Links are never followed: Test-TrustedItem rejects them before going inside.
    if (Test-Path -LiteralPath $Path) {
        $bad = -not (Test-TrustedItem $Path)
        # Files this admin account wrote are its own too (when Windows gives them the account, not Administrators, as owner);
        # a standard account can't make that owner. The moved files of the uninstaller's backups (uninstall\<backup>\files)
        # keep their original owner, are never run or read as settings, and are not walked.
        $me = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
        $payload = '\A' + [regex]::Escape($Path.TrimEnd('\')) + '\\(secure\\)?uninstall\\[^\\]+\\files\z'   # secure\: see Protect-Data
        $todo = New-Object System.Collections.Generic.Stack[string]; $todo.Push($Path)
        while (-not $bad -and $todo.Count) {
            $dir = $todo.Pop()
            try { $items = @(Get-ChildItem -LiteralPath $dir -Force -ErrorAction Stop) } catch { if ($dir -ne $Path -and (Test-Gone $dir)) { continue }; throw }
            foreach ($c in $items) {
                if (-not (Test-TrustedItem $c.FullName)) {
                    $mine = $false
                    try { $mine = -not ($c.Attributes -band [IO.FileAttributes]::ReparsePoint) -and (Get-Acl -LiteralPath $c.FullName).GetOwner([Security.Principal.SecurityIdentifier]).Value -eq $me } catch { $mine = $false }
                    if (-not $mine -and (Test-Gone $c.FullName)) { continue }   # a .tmp of another open panel, already renamed
                    if (-not $mine) { $bad = $true; break }
                }
                if ($c.PSIsContainer -and $c.FullName -notmatch $payload) { $todo.Push($c.FullName) }
            }
        }
        if ($bad) {
            $aside = (Split-Path -Leaf $Path) + '.untrusted-' + [DateTime]::Now.ToString('yyyyMMddHHmmss', [Globalization.CultureInfo]::InvariantCulture)
            Rename-Item -LiteralPath $Path -NewName $aside -ErrorAction Stop
            $script:SetAside = Join-Path ([IO.Path]::GetDirectoryName($Path)) $aside
            $script:SecureNote = "La carpeta segura no era de fiar (la creó otra cuenta o tenía archivos ajenos). Se ha apartado como $aside y se ha creado una nueva."
        }
    }
    $acl = New-Object System.Security.AccessControl.DirectorySecurity
    $acl.SetAccessRuleProtection($true, $false)   # no permissions inherited from ProgramData
    $inh = [System.Security.AccessControl.InheritanceFlags]'ContainerInherit, ObjectInherit'
    $none = [System.Security.AccessControl.PropagationFlags]::None
    foreach ($r in @(@('S-1-5-32-544', 'FullControl'), @('S-1-5-18', 'FullControl'), @('S-1-5-32-545', 'ReadAndExecute'))) {
        $sid = New-Object System.Security.Principal.SecurityIdentifier $r[0]
        $acl.AddAccessRule((New-Object System.Security.AccessControl.FileSystemAccessRule $sid, $r[1], $inh, $none, 'Allow'))
    }
    $acl.SetOwner((New-Object System.Security.Principal.SecurityIdentifier 'S-1-5-32-544'))
    if (-not (Test-Path -LiteralPath $Path)) {
        # born with its ACL under a name nobody can guess, then moved into place. If someone makes $Path in between, the move
        # fails and nothing of theirs is used (CreateDirectory on a folder that already exists succeeds and keeps their files).
        $new = $Path.TrimEnd('\') + '.new-' + [guid]::NewGuid().ToString('N')
        [void][IO.Directory]::CreateDirectory($new, $acl)
        try { [IO.Directory]::Move($new, $Path) }
        catch {
            try { [IO.Directory]::Delete($new) } catch {}
            if ($Again -or -not (Test-Path -LiteralPath $Path)) { throw }
            Protect-Folder $Path -Again   # another panel opened at the same time made it: checked like any other
            return
        }
    }
    Set-Acl -LiteralPath $Path -AclObject $acl
    if (-not (Test-TrustedItem $Path)) { throw "La carpeta segura no quedó protegida: $Path" }
}
# Owned by Administrators, SYSTEM or this account, and not a link
function Test-OwnItem([string]$Path) {
    try {
        if ((Get-Item -LiteralPath $Path -Force -ErrorAction Stop).Attributes -band [IO.FileAttributes]::ReparsePoint) { return $false }
        $o = (Get-Acl -LiteralPath $Path -ErrorAction Stop).GetOwner([Security.Principal.SecurityIdentifier]).Value
        $o -in 'S-1-5-32-544', 'S-1-5-18', [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    }
    catch { $false }
}
# Any account can make folders in ProgramData, even give one that belongs to Administrators the name of the secure folder. So a
# secure folder counts only if this panel made it: it says so first in HKLM, where only administrators can write.
function Get-SecureMark { try { [string](Get-ItemProperty -LiteralPath 'HKLM:\SOFTWARE\OptiEleven' -Name 'SecureFolder' -ErrorAction Stop).SecureFolder } catch { '' } }
function Set-SecureMark([string]$Path) {
    if (-not (Test-Path -LiteralPath 'HKLM:\SOFTWARE\OptiEleven')) { New-Item -Path 'HKLM:\SOFTWARE\OptiEleven' -Force -ErrorAction Stop | Out-Null }
    Set-ItemProperty -LiteralPath 'HKLM:\SOFTWARE\OptiEleven' -Name 'SecureFolder' -Value $Path -ErrorAction Stop
}
function Confirm-SecureFolder([string]$Path) {
    if (Test-Path -LiteralPath $Path) {
        if ((Get-SecureMark) -eq $Path) { return }   # read after the folder was seen: another panel writes it before making the folder
        $aside = (Split-Path -Leaf $Path) + '.untrusted-' + [DateTime]::Now.ToString('yyyyMMddHHmmss', [Globalization.CultureInfo]::InvariantCulture)
        Rename-Item -LiteralPath $Path -NewName $aside -ErrorAction Stop
        $script:SecureNote = "La carpeta segura no era de fiar (la creó otra cuenta o tenía archivos ajenos). Se ha apartado como $aside y se ha creado una nueva."
    }
    Set-SecureMark $Path   # before the folder exists: if this fails, nothing has been moved yet
}
# Up to 2.3 the secure folder was inside the data folder. It is moved whole and Protect-Folder checks it in the new place,
# where nobody can swap it any more. Returns a note if the old one has something and is not used; throws if it could not be
# moved (then nothing is saved in this session: a new empty folder would hide the backups it has).
function Move-OldSecure([string]$Old, [string]$New) {
    if (-not (Test-Path -LiteralPath $Old) -or -not @(Get-ChildItem -LiteralPath $Old -Force -ErrorAction SilentlyContinue).Count) { return '' }
    if (-not (Test-OwnItem ([IO.Path]::GetDirectoryName($Old))) -or -not (Test-TrustedItem $Old)) { return "La carpeta segura antigua no es de fiar, porque la pudo cambiar otra cuenta: no se usa ($Old)." }
    if (Test-Path -LiteralPath $New) {
        # both have something: an older OptiEleven was used after this one. They are not mixed.
        if (@(Get-ChildItem -LiteralPath $New -Force -ErrorAction Stop).Count) { return "Hay copias de deshacer de una versión anterior que aquí no se usan ($Old). Para deshacer esos cambios abre esa versión; si ya no te hacen falta, borra la carpeta." }
        [IO.Directory]::Delete($New)   # empty
    }
    try { [IO.Directory]::Move($Old, $New) }
    catch {
        if ((Test-Path -LiteralPath $New) -and -not (Test-Path -LiteralPath $Old)) { return '' }   # another panel has just done it
        throw "no se pudo mover la carpeta segura antigua; cierra otros paneles y vuelve a abrir OptiEleven. $($_.Exception.Message)"
    }
    ''
}
# The folder of the log, the history and the preferences, where only administrators write. If another account could change it, it is set aside and
# what the user had there goes on. That is read as text that anyone may have written: no file is copied, no link is followed, and only what looks
# like ours is written again. The history only shows what was done: undoing uses backup.json, in the secure folder, and nothing from here.
function Protect-Data([string]$Path) {
    $old = Join-Path $Path 'secure'; $left = $ours = $false
    if (-not $script:RootLink) {
        # undo copies of 2.3 or older that Move-OldSecure did not take
        $left = [bool]@(Get-ChildItem -LiteralPath $old -Force -ErrorAction SilentlyContinue).Count
        $ours = $left -and (Test-OwnItem $Path) -and (Test-TrustedItem $old)
    }
    $note = $script:SecureNote; $script:SetAside = ''
    try { Protect-Folder $Path } finally { $script:SecureNote = $note }   # that note is about the other folder
    $from = $script:SetAside
    if (-not $from) { return }
    $script:DataNote = "La carpeta de datos la podía cambiar otra cuenta. Se ha apartado como $(Split-Path -Leaf $from) y se ha creado una nueva con tus preferencias y tu historial."
    if ($left) {
        # where the version that made them looks for them; if they can't be trusted, a note keeps undo from using the defaults of Windows instead
        if ($ours) { try { [IO.Directory]::Move((Join-Path $from 'secure'), $old) } catch { $ours = $false } }
        if (-not $ours) { [IO.File]::WriteAllText((Join-Path $Path 'oldsecure.txt'), (Join-Path $from 'secure')) }
    }
    $rules = @{ 'lang.txt' = '[a-z]{2}(-[A-Za-z]{2})?'; 'theme.txt' = '[A-Za-z]{1,20}( chosen)?'; 'window.txt' = '(Maximized|Normal)( -?\d{1,5}){4}'; 'pro.txt' = 'on|off'; 'warning.ok' = '[\w:.-]{1,40}'; 'history.jsonl' = ''; 'games.json' = '' }
    foreach ($n in $rules.Keys) {
        try {
            $f = Join-Path $from $n
            if (([IO.File]::GetAttributes($from) -bor [IO.File]::GetAttributes($f)) -band [IO.FileAttributes]::ReparsePoint -or (Get-Item -LiteralPath $f -Force).Length -gt 50MB) { continue }
            if ($n -eq 'games.json' -and -not (Test-TrustedItem $f)) { continue }   # the same rule as Import-OldGameList, which reads it next
            $when = [IO.File]::GetLastWriteTimeUtc($f); $t = [IO.File]::ReadAllText($f, [Text.Encoding]::UTF8).Trim()
            if ($n -eq 'history.jsonl') {
                $t = @($t -split '\r?\n' | Where-Object { try { $e = $_ | ConvertFrom-Json; $e.time -is [string] -and $e.source -is [string] -and $e.action -is [string] } catch { $false } }) -join "`r`n"
                if (-not $t) { continue }
                $t += "`r`n"
            }
            elseif ($n -eq 'games.json') { $t = $t | ConvertFrom-Json; $t = ConvertTo-Json @($t | Select-Object Name, Exe) -Depth 3 }
            elseif ($t -notmatch "\A(?:$($rules[$n]))\z") { continue }
            $new = Join-Path $Path $n
            [IO.File]::WriteAllText($new, $t, [Text.UTF8Encoding]::new($false))
            if ($when -lt [DateTime]::UtcNow) { [IO.File]::SetLastWriteTimeUtc($new, $when) }   # Read-Pref goes by the date
        }
        catch {}   # it was not there, or it could not be read: the default
    }
}
# $script:SecureOk: secure\ is protected and its contents are the panel's own. Without it nothing in it is read or written.
$script:SecureOk = $false; $script:SecureErr = ''; $script:SecureNote = ''; $script:OldSecureNote = ''
$oldSecure = Join-Path $script:Root 'secure'
# (the state check in the background only reads: it must not set aside a folder that the panel is writing to)
if ($PanelJob) {
    # the panel that started this job has already checked it: the same folder and the same answer
    $script:Secure = $PanelJob.Secure; $script:BackupFile = $PanelJob.BackupFile; $script:SecureOk = $PanelJob.SecureOk; $script:OldSecureNote = $PanelJob.OldSecureNote
}
elseif ($script:IsAdmin -and -not $StatusData) {
    try {
        Confirm-SecureFolder $script:Secure
        $script:OldSecureNote = Move-OldSecure $oldSecure $script:Secure
        Protect-Folder $script:Secure
        $script:SecureOk = $true
    }
    catch { $script:SecureOk = $false; $script:SecureErr = $_.Exception.Message }
    # backups from older versions of the panel, which were in the open folder: only if an elevated panel wrote them
    $oldBk = Join-Path $script:Root 'backup.json'
    if ($script:SecureOk -and (Test-Path -LiteralPath $oldBk -ErrorAction SilentlyContinue) -and -not (Test-Path -LiteralPath $script:BackupFile)) {
        if ((Test-OwnItem $script:Root) -and (Test-TrustedItem $oldBk)) { try { Move-Item -LiteralPath $oldBk -Destination $script:BackupFile -ErrorAction Stop } catch { $script:SecureNote = "No se pudo mover la copia antigua (backup.json): $($_.Exception.Message)" } }
        else { $script:SecureNote = 'La copia antigua (backup.json) de la carpeta abierta no la escribió el panel como administrador: no se usa.' }
    }
}
else {
    # without administrator rights nothing is moved: until an elevated panel opens, the old folder is read where it is
    if (-not (Test-Path -LiteralPath $script:Secure) -and (Test-OwnItem $script:Root) -and (Test-Path -LiteralPath $oldSecure -ErrorAction SilentlyContinue)) { $script:Secure = $oldSecure; $script:BackupFile = Join-Path $oldSecure 'backup.json' }
    $script:SecureOk = Test-TrustedItem $script:Secure
}
# the data folder, once the old copies have left it. $script:Root: where this process writes
$script:DataNote = ''
if ($PanelJob) { $script:Root = $PanelJob.Root }
elseif (-not $script:IsAdmin) { $script:Root = $script:OwnData }
elseif (-not $StatusData) {
    try {
        Protect-Data $script:Shared
        $script:Root = $script:Shared; $script:RootLink = $null
        $f = Join-Path $script:Shared 'oldsecure.txt'
        if (Test-TrustedItem $f) {
            $f = [IO.File]::ReadAllText($f)
            if (@(Get-ChildItem -LiteralPath $f -Force -ErrorAction SilentlyContinue).Count) { $script:OldSecureNote = "La carpeta segura antigua no es de fiar, porque la pudo cambiar otra cuenta: no se usa ($f)." }
        }
    }
    catch { $script:Root = $script:OwnData; $script:DataNote = "No se pudo proteger la carpeta de datos, así que esta vez se usa la de tu usuario: $($_.Exception.Message)" }
}
$script:LogFile = Join-Path $script:Root 'panel.log'
try { if (-not (Test-Path -LiteralPath $script:Root)) { New-Item -ItemType Directory -Path $script:Root -Force | Out-Null } } catch {}
if ($script:RootLink -and -not $script:SecureNote) { $script:SecureNote = "La carpeta de datos es un enlace a otro sitio: $($script:RootLink)" }
# panel.log starts again at 1 MB and the last one is kept. Elevated, only if nobody else could have put the file or its folder there.
if (-not $StatusData -and -not $PanelJob) {
    try {
        if ((Get-Item -LiteralPath $script:LogFile -ErrorAction Stop).Length -gt 1MB -and (-not $script:IsAdmin -or ((Test-TrustedItem $script:Root) -and (Test-TrustedItem $script:LogFile)))) {
            # not Move-Item: if panel.old.log were a link to a folder, it would put the file inside that folder
            $oldLog = Join-Path $script:Root 'panel.old.log'
            [IO.File]::Delete($oldLog); [IO.File]::Move($script:LogFile, $oldLog)
        }
    }
    catch {}
}

# Native calls (power, dark title bar, memory). The release brings them compiled. Without that DLL (a git checkout), compiling
# C# with Add-Type costs ~300 ms every time: without administrator rights the result is kept in the user's folder, which
# grants no more rights than the user already has. With them it is compiled in memory: no DLL on disk that could be changed.
$GpSource = @'
using System;
using System.Runtime.InteropServices;
namespace GP {
    // classes (COM, file types, protocols) whose command points inside a folder: "subkey<TAB>command" (Uninstaller)
    public static class ClassScan {
        static string Read(Microsoft.Win32.RegistryKey k, string sub) { try { using (var s = k.OpenSubKey(sub)) { return s == null ? null : s.GetValue("") as string; } } catch { return null; } }
        static bool Has(string v, string dir) { return v != null && v.IndexOf(dir, StringComparison.OrdinalIgnoreCase) >= 0; }
        public static System.Collections.Generic.List<string> Find(Microsoft.Win32.RegistryKey hive, string root, string dir) {
            var r = new System.Collections.Generic.List<string>();
            using (var c = hive.OpenSubKey(root)) {
                if (c == null) return r;
                foreach (var cl in new[] { "CLSID", "WOW6432Node\\CLSID" }) { try { using (var k = c.OpenSubKey(cl)) {
                    if (k == null) continue;
                    foreach (var g in k.GetSubKeyNames()) foreach (var srv in new[] { "InprocServer32", "LocalServer32" }) {
                        var v = Read(k, g + "\\" + srv); if (Has(v, dir)) { r.Add(cl + "\\" + g + "\t" + v); break; } }
                } } catch { } }
                foreach (var pre in new[] { "", "Applications" }) { try { using (var k = c.OpenSubKey(pre)) {
                    if (k == null) continue;
                    foreach (var g in k.GetSubKeyNames()) { if (g.StartsWith(".")) continue;
                        var v = Read(k, g + "\\shell\\open\\command"); if (Has(v, dir)) r.Add((pre == "" ? "" : pre + "\\") + g + "\t" + v); }
                } } catch { } }
            }
            return r;
        }
    }
    public static class PowerOverlay {
        [DllImport("powrprof.dll")] public static extern uint PowerSetActiveOverlayScheme(Guid g);
        [DllImport("powrprof.dll")] public static extern uint PowerGetEffectiveOverlayScheme(out Guid g);
    }
    public static class Dwm {
        [DllImport("dwmapi.dll")] public static extern int DwmSetWindowAttribute(IntPtr h, int attr, ref int val, int size);
    }
    public static class Shell {
        // own taskbar identity: without it, Windows groups the window with PowerShell and shows its icon
        [DllImport("shell32.dll", CharSet = CharSet.Unicode)] public static extern int SetCurrentProcessExplicitAppUserModelID(string appId);
        [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] public static extern int RegisterApplicationRestart(string args, int flags);
    }
    // What Windows says right now about contrast, animations and colors. WPF keeps a copy of all this and refreshes it with a message,
    // and Windows does not let every message of a program without administrator rights reach one that has them.
    public static class Look {
        [StructLayout(LayoutKind.Sequential)] struct Contrast { public int Size, Flags; public IntPtr Scheme; }
        [DllImport("user32.dll", EntryPoint = "SystemParametersInfoW")] static extern bool Ask(int what, int size, ref Contrast c, int ini);
        [DllImport("user32.dll", EntryPoint = "SystemParametersInfoW")] static extern bool Ask(int what, int size, ref int v, int ini);
        [DllImport("user32.dll")] static extern int GetSysColor(int i);
        public static bool HighContrast() { var c = new Contrast(); c.Size = Marshal.SizeOf(typeof(Contrast)); return Ask(0x42, c.Size, ref c, 0) && (c.Flags & 1) != 0; }
        public static bool Animations() { int v = 1; Ask(0x1042, 0, ref v, 0); return v != 0; }
        public static string Color(int i) { int c = GetSysColor(i); return string.Format("#{0:x2}{1:x2}{2:x2}", c & 255, c >> 8 & 255, c >> 16 & 255); }
    }
    // The place of the window in pixels of the screen. In WPF units it would come back somewhere else when the screens have different scales.
    public static class Place {
        [StructLayout(LayoutKind.Sequential)] struct Box { public int L, T, R, B; }
        [StructLayout(LayoutKind.Sequential)] struct Placement { public int Size, Flags, Show, MinX, MinY, MaxX, MaxY; public Box Normal; }
        [StructLayout(LayoutKind.Sequential)] struct Monitor { public int Size; public Box All, Work; public int Flags; }
        [DllImport("user32.dll")] static extern bool GetWindowPlacement(IntPtr h, ref Placement p);
        [DllImport("user32.dll")] static extern bool SetWindowPlacement(IntPtr h, ref Placement p);
        [DllImport("user32.dll")] static extern IntPtr MonitorFromWindow(IntPtr h, int flags);
        [DllImport("user32.dll", EntryPoint = "GetMonitorInfoW")] static extern bool GetMonitorInfo(IntPtr m, ref Monitor i);
        [DllImport("user32.dll")] public static extern int GetDpiForSystem();
        static Placement Now(IntPtr h) { var p = new Placement(); p.Size = Marshal.SizeOf(typeof(Placement)); GetWindowPlacement(h, ref p); return p; }
        // left, top, width and height of the window when it is not maximized
        public static int[] Get(IntPtr h) { var b = Now(h).Normal; return new[] { b.L, b.T, b.R - b.L, b.B - b.T }; }
        // for a window that is not on screen yet, and leaves it so
        public static void Set(IntPtr h, int x, int y, int width, int height) {
            for (int i = 0; i < 2; i++) {   // twice: going to a screen with another scale, Windows changes the size the first time
                var p = Now(h); p.Show = 0; p.Normal = new Box { L = x, T = y, R = x + width, B = y + height }; SetWindowPlacement(h, ref p);
            }
        }
        // width and height without the taskbar, of the screen the window is on
        public static int[] WorkArea(IntPtr h) { var i = new Monitor(); i.Size = Marshal.SizeOf(typeof(Monitor)); GetMonitorInfo(MonitorFromWindow(h, 2), ref i); return new[] { i.Work.R - i.Work.L, i.Work.B - i.Work.T }; }
    }
    // Windows turns off or signs out, or an installer asks the program to close (Restart Manager). $busy: can it not close now? It only counts for
    // the installer: Windows is never kept waiting. $end: the last moment to keep something.
    public static class Session {
        delegate IntPtr Proc(IntPtr h, int msg, IntPtr w, IntPtr l, IntPtr id, IntPtr data);
        [DllImport("comctl32.dll")] static extern bool SetWindowSubclass(IntPtr h, Proc p, IntPtr id, IntPtr data);
        [DllImport("comctl32.dll")] static extern IntPtr DefSubclassProc(IntPtr h, int msg, IntPtr w, IntPtr l);
        static Proc proc;   // Windows keeps only its address
        public static bool Watch(IntPtr h, Func<bool> busy, Action end) {
            proc = delegate(IntPtr hw, int msg, IntPtr w, IntPtr l, IntPtr id, IntPtr data) {
                if (msg == 0x11) return new IntPtr((l.ToInt64() & 1) != 0 && busy() ? 0 : 1);   // WM_QUERYENDSESSION, ENDSESSION_CLOSEAPP
                if (msg == 0x16) { if (w != IntPtr.Zero) end(); return IntPtr.Zero; }           // WM_ENDSESSION
                return DefSubclassProc(hw, msg, w, l);
            };
            return SetWindowSubclass(h, proc, new IntPtr(1), IntPtr.Zero);
        }
    }
    // Shortcuts (.lnk) with the taskbar identity of the panel. Not WScript.Shell: it breaks paths with characters outside the
    // language of Windows (a user folder in another alphabet), and it can't write the identity.
    public static class Link {
        [ComImport, Guid("00021401-0000-0000-C000-000000000046")] class CShellLink { }
        [ComImport, InterfaceType(ComInterfaceType.InterfaceIsIUnknown), Guid("000214F9-0000-0000-C000-000000000046")]
        interface IShellLinkW {
            void GetPath([Out, MarshalAs(UnmanagedType.LPWStr)] System.Text.StringBuilder file, int max, IntPtr data, uint flags);
            void GetIDList(out IntPtr l); void SetIDList(IntPtr l);
            void GetDescription([Out, MarshalAs(UnmanagedType.LPWStr)] System.Text.StringBuilder s, int max);
            void SetDescription([MarshalAs(UnmanagedType.LPWStr)] string s);
            void GetWorkingDirectory([Out, MarshalAs(UnmanagedType.LPWStr)] System.Text.StringBuilder s, int max);
            void SetWorkingDirectory([MarshalAs(UnmanagedType.LPWStr)] string s);
            void GetArguments([Out, MarshalAs(UnmanagedType.LPWStr)] System.Text.StringBuilder s, int max);
            void SetArguments([MarshalAs(UnmanagedType.LPWStr)] string s);
            void GetHotkey(out short k); void SetHotkey(short k); void GetShowCmd(out int c); void SetShowCmd(int c);
            void GetIconLocation([Out, MarshalAs(UnmanagedType.LPWStr)] System.Text.StringBuilder s, int max, out int i);
            void SetIconLocation([MarshalAs(UnmanagedType.LPWStr)] string s, int i);
            void SetRelativePath([MarshalAs(UnmanagedType.LPWStr)] string s, uint r); void Resolve(IntPtr h, uint f);
            void SetPath([MarshalAs(UnmanagedType.LPWStr)] string s);
        }
        [StructLayout(LayoutKind.Sequential, Pack = 4)] struct PropKey { public Guid Id; public uint Pid; }
        [StructLayout(LayoutKind.Sequential)] struct PropVar { public ushort Type; public ushort A, B, C; public IntPtr Value; public IntPtr More; }
        [ComImport, InterfaceType(ComInterfaceType.InterfaceIsIUnknown), Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99")]
        interface IPropertyStore { void GetCount(out uint n); void GetAt(uint i, out PropKey k); void GetValue(ref PropKey k, out PropVar v); void SetValue(ref PropKey k, ref PropVar v); void Commit(); }
        public static void Save(string lnk, string target, string description, string appId) {
            object o = new CShellLink();
            try {
                var l = (IShellLinkW)o;
                l.SetPath(target); l.SetWorkingDirectory(System.IO.Path.GetDirectoryName(target)); l.SetDescription(description); l.SetIconLocation(target, 0);
                if (!string.IsNullOrEmpty(appId)) {
                    var k = new PropKey { Id = new Guid("9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3"), Pid = 5 };   // System.AppUserModel.ID
                    var v = new PropVar { Type = 31, Value = Marshal.StringToCoTaskMemUni(appId) };
                    try { var st = (IPropertyStore)o; st.SetValue(ref k, ref v); st.Commit(); } finally { Marshal.FreeCoTaskMem(v.Value); }
                }
                ((System.Runtime.InteropServices.ComTypes.IPersistFile)o).Save(lnk, true);
            }
            finally { Marshal.ReleaseComObject(o); }
        }
        public static string Target(string lnk) {
            object o = new CShellLink();
            try {
                ((System.Runtime.InteropServices.ComTypes.IPersistFile)o).Load(lnk, 0);
                var s = new System.Text.StringBuilder(1024); ((IShellLinkW)o).GetPath(s, s.Capacity, IntPtr.Zero, 0); return s.ToString();
            }
            finally { Marshal.ReleaseComObject(o); }
        }
        // the taskbar identity in it, or ""
        public static string AppId(string lnk) {
            object o = new CShellLink(); var v = new PropVar();
            try {
                ((System.Runtime.InteropServices.ComTypes.IPersistFile)o).Load(lnk, 0);
                var k = new PropKey { Id = new Guid("9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3"), Pid = 5 };
                ((IPropertyStore)o).GetValue(ref k, out v); return v.Type == 31 ? Marshal.PtrToStringUni(v.Value) : "";
            }
            finally { if (v.Type == 31) Marshal.FreeCoTaskMem(v.Value); Marshal.ReleaseComObject(o); }
        }
    }
    // Disk space (like WinDirStat): full folder tree with sizes, the large files in each folder and a
    // summary by extension. FindFirstFileEx with "large fetch" (the same as WinDirStat) and one top-level
    // folder per core in parallel. The window reads the counters live.
    public class DNode {
        public string Name; public string Path; public long Size; public long Files; public long LastWrite;
        public bool IsFile; public bool IsRest; public DNode Parent;
        public System.Collections.Generic.List<DNode> Kids;
    }
    public class DExt { public string Ext; public long Size; public long Count; }
    public static class DiskScan {
        public static long Files, Bytes; public static string Current = ""; public static volatile bool Cancel;
        const int KeepFiles = 40;   // files kept per folder; the rest are added up in a single row

        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode, Pack = 4)]
        internal struct FindData {
            public uint Attr; public long Created, Accessed, Written; public uint SizeHigh, SizeLow, R0, R1;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)] public string Name;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 14)] public string Alt;
        }
        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        internal static extern IntPtr FindFirstFileExW(string name, int level, out FindData data, int op, IntPtr filter, int flags);
        [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] internal static extern bool FindNextFileW(IntPtr h, out FindData data);
        [DllImport("kernel32.dll")] internal static extern bool FindClose(IntPtr h);

        class Ctx { public System.Collections.Generic.Dictionary<string, long[]> Ext = new System.Collections.Generic.Dictionary<string, long[]>(System.StringComparer.OrdinalIgnoreCase); }

        static void Walk(DNode dir, Ctx ctx) {
            if (Cancel) return;
            Current = dir.Path;
            var files = new System.Collections.Generic.List<DNode>();
            FindData fd; long dirBytes = 0, dirFiles = 0;
            string pattern = (dir.Path.StartsWith(@"\\") ? dir.Path : @"\\?\" + dir.Path).TrimEnd('\\') + @"\*";
            IntPtr h = FindFirstFileExW(pattern, 1, out fd, 0, IntPtr.Zero, 2);
            if (h != new IntPtr(-1)) {
                try {
                    do {
                        if (fd.Name == "." || fd.Name == "..") continue;
                        if ((fd.Attr & 0x10) != 0) {
                            if ((fd.Attr & 0x400) != 0) continue;   // junctions and links: don't count twice
                            var sub = new DNode { Name = fd.Name, Path = dir.Path.TrimEnd('\\') + "\\" + fd.Name, LastWrite = fd.Written, Parent = dir, Kids = new System.Collections.Generic.List<DNode>() };
                            dir.Kids.Add(sub);
                        } else {
                            long len = ((long)fd.SizeHigh << 32) | fd.SizeLow;
                            files.Add(new DNode { Name = fd.Name, Size = len, Files = 1, LastWrite = fd.Written, IsFile = true, Parent = dir });
                            dirBytes += len; dirFiles++;
                            int dot = fd.Name.LastIndexOf('.'); string ext = dot > 0 ? fd.Name.Substring(dot).ToLowerInvariant() : "";
                            long[] e; if (!ctx.Ext.TryGetValue(ext, out e)) { e = new long[2]; ctx.Ext[ext] = e; } e[0] += len; e[1]++;
                        }
                    } while (FindNextFileW(h, out fd));
                } finally { FindClose(h); }
            }
            System.Threading.Interlocked.Add(ref Files, dirFiles); System.Threading.Interlocked.Add(ref Bytes, dirBytes);
            foreach (var sub in dir.Kids) { if (Cancel) return; Walk(sub, ctx); dirBytes += sub.Size; dirFiles += sub.Files; }
            // only the large files of each folder get rows; the rest are added up in one ("and 1,234 more files")
            files.Sort((a, b) => b.Size.CompareTo(a.Size));
            if (files.Count > KeepFiles) {
                long rs = 0; for (int i = KeepFiles; i < files.Count; i++) rs += files[i].Size;
                var rest = new DNode { Name = "", Size = rs, Files = files.Count - KeepFiles, IsFile = true, IsRest = true, Parent = dir };
                files.RemoveRange(KeepFiles, files.Count - KeepFiles); files.Add(rest);
            }
            dir.Kids.AddRange(files);
            dir.Kids.Sort((a, b) => b.Size.CompareTo(a.Size));
            dir.Size = dirBytes; dir.Files = dirFiles;
        }

        // returns { DNode root, DExt[] extensions from largest to smallest }
        public static object[] Scan(string root) {
            Files = 0; Bytes = 0; Cancel = false;
            var top = new DNode { Name = root, Path = root.TrimEnd('\\') + (root.EndsWith(":\\") || root.EndsWith(":") ? "\\" : ""), Kids = new System.Collections.Generic.List<DNode>() };
            if (top.Path.EndsWith(":\\") == false) top.Path = root.TrimEnd('\\');
            // top level in series; each top-level folder on its own thread
            var main = new Ctx();
            FindData fd; var dirs = new System.Collections.Generic.List<DNode>(); var looseFiles = new System.Collections.Generic.List<DNode>(); long lb = 0, lf = 0;
            IntPtr h = FindFirstFileExW((top.Path.StartsWith(@"\\") ? top.Path : @"\\?\" + top.Path).TrimEnd('\\') + @"\*", 1, out fd, 0, IntPtr.Zero, 2);
            if (h != new IntPtr(-1)) {
                try {
                    do {
                        if (fd.Name == "." || fd.Name == "..") continue;
                        if ((fd.Attr & 0x10) != 0) { if ((fd.Attr & 0x400) == 0) dirs.Add(new DNode { Name = fd.Name, Path = top.Path.TrimEnd('\\') + "\\" + fd.Name, LastWrite = fd.Written, Parent = top, Kids = new System.Collections.Generic.List<DNode>() }); }
                        else {
                            long len = ((long)fd.SizeHigh << 32) | fd.SizeLow; lb += len; lf++;
                            looseFiles.Add(new DNode { Name = fd.Name, Size = len, Files = 1, LastWrite = fd.Written, IsFile = true, Parent = top });
                            int dot = fd.Name.LastIndexOf('.'); string ext = dot > 0 ? fd.Name.Substring(dot).ToLowerInvariant() : "";
                            long[] e; if (!main.Ext.TryGetValue(ext, out e)) { e = new long[2]; main.Ext[ext] = e; } e[0] += len; e[1]++;
                        }
                    } while (FindNextFileW(h, out fd));
                } finally { FindClose(h); }
            }
            System.Threading.Interlocked.Add(ref Files, lf); System.Threading.Interlocked.Add(ref Bytes, lb);
            var ctxs = new System.Collections.Concurrent.ConcurrentBag<Ctx>();
            System.Threading.Tasks.Parallel.ForEach(dirs, new System.Threading.Tasks.ParallelOptions { MaxDegreeOfParallelism = System.Math.Max(2, System.Environment.ProcessorCount) },
                () => new Ctx(), (d, state, ctx) => { Walk(d, ctx); return ctx; }, ctx => ctxs.Add(ctx));
            top.Kids.AddRange(dirs); top.Kids.AddRange(looseFiles);
            long total = lb, count = lf; foreach (var d in dirs) { total += d.Size; count += d.Files; }
            top.Kids.Sort((a, b) => b.Size.CompareTo(a.Size));
            top.Size = total; top.Files = count;
            // extensions from all threads merged
            foreach (var c in ctxs) foreach (var kv in c.Ext) { long[] e; if (!main.Ext.TryGetValue(kv.Key, out e)) { e = new long[2]; main.Ext[kv.Key] = e; } e[0] += kv.Value[0]; e[1] += kv.Value[1]; }
            var exts = new System.Collections.Generic.List<DExt>();
            foreach (var kv in main.Ext) exts.Add(new DExt { Ext = kv.Key, Size = kv.Value[0], Count = kv.Value[1] });
            exts.Sort((a, b) => b.Size.CompareTo(a.Size));
            return new object[] { top, exts.ToArray() };
        }
    }    public static class Ws {
        [DllImport("psapi.dll")] public static extern bool EmptyWorkingSet(IntPtr h);
    }

    // The large and the duplicate files of some folders, and the old ones of Downloads (tools/bigfiles). It leaves out what belongs to
    // Windows, programs and games, and what is only in the cloud: reading that would download it.
    public class BigFile { public string Path; public long Size, Written, Created; }
    public static class BigFiles {
        public static long Files, Bytes; public static string Current = ""; public static volatile bool Cancel;
        const long Small = 1 << 20;   // smaller than this, a file is not worth the user's time
        static readonly string[] Apart = { "steamapps", "xboxgames", "windowsapps", "epic games", "riot games", "gog games", "gog galaxy", "ubisoft game launcher", "battle.net", "node_modules" };

        static bool Inside(string path, string dir) { return (path + "\\").StartsWith(dir.TrimEnd('\\') + "\\", StringComparison.OrdinalIgnoreCase); }
        static void Walk(string dir, bool top, string[] skip, System.Collections.Generic.List<BigFile> all) {
            if (Cancel) return;
            Current = dir; dir = dir.TrimEnd('\\');
            var dirs = new System.Collections.Generic.List<string>(); var found = new System.Collections.Generic.List<BigFile>(); bool program = false; long seen = 0;
            DiskScan.FindData fd; IntPtr h = DiskScan.FindFirstFileExW((dir.StartsWith(@"\\") ? dir : @"\\?\" + dir) + @"\*", 1, out fd, 0, IntPtr.Zero, 2);
            if (h == new IntPtr(-1)) return;
            try {
                do {
                    if (fd.Name == "." || fd.Name == "..") continue;
                    if ((fd.Attr & 0x400) != 0 && (fd.R0 & 0x20000000) != 0) continue;   // junctions and links; a folder of OneDrive has the first bit and not the second
                    string path = dir + "\\" + fd.Name;
                    if ((fd.Attr & 0x10) != 0) {
                        if ((fd.Attr & 6) == 0 && !fd.Name.StartsWith(".") && Array.IndexOf(Apart, fd.Name.ToLowerInvariant()) < 0 && !Array.Exists(skip, x => Inside(path, x))) dirs.Add(path);
                        continue;
                    }
                    seen++;
                    if (fd.Name.EndsWith(".dll", StringComparison.OrdinalIgnoreCase)) program = true;
                    long len = ((long)fd.SizeHigh << 32) | fd.SizeLow;
                    if (len >= Small && (fd.Attr & 0x441004) == 0) found.Add(new BigFile { Path = path, Size = len, Written = fd.Written, Created = fd.Created });   // not of the system and not only in the cloud
                } while (DiskScan.FindNextFileW(h, out fd));
            }
            finally { DiskScan.FindClose(h); }
            Files += seen;
            if (program && !top) return;   // a program or a game that is not installed: taking a file from it breaks it
            all.AddRange(found);
            foreach (var d in dirs) Walk(d, false, skip, all);
        }

        // edge: only the first and the last 64 KB, to discard fast. Null if it cannot be read
        static string Hash(BigFile f, bool edge) {
            try {
                using (var sha = System.Security.Cryptography.SHA256.Create())
                using (var s = new System.IO.FileStream(f.Path, System.IO.FileMode.Open, System.IO.FileAccess.Read, System.IO.FileShare.ReadWrite | System.IO.FileShare.Delete, 1 << 16, System.IO.FileOptions.SequentialScan)) {
                    if (s.Length != f.Size) return null;
                    var b = new byte[edge ? 1 << 16 : 1 << 20]; int n;
                    if (edge) {
                        n = s.Read(b, 0, b.Length); sha.TransformBlock(b, 0, n, null, 0);
                        s.Seek(-b.Length, System.IO.SeekOrigin.End); n = s.Read(b, 0, b.Length); sha.TransformBlock(b, 0, n, null, 0);
                    }
                    else while ((n = s.Read(b, 0, b.Length)) > 0) { if (Cancel) return null; sha.TransformBlock(b, 0, n, null, 0); Bytes += n; }
                    sha.TransformFinalBlock(b, 0, 0); return Convert.ToBase64String(sha.Hash);
                }
            }
            catch { return null; }
        }
        static System.Collections.Generic.List<System.Collections.Generic.List<BigFile>> Split(System.Collections.Generic.IEnumerable<BigFile> files, Func<BigFile, string> key) {
            var by = new System.Collections.Generic.Dictionary<string, System.Collections.Generic.List<BigFile>>(); var r = new System.Collections.Generic.List<System.Collections.Generic.List<BigFile>>();
            foreach (var f in files) { if (Cancel) break; string k = key(f); if (k == null) continue; System.Collections.Generic.List<BigFile> g; if (!by.TryGetValue(k, out g)) by[k] = g = new System.Collections.Generic.List<BigFile>(); g.Add(f); }
            foreach (var g in by.Values) if (g.Count > 1) r.Add(g);
            return r;
        }

        // { large files, groups of equal files (from the one that wastes the most), old files of Downloads }
        public static object[] Scan(string[] roots, string[] skip, string downloads, long large, long before) {
            Files = 0; Bytes = 0; Cancel = false;
            var all = new System.Collections.Generic.List<BigFile>();
            foreach (var r in roots) if (!Array.Exists(roots, x => !x.Equals(r, StringComparison.OrdinalIgnoreCase) && Inside(r, x))) Walk(r, true, skip, all);
            all.Sort((a, b) => b.Size.CompareTo(a.Size));
            var same = new System.Collections.Generic.List<BigFile[]>();
            foreach (var size in Split(all, f => f.Size.ToString())) foreach (var edge in Split(size, f => Hash(f, true))) {
                Current = edge[0].Path; foreach (var g in Split(edge, f => Hash(f, false))) same.Add(g.ToArray());
            }
            same.Sort((a, b) => (b[0].Size * (b.Length - 1)).CompareTo(a[0].Size * (a.Length - 1)));
            return new object[] { all.FindAll(f => f.Size >= large).ToArray(), same.ToArray(), all.FindAll(f => Inside(f.Path, downloads) && f.Created < before && f.Written < before).ToArray() };
        }
    }
    // the process whose window is in front (Measure FPS)
    public static class Front {
        [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
        [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out int id);
        public static int ProcessId() { int id = 0; GetWindowThreadProcessId(GetForegroundWindow(), out id); return id; }
    }
    // name, memory and temperature of each graphics card, from the driver: what Task Manager shows. No administrator rights needed
    public static class Gpu {
        [StructLayout(LayoutKind.Sequential)] struct Info { public uint Handle; public uint Low; public int High; public uint Sources; public int Precise; }
        [StructLayout(LayoutKind.Sequential)] struct Adapters { public uint Count; public IntPtr Items; }
        [StructLayout(LayoutKind.Sequential)] struct Query { public uint Handle; public int Type; public IntPtr Data; public int Size; }
        [StructLayout(LayoutKind.Sequential)] struct Perf { public uint Index; public ulong MemClock, MaxMemClock, MaxMemClockOC, MemBandwidth, PcieBandwidth; public uint Fan, Power, Temperature; public byte State; }
        [DllImport("gdi32.dll")] static extern int D3DKMTEnumAdapters2(ref Adapters l);
        [DllImport("gdi32.dll")] static extern int D3DKMTQueryAdapterInfo(ref Query q);
        [DllImport("gdi32.dll")] static extern int D3DKMTCloseAdapter(ref uint handle);
        // Luid: as in the names of the Windows counters. Temperature: in degrees, 0 when the driver does not say it
        public class Card { public string Name = ""; public string Luid; public double Memory; public double Temperature; }
        static bool ask(uint handle, int type, IntPtr buf, int size) {
            var q = new Query { Handle = handle, Type = type, Data = buf, Size = size };
            return D3DKMTQueryAdapterInfo(ref q) == 0;
        }
        public static Card[] Read() {
            var r = new System.Collections.Generic.List<Card>(); int each = Marshal.SizeOf(typeof(Info));
            var l = new Adapters(); if (D3DKMTEnumAdapters2(ref l) != 0 || l.Count == 0) return r.ToArray();
            l.Items = Marshal.AllocHGlobal((int)l.Count * each);
            var buf = Marshal.AllocHGlobal(2080);
            try {
                if (D3DKMTEnumAdapters2(ref l) != 0) return r.ToArray();
                for (int i = 0; i < l.Count; i++) {
                    var a = (Info)Marshal.PtrToStructure(new IntPtr(l.Items.ToInt64() + i * each), typeof(Info));
                    var c = new Card { Luid = string.Format("luid_0x{0:X8}_0x{1:X8}", a.High, a.Low) };
                    for (int k = 0; k < 2080; k += 8) Marshal.WriteInt64(buf, k, 0);
                    if (ask(a.Handle, 8, buf, 2080)) c.Name = Marshal.PtrToStringUni(buf);              // KMTQAITYPE_ADAPTERREGISTRYINFO
                    if (ask(a.Handle, 3, buf, 24)) c.Memory = Marshal.ReadInt64(buf);                   // KMTQAITYPE_GETSEGMENTSIZE: its own memory
                    Marshal.StructureToPtr(new Perf(), buf, false);
                    if (ask(a.Handle, 62, buf, Marshal.SizeOf(typeof(Perf)))) {                         // KMTQAITYPE_ADAPTERPERFDATA: tenths of a degree
                        var t = ((Perf)Marshal.PtrToStructure(buf, typeof(Perf))).Temperature / 10.0;
                        if (t >= 10 && t <= 125) c.Temperature = t;
                    }
                    D3DKMTCloseAdapter(ref a.Handle);
                    r.Add(c);
                }
            }
            finally { Marshal.FreeHGlobal(buf); Marshal.FreeHGlobal(l.Items); }
            return r.ToArray();
        }
    }
    // screens in use: the refresh rate now and the highest one offered at the same resolution (My PC, gaming check). Only reads.
    public static class Display {
        public class Screen { public string Adapter; public bool Primary; public int Width, Height, Hz, MaxHz; }
        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Device {
            public int Size;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Name;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Text;
            public int Flags;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Id;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Key;
        }
        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Mode {   // DEVMODEW
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Name;
            public short SpecVersion, DriverVersion, Size, DriverExtra; public int Fields, X, Y, Orientation, FixedOutput;
            public short Color, Duplex, YResolution, TTOption, Collate;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Form;
            public short LogPixels; public int Bits, Width, Height, Flags, Hz;
            public int IcmMethod, IcmIntent, MediaType, DitherType, Reserved1, Reserved2, PanningWidth, PanningHeight;
        }
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool EnumDisplayDevicesW(string name, int i, ref Device d, int flags);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettingsW(string name, int i, ref Mode m);
        static Mode NewMode() { var m = new Mode(); m.Size = (short)Marshal.SizeOf(typeof(Mode)); return m; }
        public static System.Collections.Generic.List<Screen> Read() {
            var r = new System.Collections.Generic.List<Screen>();
            for (int i = 0; ; i++) {
                var d = new Device(); d.Size = Marshal.SizeOf(typeof(Device));
                if (!EnumDisplayDevicesW(null, i, ref d, 0)) return r;
                if ((d.Flags & 1) == 0 || (d.Flags & 8) != 0) continue;   // not part of the desktop, or a mirroring driver
                var s = new Screen(); s.Adapter = d.Id; s.Primary = (d.Flags & 4) != 0; r.Add(s);
                var now = NewMode();
                if (!EnumDisplaySettingsW(d.Name, -1, ref now)) continue;   // -1: the current mode. Unread: Hz stays 0
                s.Width = now.Width; s.Height = now.Height; s.Hz = now.Hz;
                for (int n = 0; ; n++) {
                    var m = NewMode();
                    if (!EnumDisplaySettingsW(d.Name, n, ref m)) break;
                    if (m.Width == now.Width && m.Height == now.Height && (m.Flags & 2) == 0 && m.Hz > s.MaxHz) s.MaxHz = m.Hz;   // 2: interlaced
                }
            }
        }
    }
    public static class SignedIn {
        [DllImport("wtsapi32.dll", CharSet = CharSet.Unicode)] static extern bool WTSQuerySessionInformationW(IntPtr server, int session, int info, out IntPtr text, out int bytes);
        [DllImport("wtsapi32.dll")] static extern void WTSFreeMemory(IntPtr p);
        static string Ask(int info) {
            IntPtr p; int n; if (!WTSQuerySessionInformationW(IntPtr.Zero, -1, info, out p, out n)) return "";   // -1: the session of this process
            try { return Marshal.PtrToStringUni(p) ?? ""; } finally { WTSFreeMemory(p); }
        }
        // PC\\user signed in to this desktop, whoever runs this process; "" if nobody is (a service, a job of a server)
        public static string User() { string u = Ask(5); return u == "" ? "" : Ask(7) + "\\" + u; }
    }
    public static class Mem {
        [DllImport("kernel32.dll")] public static extern IntPtr GetCurrentProcess();
    }
}
'@
if (-not ('GP.PowerOverlay' -as [type])) {
    $loaded = $false
    $sha = [Security.Cryptography.SHA256]::Create()
    $hash = -join ($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes($GpSource))[0..5] | ForEach-Object { $_.ToString('x2') })
    # release build: the DLL comes precompiled (build\Build.ps1) next to the scripts, in a folder with the same
    # permissions as them. Its "Comments" holds the hash of $GpSource; if it doesn't match (code edited by hand), it is compiled.
    $shipped = Join-Path $PSScriptRoot 'native\OptiEleven.Native.dll'
    if ((Test-Path -LiteralPath $shipped) -and [Diagnostics.FileVersionInfo]::GetVersionInfo($shipped).Comments -eq $hash) {
        try { Add-Type -LiteralPath $shipped; $loaded = $true } catch {}
    }
    if (-not $loaded) { try {
        if ($script:IsAdmin) { throw 'no cache when elevated' }
        $cacheDir = Join-Path $env:LOCALAPPDATA 'OptiEleven\cache'
        $dll = Join-Path $cacheDir "native-$hash.dll"
        if (-not (Test-Path -LiteralPath $dll)) {
            if (-not (Test-Path $cacheDir)) { New-Item -ItemType Directory -Path $cacheDir -Force | Out-Null }
            Add-Type -TypeDefinition $GpSource -OutputAssembly $dll -OutputType Library
        }
        Add-Type -LiteralPath $dll; $loaded = $true
    }
    catch {} }
    if (-not $loaded -and -not ('GP.PowerOverlay' -as [type])) { Add-Type -TypeDefinition $GpSource }
}

# Windows can open the panel as administrator with another account: a standard user who types the password of an administrator, or
# Administrator protection, which uses a hidden account. HKCU, %APPDATA% and %TEMP% are then of that account and not of whoever is at
# the desktop, so what is only of one account is neither changed nor shown as applied. It is not written to HKEY_USERS\<SID> instead:
# the undo copies are of the whole PC (one per tweak), and it would be an administrator writing where any program of a standard user can.
# The name of the account of this desktop when it is not the one of the panel, or ''.
function Get-OtherAccount([string]$Desktop = [GP.SignedIn]::User(), [string]$Me = [Security.Principal.WindowsIdentity]::GetCurrent().Name) {
    if (-not $Desktop -or $Desktop -eq $Me) { return '' }
    # the same account can have two spellings (a company or Microsoft account): its identifier decides
    try { if (([Security.Principal.NTAccount]$Desktop).Translate([Security.Principal.SecurityIdentifier]).Value -eq ([Security.Principal.NTAccount]$Me).Translate([Security.Principal.SecurityIdentifier]).Value) { return '' } } catch {}
    $Desktop
}
$script:OtherAccount = if ($script:IsAdmin) { Get-OtherAccount } else { '' }
$OtherAccountWhy = 'Es de tu cuenta de Windows, y OptiEleven está abierto con otra cuenta de administrador: desde aquí no se puede aplicar, deshacer ni comprobar.'

# ============================================================ utilities
function Update-Ui {
    if (-not $script:LogBox) { return }
    $frame = New-Object System.Windows.Threading.DispatcherFrame
    [void][System.Windows.Threading.Dispatcher]::CurrentDispatcher.BeginInvoke(
        [System.Windows.Threading.DispatcherPriority]::Background,
        [System.Windows.Threading.DispatcherOperationCallback] { param($f) $f.Continue = $false; $null }, $frame)
    [System.Windows.Threading.Dispatcher]::PushFrame($frame)
}

# A preference, as it was written last: by a panel with administrator rights, or by one without them. Whoever asks checks what it says
function Read-Pref([string]$Name) {
    $f = @($script:Shared, $script:OwnData | Where-Object { $_ -and $_ -ne $script:RootLink } | ForEach-Object { "$_\$Name" } | Where-Object { [IO.File]::Exists($_) } | Sort-Object { [IO.File]::GetLastWriteTimeUtc($_) } -Descending)[0]
    try { if ($f) { [IO.File]::ReadAllText($f).Trim() } else { '' } } catch { '' }
}

# ---------- languages
# The panel's texts are written in Spanish; lang\<code>.json provides the translation:
#   "strings":  exact text -> translation
#   "patterns": [regex, replacement]; in the replacement $1 copies the group as is and @1 translates it too.
# To add a language, copy en.json under another code (fr.json...) and translate the values.
$script:LangDir  = Join-Path $PSScriptRoot 'lang'
$script:LangFile = Join-Path $script:Root 'lang.txt'
# the one the user chose here; if none, the one Windows is in, and English when there is no file for it
$script:LangCode = [Globalization.CultureInfo]::CurrentUICulture.TwoLetterISOLanguageName
$c = Read-Pref 'lang.txt'; if ($c -match '^[a-z]{2}(-[A-Za-z]{2})?$') { $script:LangCode = $c }
if (-not (Test-Path -LiteralPath (Join-Path $script:LangDir "$script:LangCode.json"))) { $script:LangCode = 'en' }
$script:Rtl = $script:LangCode -eq 'ar'
$script:LangStrings = $null; $script:LangPatterns = @()
function Get-Languages {
    # only the names, which come first in each file: reading the four files in full makes the panel open later
    foreach ($f in (Get-ChildItem -LiteralPath $script:LangDir -Filter '*.json' -ErrorAction SilentlyContinue | Sort-Object Name)) {
        try { if ([IO.File]::ReadAllText($f.FullName, [Text.Encoding]::UTF8) -match '"name"\s*:\s*"([^"]+)"') { [pscustomobject]@{ Code = $f.BaseName; Name = $Matches[1] } } } catch {}
    }
}
function Import-Language([string]$Code) {
    # JavaScriptSerializer is case-sensitive ("Instalada" and "instalada" are separate entries), PS 5.1's ConvertFrom-Json is not
    $script:LangStrings = $null; $script:LangPatterns = @()
    Add-Type -AssemblyName System.Web.Extensions
    $js = New-Object System.Web.Script.Serialization.JavaScriptSerializer; $js.MaxJsonLength = 16MB
    try { $d = $js.DeserializeObject([IO.File]::ReadAllText((Join-Path $script:LangDir "$Code.json"), [Text.Encoding]::UTF8)) } catch { return }
    $dict = New-Object 'System.Collections.Generic.Dictionary[string,string]' ([StringComparer]::Ordinal)
    if ($d['strings']) { foreach ($k in $d['strings'].Keys) { $dict[$k] = [string]$d['strings'][$k] } }
    if ($dict.Count) { $script:LangStrings = $dict }
    $script:LangPatterns = @(foreach ($p in @($d['patterns'])) { if ($p -and $p.Count -ge 2) { , @([regex]::new([string]$p[0]), [string]$p[1]) } })
}
function T([string]$Text) {
    if ([string]::IsNullOrEmpty($Text) -or (-not $script:LangStrings -and -not $script:LangPatterns.Count)) { return $Text }
    if ($Text.Contains("`n")) { return (($Text -split "`n") | ForEach-Object { T ($_.TrimEnd("`r")) }) -join "`n" }
    $hit = $null
    if ($script:LangStrings -and $script:LangStrings.TryGetValue($Text, [ref]$hit)) { return $hit }
    foreach ($p in $script:LangPatterns) {
        $m = $p[0].Match($Text)
        if ($m.Success) {
            return [regex]::Replace($p[1], '([$@])(\d)', {
                param($x) $g = $m.Groups[[int]$x.Groups[2].Value].Value
                if ($x.Groups[1].Value -eq '@') { T $g } else { $g } })
        }
    }
    $Text
}
Import-Language $script:LangCode

function Write-Log([string]$Msg, [string]$Level = 'INFO') {
    $Msg = T $Msg
    $line = '[{0}] {1,-5} {2}' -f (Get-Date -Format 'HH:mm:ss'), $Level, $Msg
    if ($PanelJob) { $PanelJob.Progress.Detail = $Msg; $PanelJob.Progress.Log.Enqueue($line) }   # the window takes it from there
    elseif ($script:LogBox) { $script:LogBox.AppendText($line + "`r`n"); $script:LogBox.ScrollToEnd(); Update-Ui }
    else { Write-Host $line }
    try { Add-Content -LiteralPath $script:LogFile -Value $line -Encoding UTF8 } catch {}
}

# what a job is doing, for the working overlay of the window
function Set-JobStage([string]$Text, [double]$Fraction) {
    if ($PanelJob) { $PanelJob.Progress.Detail = T $Text; $PanelJob.Progress.Fraction = $Fraction }
    elseif ($QuickBoost) { Write-QuickBoost @{ Stage = T $Text; Fraction = $Fraction } }
}
# what the Boost window reads. In the folder only administrators write: no other program can fake it
function Write-QuickBoost([hashtable]$Data) {
    $o = @{ Token = $BoostToken; Done = $false; Stage = ''; Fraction = 0.0; Error = ''; Ram = 0; Disk = 0; Apps = 0; Left = $false; Items = @() }
    foreach ($k in $Data.Keys) { $o[$k] = $Data[$k] }
    # another program may be reading it (an antivirus, for example): a message that can't be written never stops the boost
    for ($i = 0; $i -lt 20; $i++) {
        try { [IO.File]::WriteAllText((Join-Path $script:Secure 'quickboost.json'), ($o | ConvertTo-Json -Compress -Depth 4), [Text.UTF8Encoding]::new($false)); return }
        catch { if (-not $o.Done) { return }; Start-Sleep -Milliseconds 100 }
    }
}
function Format-Size([double]$Bytes) {
    $b = if ($script:LangCode -eq 'fr') { 'o' } else { 'B' }   # Go, Mo and Ko in French
    if ($Bytes -ge 1GB) { "{0:N1} G$b" -f ($Bytes / 1GB) } elseif ($Bytes -ge 1MB) { "{0:N0} M$b" -f ($Bytes / 1MB) }
    elseif ($Bytes -gt 0) { "{0:N0} K$b" -f ($Bytes / 1KB) } else { "0 M$b" }
}

# ---------- registry
function RegV([string]$Path, [string]$Name, $Value, [string]$Kind = 'DWord', $Default = $null) {
    # Default: Windows value to revert to when there is no backup (if not given, the value is deleted)
    @{ Path = $Path; Name = $Name; Value = $Value; Kind = $Kind; Default = $Default }
}
function Open-RegKey([string]$Path) {
    # Read-only .NET handle for an HKLM:\ or HKCU:\ key: the same RegistryKey the provider gives, ~40x faster than
    # Test-Path + Get-Item. Nothing = the key doesn't exist. $false = not possible here (another hive, a path with
    # '/', no read access...): the caller then uses its provider code, so those cases behave exactly as before.
    if ($Path -notmatch '^(HKLM|HKCU):\\([^/]+)$') { return $false }
    $root = if ($Matches[1] -eq 'HKLM') { [Microsoft.Win32.Registry]::LocalMachine } else { [Microsoft.Win32.Registry]::CurrentUser }
    try { $root.OpenSubKey($Matches[2]) } catch { $false }
}
function Get-RegState($r) {
    $exists = $false; $val = $null; $kind = $null
    $k = Open-RegKey $r.Path
    if ($k -isnot [bool]) {
        if ($k) {
            try {
                if ($k.GetValueNames() -contains $r.Name) {
                    $exists = $true
                    $val  = $k.GetValue($r.Name, $null, 'DoNotExpandEnvironmentNames')
                    $kind = $k.GetValueKind($r.Name).ToString()
                }
            }
            finally { $k.Close() }
        }
    }
    elseif (Test-Path -LiteralPath $r.Path) {
        $k = Get-Item -LiteralPath $r.Path
        if ($k.GetValueNames() -contains $r.Name) {
            $exists = $true
            $val  = $k.GetValue($r.Name, $null, 'DoNotExpandEnvironmentNames')
            $kind = $k.GetValueKind($r.Name).ToString()
        }
    }
    [pscustomobject]@{ Path = $r.Path; Name = $r.Name; Exists = $exists; Value = $val; Kind = $kind }
}
function Set-RegValue($Path, $Name, $Value, $Kind) {
    if (-not (Test-Path -LiteralPath $Path)) { New-Item -Path $Path -Force | Out-Null }
    New-ItemProperty -LiteralPath $Path -Name $Name -Value $Value -PropertyType $Kind -Force | Out-Null
}
function Remove-RegValue($Path, $Name) {
    if (Test-Path -LiteralPath $Path) { Remove-ItemProperty -LiteralPath $Path -Name $Name -ErrorAction SilentlyContinue }
}
function Test-Reg($r) {
    $s = Get-RegState $r
    return [bool]($s.Exists -and ("$($s.Value)" -eq "$($r.Value)"))
}

# ---------- services
function SvcV([string]$Name, [string]$Start, [string]$Default) { @{ Name = $Name; Start = $Start; Default = $Default } }
function Get-StartCode([string]$s) { switch ($s) { 'Auto' { 2 } 'Delayed' { 2 } 'Manual' { 3 } 'Disabled' { 4 } default { 3 } } }
function Get-SvcState([string]$Name) {
    $p = "HKLM:\SYSTEM\CurrentControlSet\Services\$Name"
    $k = Open-RegKey $p
    if ($k -isnot [bool]) {
        if (-not $k) { return $null }
        # same values as Get-ItemProperty below: a missing Start reads as 0, DelayedAutostart counts only when it equals 1
        try {
            $delayed = ($k.GetValueNames() -contains 'DelayedAutostart') -and ($k.GetValue('DelayedAutostart') -eq 1)
            return [pscustomobject]@{ Name = $Name; Start = [int]$k.GetValue('Start'); Delayed = [bool]$delayed }
        }
        finally { $k.Close() }
    }
    if (-not (Test-Path -LiteralPath $p)) { return $null }
    $k = Get-ItemProperty -LiteralPath $p
    $delayed = ($k.PSObject.Properties.Name -contains 'DelayedAutostart') -and ($k.DelayedAutostart -eq 1)
    [pscustomobject]@{ Name = $Name; Start = [int]$k.Start; Delayed = [bool]$delayed }
}
function Set-SvcStart([string]$Name, [int]$Start, [bool]$Delayed) {
    if (-not (Get-SvcState $Name)) { return }
    $mode = switch ($Start) { 2 { if ($Delayed) { 'delayed-auto' } else { 'auto' } } 3 { 'demand' } 4 { 'disabled' } default { $null } }
    if (-not $mode) { return }
    $out = & sc.exe config $Name start= $mode 2>&1
    if ($LASTEXITCODE -ne 0) {
        # some services reject sc.exe: try through the registry
        try { Set-ItemProperty -LiteralPath "HKLM:\SYSTEM\CurrentControlSet\Services\$Name" -Name Start -Value $Start -Type DWord }
        catch { throw "No se pudo cambiar el servicio $Name ($out)" }
    }
    if ($Start -eq 4) { Stop-Service -Name $Name -Force -ErrorAction SilentlyContinue -WarningAction SilentlyContinue }
    elseif ($Start -eq 2) {
        # only undo sets Automatic: start it now, as it was before the tweak, instead of waiting for the next restart
        # (a reverted Print Spooler wouldn't print until then). Not starting is not an error: the start type is already set.
        try { Start-Service -Name $Name -ErrorAction Stop -WarningAction SilentlyContinue }
        catch { Write-Log "El servicio $Name arrancará al reiniciar: $($_.Exception.Message)" 'WARN' }
    }
}

# ---------- scheduled tasks
function Split-TaskPath([string]$Full) { $i = $Full.LastIndexOf('\'); @($Full.Substring(0, $i + 1), $Full.Substring($i + 1)) }
function Get-TaskState([string]$Full) {
    # Task Scheduler COM API: ~1 ms per task (Get-ScheduledTask takes ~650 ms)
    if (-not $script:TaskSvc) { $script:TaskSvc = New-Object -ComObject Schedule.Service; $script:TaskSvc.Connect() }
    $p, $n = Split-TaskPath $Full
    try { $t = $script:TaskSvc.GetFolder($(if ($p -eq '\') { '\' } else { $p.TrimEnd('\') })).GetTask($n) } catch { return $null }
    [pscustomobject]@{ Task = $Full; Enabled = [bool]$t.Enabled }
}
function Set-TaskEnabled([string]$Full, [bool]$Enabled) {
    $p, $n = Split-TaskPath $Full
    if (-not (Get-ScheduledTask -TaskPath $p -TaskName $n -ErrorAction SilentlyContinue)) { return }
    if ($Enabled) { Enable-ScheduledTask -TaskPath $p -TaskName $n | Out-Null }
    else { Disable-ScheduledTask -TaskPath $p -TaskName $n | Out-Null }
}

# ---------- power
function Get-OverlayGuid { $g = [guid]::Empty; [void][GP.PowerOverlay]::PowerGetEffectiveOverlayScheme([ref]$g); $g.ToString() }
function Set-OverlayGuid([string]$g) {
    $r = [GP.PowerOverlay]::PowerSetActiveOverlayScheme([guid]$g)
    if ($r -ne 0) { throw "PowerSetActiveOverlayScheme devolvió $r" }
}
function Get-ActiveSchemeGuid { if ((powercfg /getactivescheme) -match '([0-9a-f]{8}-[0-9a-f-]{27})') { $Matches[1] } }

# ---------- backups
# what happened to secure\ at start (Write-Log did not exist yet)
if (-not $StatusData -and -not $PanelJob) {
    if ($script:SecureNote) { Write-Log $script:SecureNote 'WARN' }
    if ($script:DataNote) { Write-Log $script:DataNote 'WARN' }
    if ($script:OldSecureNote) { Write-Log $script:OldSecureNote 'WARN' }
    if ($script:IsAdmin -and -not $script:SecureOk) { Write-Log "La carpeta segura no se pudo proteger; no se leen ni se guardan copias de deshacer: $($script:SecureErr)" 'ERROR' }
}
function Read-Store {
    $script:StoreRead = $false   # true only when the file was read whole (an empty store is a good answer too)
    # nothing in secure\ is read unless it is protected and the panel's own
    if ($script:SecureOk -eq $false) { return [pscustomobject]@{} }
    if (Test-Path -LiteralPath $script:BackupFile) {
        # elevated: the file itself must be the panel's (Administrators, SYSTEM or this account), not a link; the folder
        # could have been swapped since Protect-Folder checked it
        if ($script:IsAdmin -and -not (Test-TrustedItem $script:BackupFile)) {
            $mine = $false
            try { $f = Get-Item -LiteralPath $script:BackupFile -Force -ErrorAction Stop; $mine = -not ($f.Attributes -band [IO.FileAttributes]::ReparsePoint) -and (Get-Acl -LiteralPath $f.FullName).GetOwner([Security.Principal.SecurityIdentifier]).Value -eq [Security.Principal.WindowsIdentity]::GetCurrent().User.Value } catch { $mine = $false }
            if (-not $mine) { $script:SecureOk = $false; Write-Log 'La copia de deshacer (backup.json) no la escribió el panel como administrador: no se usa ni se escribe.' 'ERROR'; return [pscustomobject]@{} }
        }
        # an antivirus or a backup program may hold the file for a moment: that is not a damaged file
        $raw = $null
        for ($i = 0; $i -lt 5 -and $null -eq $raw; $i++) { try { $raw = [IO.File]::ReadAllText($script:BackupFile, [Text.Encoding]::UTF8) } catch { Start-Sleep -Milliseconds 100 } }
        try { $s = $raw | ConvertFrom-Json; if ($null -ne $s) { $script:StoreRead = $true; return $s } }
        catch {}
        # unreadable (cut by a power loss?): keep a copy before anything can write over it; without the copy, nothing is written
        $copy = "$($script:BackupFile).corrupt-" + [DateTime]::Now.ToString('yyyyMMddHHmmss', [Globalization.CultureInfo]::InvariantCulture)
        try { Copy-Item -LiteralPath $script:BackupFile -Destination $copy -ErrorAction Stop; Write-Log "La copia de deshacer (backup.json) estaba dañada. Se ha guardado aparte: $copy" 'ERROR' }
        catch { $script:SecureOk = $false; Write-Log "La copia de deshacer (backup.json) está dañada y no se pudo apartar: no se guardará nada en ella. $($_.Exception.Message)" 'ERROR' }
    }
    [pscustomobject]@{}
}
$script:Store = Read-Store

# ---------- history: one JSON line per change (what, when, before and after). Shown by the History tool.
# It goes in the data folder because it is informational only: undo uses backup.json, which is in the secure one.
$script:HistoryFile = Join-Path $script:Root 'history.jsonl'
$script:HistoryMore = @($script:Shared, $script:OwnData | Where-Object { $_ -ne $script:Root -and $_ -ne $script:RootLink } | ForEach-Object { "$_\history.jsonl" })   # the other one, only to read it
function Add-History([string]$Source, [string]$Action, [string]$Text = '', [string]$Id = '', [bool]$Ok = $true, $Changes = $null, [string]$Err = '', [string]$Time = '') {
    $e = [ordered]@{ time = $(if ($Time) { $Time } else { (Get-Date).ToString('s') }); source = $Source; action = $Action; id = $Id; text = $Text; ok = $Ok }
    if ($Err) { $e.error = $Err }
    if ($Changes) { $e.changes = @($Changes) }
    try { Add-Content -LiteralPath $script:HistoryFile -Value ($e | ConvertTo-Json -Compress -Depth 5) -Encoding UTF8 } catch {}   # without write permission nothing is logged, but nothing stops
}
function Get-History {
    @(foreach ($f in @($script:HistoryFile) + @($script:HistoryMore)) {
        if ($f -and (Test-Path -LiteralPath $f)) { Get-Content -LiteralPath $f -Encoding UTF8 -ErrorAction SilentlyContinue | ForEach-Object { try { $_ | ConvertFrom-Json } catch {} } }
    })
}
function Write-Store {
    if ($script:SecureOk -eq $false) {
        Write-Log 'No se guarda la copia de deshacer: la carpeta segura no es de fiar. Mira los errores del registro.' 'ERROR'
        throw (T 'No se guarda la copia de deshacer: la carpeta segura no es de fiar. Mira los errores del registro.')
    }
    # a power loss mid-write must not leave half a file: write a .tmp, then swap it in one step
    $tmp = "$($script:BackupFile).tmp"
    $script:Store | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $tmp -Encoding UTF8
    if (Test-Path -LiteralPath $script:BackupFile) {
        try { [IO.File]::Replace($tmp, $script:BackupFile, "$($script:BackupFile).bak") }
        catch { Move-Item -LiteralPath $tmp -Destination $script:BackupFile -Force }   # file systems without Replace
    }
    else { Move-Item -LiteralPath $tmp -Destination $script:BackupFile }
}
function Get-Backup([string]$Id) { $p = $script:Store.PSObject.Properties[$Id]; if ($p) { $p.Value } else { $null } }
# another panel may have saved backups since this one read them: its entries must not be lost
function Sync-Store {
    if ($script:SecureOk -eq $false -or -not (Test-Path -LiteralPath $script:BackupFile)) { return }
    $now = Read-Store
    if ($script:StoreRead) { $script:Store = $now }
}
function Save-Backup([string]$Id, $Bk) { Sync-Store; $script:Store | Add-Member -NotePropertyName $Id -NotePropertyValue $Bk -Force; Write-Store }
function Remove-Backup([string]$Id) { Sync-Store; $script:Store.PSObject.Properties.Remove($Id); Write-Store }

# Links, pages of Settings, folders, files and programs of the user open through Explorer, which has no administrator rights: opened from here they
# would get the ones of the panel, and what opens a link or a file is chosen in a part of the registry that any program of the user can change.
# -In: in that folder. Explorer takes no working folder in its command line, so its desktop is asked to open it.
function Open-Outside([string]$What, [switch]$Select, [string]$In) {
    if (-not $What -or $What.Contains('"')) { throw "Refused: $What" }
    $me = (Get-Process -Id $PID).SessionId
    # without a desktop, the explorer.exe opened from here would be the desktop, and with administrator rights
    if (-not @(Get-Process -Name explorer -ErrorAction SilentlyContinue | Where-Object SessionId -eq $me).Count) { Write-Log "El Explorador de Windows está cerrado y no se ha podido abrir: $What" 'WARN'; return }
    if ($In) {
        try {
            $windows = [Activator]::CreateInstance([type]::GetTypeFromCLSID('9BA05972-F6A8-11CF-A442-00A0C90A8F39')); $h = 0
            $windows.FindWindowSW(0, $null, 8, [ref]$h, 1).Document.Application.ShellExecute($What, '', $In)   # 8, 1: the desktop, as an object
        }
        catch { Write-Log "No se pudo abrir ${What}: $($_.Exception.Message)" 'WARN' }
        return
    }
    Start-Process -FilePath (Join-Path ([Environment]::GetFolderPath('Windows')) 'explorer.exe') -ArgumentList $(if ($Select) { "/select,`"$What`"" } else { "`"$What`"" })
}

# reopens the panel: with OptiEleven.exe if it is next to it (the release), otherwise with powershell.exe (git checkout)
function Start-Panel([string]$Page, [switch]$Admin) {
    $exe = Join-Path $PSScriptRoot 'OptiEleven.exe'
    $verb = @{}; if ($Admin) { $verb.Verb = 'RunAs' }
    if ($Admin -and $script:UpdateReady -and (Test-OEInstalled $PSScriptRoot) -and (Get-OETask)) { $verb = @{} }   # OptiEleven.exe opens it as administrator without asking
    if (Test-Path -LiteralPath $exe) { Start-Process -FilePath $exe -ArgumentList (@(if (-not $Admin -and -not $script:IsAdmin) { '-Asked' }) + '-Page' + $Page) @verb -ErrorAction Stop }   # -Asked: the user has already said no
    else { Start-Process powershell.exe -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-WindowStyle', 'Hidden', '-File', "`"$PSCommandPath`"", '-Page', $Page) @verb -ErrorAction Stop }
}
function Get-ToolText($Value) {
    # manifest texts: { "es": "...", "en": "..." } (or a plain string). The other languages have them in lang\<code>.json with the rest; if not, English
    if ($null -eq $Value -or $Value -is [string]) { return [string]$Value }
    $x = $Value.$($script:LangCode); if ($x) { return [string]$x }
    $x = T $Value.es
    if ($x -ceq $Value.es -and $Value.en) { $x = $Value.en }
    [string]$x
}
# ============================================================ tweak catalog
# Risk: Seguro (safe) / Moderado (moderate) / Avanzado (advanced)
# Presets: R = Recomendado (removes almost all the junk, without breaking anything used daily)
#          A = Avanzado (Recomendado + things worth understanding first). No preset: manual only.
# Ideas cross-checked with WinUtil (Chris Titus), Win11Debloat (Raphire), Optimizer (hellzerg) and Atlas OS.
$P   = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows'
$CDM = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'
$MM  = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile'

$DebloatApps = @(
    'Microsoft.BingNews', 'Microsoft.BingWeather', 'Microsoft.BingSearch', 'Microsoft.Getstarted',
    'Microsoft.MicrosoftSolitaireCollection', 'Microsoft.WindowsFeedbackHub', 'Clipchamp.Clipchamp',
    'Microsoft.PowerAutomateDesktop', 'Microsoft.Copilot', 'Microsoft.MicrosoftOfficeHub',
    'Microsoft.WindowsMaps', 'Microsoft.549981C3F5F10', 'Microsoft.People',
    'Microsoft.ZuneVideo', 'Microsoft.Windows.DevHome',
    # more Microsoft apps that come preinstalled or arrive with updates
    'Microsoft.WindowsCommunicationsApps', 'Microsoft.SkypeApp', 'Microsoft.MixedReality.Portal', 'Microsoft.Microsoft3DViewer',
    'Microsoft.Print3D', 'Microsoft.MSPaint', 'Microsoft.Office.OneNote', 'Microsoft.Wallet', 'Microsoft.Messaging', 'Microsoft.OneConnect',
    'Microsoft.BingFinance', 'Microsoft.BingSports', 'Microsoft.BingTranslator', 'Microsoft.BingFoodAndDrink', 'Microsoft.BingHealthAndFitness',
    'Microsoft.BingTravel', 'Microsoft.News', 'Microsoft.Windows.Ai.Copilot.Provider',
    'MicrosoftWindows.Client.WebExperience', 'Microsoft.StartExperiencesApp', 'Microsoft.Edge.GameAssist'
    # Not here, on purpose (this tweak removes for every account and can't be undone):
    # Get Help (the Windows troubleshooters open in it), Quick Assist (remote help) and Family (parental controls);
    # Teams (MSTeams is also the work/school one), the new Outlook and To Do, which people use daily, and the
    # sponsored third-party apps (Candy Crush, TikTok, Instagram, Disney+, Duolingo...): a wildcard can't tell
    # an app Windows pushed from one a user installed from the Store on purpose. Those are removed by hand.
)
function Get-AppNames {
    # an error is thrown and not an empty list: "no apps" would show as "already removed"
    if ($script:OtherAccount) { return @(Get-AppxPackage -User $script:OtherAccount -ErrorAction Stop | ForEach-Object Name) }
    @(Get-AppxPackage -ErrorAction SilentlyContinue | ForEach-Object Name)
}
function Get-DebloatPresent([string[]]$List) {
    # names from the list that are still installed (with wildcards). The package list (~200 ms) is read once and kept:
    # the status check sends it to the window, and Invoke-Tweaks / Remove-AppList drop it so decisions read it live.
    if (-not $script:AppxNames) { $script:AppxNames = @(Get-AppNames) }
    # same result as "-like" (case-insensitive wildcards), with plain loops instead of a pipeline inside a pipeline
    @(foreach ($pat in $List) { $w = [Management.Automation.WildcardPattern]::new($pat, 'IgnoreCase'); foreach ($n in $script:AppxNames) { if ($w.IsMatch($n)) { $pat; break } } })
}
function Remove-AppList([string[]]$List) {
    $prov = @(Get-AppxProvisionedPackage -Online -ErrorAction SilentlyContinue)
    foreach ($n in $List) {
        foreach ($x in @(Get-AppxPackage -AllUsers -Name $n -ErrorAction SilentlyContinue)) {
            try { Remove-AppxPackage -Package $x.PackageFullName -AllUsers -ErrorAction Stop; Write-Log "  quitada: $($x.Name)" }
            catch { Write-Log "  no se pudo quitar $($x.Name): $($_.Exception.Message)" 'WARN' }
        }
        foreach ($pk in @($prov | Where-Object DisplayName -like $n)) {
            # if this fails the app comes back for every new account: say so instead of hiding it
            try { Remove-AppxProvisionedPackage -Online -PackageName $pk.PackageName -AllUsers -ErrorAction Stop | Out-Null }
            catch { Write-Log "  no se pudo quitar el paquete aprovisionado $($pk.DisplayName): $($_.Exception.Message)" 'WARN' }
        }
    }
    $script:AppxNames = $null   # the installed apps changed: the next check reads them again
}



# ---------- Advanced latency (ideas from Hone, Atlas and the latency forums)
# Single-value tweaks on the current power plan (plugged in / AC only). Reads the value with powercfg /query:
# the last two 0x... numbers in the output are the AC and DC index, in any language.
function Get-PowerAc([string]$Sub, [string]$Setting) {
    $hex = [regex]::Matches((powercfg /query SCHEME_CURRENT $Sub $Setting | Out-String), '0x([0-9a-fA-F]{8})')
    if ($hex.Count -ge 2) { return [Convert]::ToInt32($hex[$hex.Count - 2].Groups[1].Value, 16) }
    # hidden setting: powercfg doesn't show it; read it from the active plan or, if untouched, from the plan's default
    $scheme = Get-ActiveSchemeGuid
    $u = "HKLM:\SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes\$scheme\$Sub\$Setting"
    try { return [int](Get-ItemProperty $u -Name ACSettingIndex -ErrorAction Stop).ACSettingIndex } catch {}
    $d = "HKLM:\SYSTEM\CurrentControlSet\Control\Power\PowerSettings\$Sub\$Setting\DefaultPowerSchemeValues\$scheme"
    try { return [int](Get-ItemProperty $d -Name ACSettingIndex -ErrorAction Stop).ACSettingIndex } catch {}
    $null
}
function Set-PowerAc([string]$Sub, [string]$Setting, [int]$Value, [string]$Scheme = 'SCHEME_CURRENT') {
    powercfg /setacvalueindex $Scheme $Sub $Setting $Value | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "powercfg no aceptó el valor $Value" }
    powercfg /setactive SCHEME_CURRENT | Out-Null
}
# Power tweaks go to the active plan, but the backup remembers which plan they were made on: on revert they are
# restored on that plan (if it still exists) and on the active one, even if the plan changed in between.
function Restore-PowerAc([string]$Sub, [string]$Setting, [int]$Value, $Bk) {
    if ($Bk -and $Bk.Custom.Scheme -and $Bk.Custom.Scheme -ne (Get-ActiveSchemeGuid)) {
        powercfg /query $Bk.Custom.Scheme $Sub $Setting *> $null
        if ($LASTEXITCODE -eq 0) { Set-PowerAc $Sub $Setting $Value $Bk.Custom.Scheme }
    }
    Set-PowerAc $Sub $Setting $Value
}
# when switching plans (Ultimate), the applied power tweaks are copied to the new plan
function Sync-PowerTweaks {
    foreach ($tw in $Tweaks) {
        if ($tw.Custom -and $tw.Custom.PowerSub -and (Get-Backup $tw.Id)) {
            # if the new plan rejects it, the tweak shows as not applied: say why, so it isn't blamed on Windows
            try { Set-PowerAc $tw.Custom.PowerSub $tw.Custom.PowerSetting $tw.Custom.PowerValue }
            catch { Write-Log "No se pudo copiar el ajuste $($tw.Name) al plan nuevo: $($_.Exception.Message)" 'WARN' }
        }
    }
}
function New-PowerCustom([string]$Sub, [string]$Setting, [int]$Value, [int]$Default) {
    @{
        PowerSub = $Sub; PowerSetting = $Setting; PowerValue = $Value
        Backup = [scriptblock]::Create("@{ Prev = (Get-PowerAc '$Sub' '$Setting'); Scheme = (Get-ActiveSchemeGuid) }")
        Test   = [scriptblock]::Create("param(`$bk) `$v = Get-PowerAc '$Sub' '$Setting'; if (`$null -eq `$v) { `$null } else { `$v -eq $Value }")
        Apply  = [scriptblock]::Create("param(`$bk) Set-PowerAc '$Sub' '$Setting' $Value")
        Revert = [scriptblock]::Create("param(`$bk) `$p = $Default; if (`$bk -and `$null -ne `$bk.Custom.Prev) { `$p = [int]`$bk.Custom.Prev }; Restore-PowerAc '$Sub' '$Setting' `$p `$bk")
        Diff   = [scriptblock]::Create("param(`$bk, `$rev) `$c = Get-PowerAc '$Sub' '$Setting'; `$a = if (`$rev) { if (`$bk -and `$null -ne `$bk.Custom.Prev) { `$bk.Custom.Prev } else { $Default } } else { $Value }; New-DiffLine 'power' 'powercfg AC $($Sub.Substring(0,8))/$($Setting.Substring(0,8))' `"`$c`" `"`$a`"")
    }
}
# Network and GPU keys that depend on the machine
function Get-NicKeys {
    Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces' -ErrorAction SilentlyContinue | Where-Object {
        $p = Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue
        ($p.DhcpIPAddress -and $p.DhcpIPAddress -ne '0.0.0.0') -or ($p.IPAddress -and "$($p.IPAddress)" -ne '0.0.0.0')
    } | ForEach-Object { $_.PSPath -replace '^Microsoft\.PowerShell\.Core\\Registry::HKEY_LOCAL_MACHINE', 'HKLM:' }
}
function Get-GpuMsiKeys {
    # Win32_VideoController instead of Get-PnpDevice: loading the PnpDevice module takes over a second
    if ($null -eq $script:GpuPnpIds) {
        $script:GpuPnpIds = @(Get-CimInstance Win32_VideoController -ErrorAction SilentlyContinue | ForEach-Object PNPDeviceID | Where-Object { $_ -like 'PCI\*' })
    }
    foreach ($id in $script:GpuPnpIds) { "HKLM:\SYSTEM\CurrentControlSet\Enum\$id\Device Parameters\Interrupt Management\MessageSignaledInterruptProperties" }
}
function New-DynRegCustom([string]$KeysFn, [string[]]$Names, [int]$Value) {
    # several DWORD values in keys found at run time (with $KeysFn); saves and restores each one.
    # The blocks are built as text so they can see the script's functions (a closure can't).
    $ns = '@(' + (($Names | ForEach-Object { "'$_'" }) -join ',') + ')'
    @{
        Backup = [scriptblock]::Create("`$out = @(); foreach (`$k in @($KeysFn)) { foreach (`$n in $ns) { `$out += Get-RegState @{ Path = `$k; Name = `$n } } }; @{ States = `$out }")
        Test   = [scriptblock]::Create("param(`$bk) `$ks = @($KeysFn); if (-not `$ks) { return `$null }; foreach (`$k in `$ks) { foreach (`$n in $ns) { if (-not (Test-Reg @{ Path = `$k; Name = `$n; Value = $Value })) { return `$false } } }; `$true")
        # a key that appeared after the first apply (new network card, VPN, GPU) gets its state added to the backup
        # before it is written, so undo restores it too (Invoke-ApplyTweak saves the backup again after Apply)
        Apply  = [scriptblock]::Create("param(`$bk) `$have = @{}; if (`$bk -and `$bk.Custom) { foreach (`$s in @(`$bk.Custom.States)) { if (`$s) { `$have[`"`$(`$s.Path)|`$(`$s.Name)`"] = `$true } } }; foreach (`$k in @($KeysFn)) { foreach (`$n in $ns) { if (`$bk -and `$bk.Custom -and -not `$have[`"`$k|`$n`"]) { `$bk.Custom.States = @(@(`$bk.Custom.States | Where-Object { `$_ }) + @(Get-RegState @{ Path = `$k; Name = `$n })); `$have[`"`$k|`$n`"] = `$true }; Set-RegValue `$k `$n $Value 'DWord' } }")
        Diff   = [scriptblock]::Create("param(`$bk, `$rev) foreach (`$k in @($KeysFn)) { foreach (`$n in $ns) { `$s = Get-RegState @{ Path = `$k; Name = `$n }; `$o = if (`$bk) { @(`$bk.Custom.States) | Where-Object { `$_.Path -eq `$k -and `$_.Name -eq `$n } | Select-Object -First 1 }; `$a = if (`$rev) { Format-RegState `$o } else { '$Value (DWord)' }; New-DiffLine 'reg' ((Get-ShortKey `$k) + '\' + `$n) (Format-RegState `$s) `$a } }")
        Revert = [scriptblock]::Create("param(`$bk) if (`$bk -and `$bk.Custom.States) { foreach (`$s in `$bk.Custom.States) { if (`$s.Exists) { Set-RegValue `$s.Path `$s.Name `$s.Value `$s.Kind } else { Remove-RegValue `$s.Path `$s.Name } } } else { foreach (`$k in @($KeysFn)) { foreach (`$n in $ns) { Remove-RegValue `$k `$n } } }")
    }
}



# ---------- more Windows 11 junk (what the well-known optimizers remove)
function Get-EdgeSetup {
    Get-ChildItem "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\*\Installer\setup.exe", "$env:ProgramFiles\Microsoft\Edge\Application\*\Installer\setup.exe" -ErrorAction SilentlyContinue |
        Sort-Object FullName -Descending | Select-Object -First 1
}
$EdgePol = 'HKLM:\SOFTWARE\Policies\Microsoft\Edge'
$XboxApps = @('Microsoft.GamingApp', 'Microsoft.XboxApp', 'Microsoft.XboxGamingOverlay', 'Microsoft.XboxSpeechToTextOverlay', 'Microsoft.Xbox.TCUI', 'Microsoft.XboxGameCallableUI')
# without Game Bar, Windows asks for an app to open 'ms-gamingoverlay' when a game starts, unless capture is off. It is a tweak
# of its own (app-xbox is not undoable, so it keeps no backup); app-xbox applies and reverts it too. Its "order" goes before
# app-xbox: reverting both must restore the saved value first, not find it already used.
function Get-XboxPopupTweak { $Tweaks | Where-Object { $_.Id -eq 'app-xbox-popup' } | Select-Object -First 1 }
function Set-XboxPopupFix {
    $fix = Get-XboxPopupTweak
    if (-not $fix -or (Test-Tweak $fix)) { return }
    # the apps are already gone: a failure here is a warning, not a failed removal
    try { $chg = Get-ChangeList $fix $false; Invoke-ApplyTweak $fix; Add-History 'tweak' 'apply' '' $fix.Id $true $chg }
    catch { Write-Log "No se pudo evitar el aviso de ms-gamingoverlay: $($_.Exception.Message)" 'WARN' }
}
function Undo-XboxPopupFix {
    $fix = Get-XboxPopupTweak
    if (-not $fix -or -not (Get-Backup $fix.Id)) { return }
    $chg = Get-ChangeList $fix $true; Invoke-RevertTweak $fix; Add-History 'tweak' 'revert' '' $fix.Id $true $chg
}
$PhoneApps = @('Microsoft.YourPhone', 'MicrosoftWindows.CrossDevice')
# Why OneDrive can't be removed now ('' when it can): without it, a file that is only in the cloud can no longer be opened from this PC,
# and a Desktop or Documents that lives inside its folder stops syncing without notice. What can't be checked counts as a reason.
function Get-OneDriveBlock([string[]]$Roots, [string[]]$Folders) {
    foreach ($r in @($Roots | Where-Object { $_ } | ForEach-Object { $_.TrimEnd('\') } | Select-Object -Unique)) {
        if (-not [IO.Directory]::Exists($r)) { continue }
        foreach ($f in $Folders) { if ("$f\" -like "$([Management.Automation.WildcardPattern]::Escape($r))\*") { return (T 'El Escritorio, Documentos o Imágenes están dentro de OneDrive. Antes, en OneDrive > Configuración > Copia de seguridad, deja de guardarlos allí.') } }
        try {   # Offline, RecallOnOpen, RecallOnDataAccess: reading the attributes downloads nothing
            foreach ($i in [IO.DirectoryInfo]::new($r).EnumerateFiles('*', 'AllDirectories')) { if ([int]$i.Attributes -band 0x441000) { return (T 'Hay archivos de OneDrive que solo están en la nube. Antes, en su carpeta, elige «Mantener siempre en este dispositivo» y espera a que se descarguen.') } }
        } catch { return (T 'No se ha podido comprobar si todos los archivos de OneDrive están en este PC, así que no se quita.') }
    }
    ''
}
# One key of the "Key=Value;" list where Windows keeps its graphics options for all apps (Settings > System > Display > Graphics).
# The other keys (Auto HDR, variable refresh rate) stay as they are. $null: the key is not there.
$DxGlobal = @{ Path = 'HKCU:\Software\Microsoft\DirectX\UserGpuPreferences'; Name = 'DirectXUserGlobalSettings' }
function Get-DxOption([string]$Key) { if ("$((Get-RegState $DxGlobal).Value)" -match "(?:^|;)\s*$Key=([^;]*)") { $Matches[1] } }
function Set-DxOption([string]$Key, $Value) {
    $keep = @("$((Get-RegState $DxGlobal).Value)" -split ';' | Where-Object { $_.Trim() -and $_ -notmatch "^\s*$Key=" })
    if ($null -ne $Value) { $keep += "$Key=$Value" }
    if ($keep.Count) { Set-RegValue $DxGlobal.Path $DxGlobal.Name (($keep -join ';') + ';') 'String' } else { Remove-RegValue $DxGlobal.Path $DxGlobal.Name }
}
# old optional components: capability name and the file that shows whether it is still installed
$OldCapabilities = @(
    @{ Cap = 'App.StepsRecorder*';             File = "$env:SystemRoot\System32\psr.exe" }
    @{ Cap = 'Microsoft.Windows.WordPad*';     File = "$env:ProgramFiles\Windows NT\Accessories\wordpad.exe" }
    @{ Cap = 'Media.WindowsMediaPlayer*';      File = "$env:ProgramFiles\Windows Media Player\wmplayer.exe" }
    @{ Cap = 'MathRecognizer*';                File = "$env:CommonProgramFiles\Microsoft Shared\Ink\mip.exe" }
)

# Each tweak is tools\tweaks\<category>\<id>.tweak.json; if it needs its own code, <id>.tweak.ps1 next to it (set by "script").
# They are converted to the shape the engine uses (Reg / Svc / Task / Custom), so apply, test and revert don't change.
$TweakRisk = @{ safe = 'Seguro'; moderate = 'Moderado'; advanced = 'Avanzado' }
$TweakPresets = @{ recommended = 'R'; advanced = 'A'; competitive = 'C' }
# -CodeLater leaves out the code of the ones that have it (.Script says which file): Import-TweakCode reads it.
function Import-Tweaks([string]$Dir, [switch]$CodeLater) {
    $seen = @{}
    $list = foreach ($f in Get-ChildItem -LiteralPath $Dir -Filter '*.tweak.json' -Recurse -ErrorAction SilentlyContinue) {
        try {
            $j = [IO.File]::ReadAllText($f.FullName, [Text.Encoding]::UTF8) | ConvertFrom-Json
            # plain loops here: with 60 files, a pipeline per list adds up at every start
            $miss = @(foreach ($k in 'id', 'kind', 'category', 'order', 'name', 'summary', 'risk', 'presets', 'reversible', 'undo', 'actions') { if ($null -eq $j.$k) { $k } })
            if ($miss.Count) { throw "faltan $($miss -join ', ')" }
            if (-not $TweakRisk.ContainsKey([string]$j.risk)) { throw "riesgo desconocido: $($j.risk)" }
            if ($seen.ContainsKey($j.id)) { throw "id repetido: $($j.id)" }
            $seen[$j.id] = $true
            $tw = @{ Id = $j.id; Cat = $j.category; Risk = $TweakRisk[[string]$j.risk]; Name = (Get-ToolText $j.name); Desc = (Get-ToolText $j.summary)
                     Presets = @(foreach ($x in $j.presets) { $TweakPresets[[string]$x] }); Also = "$($j.name.es) $($j.name.en) $($j.keywords)" }   # Also: for the search, in both languages
            if ($j.details) { $tw.Detail = (Get-ToolText $j.details) }   # the long text, for "More info"
            if ($j.reboot) { $tw.Reboot = $true }
            if (-not $j.reversible) { $tw.Irreversible = $true }
            # "retired": it no longer earns its place. Only who has it applied sees it, to undo it, with the reason instead of its text
            if ($j.retired) { $tw.Retired = $true; $tw.Desc = $tw.Detail = "$(T 'Retirado:') $(if ($j.retiredWhy) { Get-ToolText $j.retiredWhy })" }
            $reg = @(foreach ($a in $j.actions) { if ($a.registry -and -not $a.undoOnly) { RegV $a.registry $a.name $a.value $a.type $a.default } })
            $svc = @(foreach ($a in $j.actions) { if ($a.service -and -not $a.undoOnly) { SvcV $a.service $a.startup $a.default } })
            $task = @(foreach ($a in $j.actions) { if ($a.task -and -not $a.undoOnly) { [string]$a.task } })
            # "undoOnly": an older version changed it and this one doesn't. A backup from then still puts it back
            if (@($j.actions | Where-Object { $_.undoOnly }).Count) {
                $tw.Old = @{ Reg  = @(foreach ($a in $j.actions) { if ($a.registry -and $a.undoOnly) { RegV $a.registry $a.name $a.value $a.type $a.default } })
                             Svc  = @(foreach ($a in $j.actions) { if ($a.service -and $a.undoOnly) { SvcV $a.service $a.startup $a.default } })
                             Task = @(foreach ($a in $j.actions) { if ($a.task -and $a.undoOnly) { [string]$a.task } }) }
            }
            if ($reg.Count) { $tw.Reg = $reg }
            if ($svc.Count) { $tw.Svc = $svc }
            if ($task.Count) { $tw.Task = $task }
            if ($j.script) {
                if ([string]$j.script -notmatch '\A[\w.-]+\.ps1\z') { throw "script no válido: $($j.script)" }   # only a file next to the .json, no paths
                if ($CodeLater) { $tw.Script = Join-Path $f.DirectoryName $j.script } else { $tw.Custom = . (Join-Path $f.DirectoryName $j.script) }
            }
            # changes something that is only of one account: see Get-OtherAccount
            if (($tw.Custom -and $tw.Custom.PerUser) -or @(foreach ($r in $reg) { if ($r.Path -like 'HKCU:*') { 1 } }).Count) { $tw.PerUser = $true }
            [pscustomobject]@{ Order = [int]$j.order; Tweak = $tw }
        } catch { Write-Log "Ajuste no cargado ($($f.Name)): $($_.Exception.Message)" 'WARN' }   # one broken tweak doesn't take down the rest
    }
    @($list | Sort-Object Order | ForEach-Object { $_.Tweak })
}
function Import-TweakCode {
    foreach ($tw in @($AllTweaks | Where-Object { $_.Script })) {
        try { $tw.Custom = . $tw.Script; $tw.Remove('Script') }
        catch { Write-Log "Ajuste no cargado ($($tw.Id)): $($_.Exception.Message)" 'WARN'; $script:AllTweaks = @($AllTweaks | Where-Object { $_.Id -ne $tw.Id }); $script:Tweaks = @($Tweaks | Where-Object { $_.Id -ne $tw.Id }) }
    }
}
# The window only needs that code to say what a tweak changes, and it is half of the time that reading them takes: it goes after the first
# drawing (Add-Later). Everything that checks or changes the PC reads it here, as always, because it runs in a process or a runspace of its own.
# With another account (Get-OtherAccount), that code also says which tweaks are not of this one, so the window reads it before too.
$AllTweaks = Import-Tweaks (Join-Path $PSScriptRoot 'tools\tweaks') -CodeLater:(-not ($script:OtherAccount -or $NoGui -or $Status -or $StatusData -or $PanelJob -or $QuickBoost -or $Preset -or $Config))
# the catalog of this PC: a retired tweak is in it only while there is something to undo
function Select-LiveTweaks($List) { @($List | Where-Object { -not $_.Retired -or (Get-Backup $_.Id) }) }
$Tweaks = Select-LiveTweaks $AllTweaks

# what was applied with v1 is already in backup.json (same file and format), so it can be undone the same way;
# the first time it is also added to the history, with the date it was applied
if ($script:Store -and -not $StatusData -and -not $PanelJob -and -not @(@($script:HistoryFile) + $script:HistoryMore | Where-Object { Test-Path -LiteralPath $_ -ErrorAction SilentlyContinue }).Count) {
    $known = @($AllTweaks | ForEach-Object { $_.Id })
    foreach ($p in @($script:Store.PSObject.Properties | Where-Object { $known -contains $_.Name } | Sort-Object { [string]$_.Value.Time })) {
        Add-History 'tweak' 'apply' 'Aplicado con una versión anterior' $p.Name $true $null '' ([string]$p.Value.Time)
    }
}

# icon for each tweak (names from assets\icons.json)
$TweakIcons = @{
    'priv-telemetry' = 'broadcast'; 'priv-ads' = 'megaphone'; 'priv-ai' = 'eye-slash'; 'priv-activity' = 'clock-counter-clockwise'; 'priv-bing' = 'magnifying-glass'; 'priv-widgets' = 'newspaper'
    'svc-telemetry' = 'bug'; 'svc-misc' = 'gear-six'; 'svc-sysmain' = 'hard-drives'; 'svc-search' = 'files'; 'svc-print' = 'printer'; 'svc-geo' = 'map-pin'; 'svc-xbox' = 'headset'
    'perf-powermode' = 'gauge'; 'perf-ultimate' = 'fire'; 'perf-mmcss' = 'speaker-high'; 'perf-netthrottle' = 'arrows-down-up'; 'perf-bgapps' = 'app-window'
    'perf-faststartup' = 'power'; 'perf-visual' = 'magic-wand'; 'perf-vbs' = 'shield-slash'; 'perf-startupdelay' = 'timer'
    'game-mode' = 'game-controller'; 'game-hags' = 'graphics-card'; 'game-dvr' = 'record'; 'game-mouse' = 'mouse'; 'game-sticky' = 'keyboard'; 'game-windowed' = 'app-window'
    'wu-noreboot' = 'arrows-clockwise'; 'wu-activehours' = 'arrows-clockwise'; 'wu-delivery' = 'share-network'; 'wu-drivers' = 'circuitry'; 'wu-feature' = 'calendar-x'
    'ui-ext' = 'file-text'; 'ui-context' = 'list-dashes'; 'ui-endtask' = 'x-square'
    'app-debloat' = 'trash'; 'app-onedrive' = 'cloud-slash'
    'priv-input' = 'microphone-slash'; 'priv-feedback' = 'chat-circle-dots'; 'priv-edge' = 'browser'; 'priv-office' = 'microsoft-word-logo'
    'priv-devtools' = 'terminal-window'; 'priv-findmy' = 'crosshair'; 'svc-manual' = 'toggle-left'; 'svc-diag' = 'stethoscope'; 'svc-netdisc' = 'devices'
    'svc-iphelper' = 'globe-simple'; 'perf-hibernate' = 'moon-stars'; 'ui-spotlight' = 'sun-horizon'; 'ui-taskbar' = 'layout'
    'app-phonelink' = 'device-mobile'; 'app-capabilities' = 'puzzle-piece'; 'app-xbox' = 'game-controller'; 'app-xbox-popup' = 'monitor-play'; 'app-edge' = 'x-circle'
    'lat-priosep' = 'ranking'; 'lat-usb' = 'usb'; 'lat-pcie' = 'plugs-connected'; 'lat-cores' = 'cpu'; 'lat-nagle' = 'network'; 'lat-msi' = 'lightning'; 'lat-memcomp' = 'arrows-in'
}

# ---------- profiles (export / import the selection)
function Export-Profile([string]$Path, [string[]]$Ids) {
    [pscustomobject]@{ app = 'OptiEleven'; version = 1; creado = (Get-Date).ToString('s'); ajustes = @($Ids) } |
        ConvertTo-Json -Depth 3 | Set-Content -LiteralPath $Path -Encoding UTF8
}
function Import-Profile([string]$Path) {
    $j = Get-Content -LiteralPath $Path -Raw -Encoding UTF8 | ConvertFrom-Json
    if (-not $j.ajustes) { throw 'El archivo no es un perfil de OptiEleven.' }
    $known = @($Tweaks | ForEach-Object { $_.Id })
    foreach ($t in $AllTweaks) { if ($t.Retired -and $known -notcontains $t.Id -and $j.ajustes -contains $t.Id) { Write-Log "Retirado, no se aplica: $($t.Name)" 'WARN' } }
    @($j.ajustes | Where-Object { $known -contains $_ })
}

# ============================================================ engine
function Test-Tweak($t) {
    if ($script:OtherAccount -and $t.PerUser) { return $null }   # it would read the settings of another account
    $bk = Get-Backup $t.Id
    if ($t.Retired) { return [bool]$bk }   # applied while there is something to undo, even if Windows changed part of it back
    $checks = New-Object System.Collections.Generic.List[bool]
    foreach ($r in @($t.Reg))  { if ($r) { $checks.Add([bool](Test-Reg $r)) } }
    foreach ($s in @($t.Svc))  { if ($s) { $st = Get-SvcState $s.Name; if ($st) { $checks.Add([bool]($st.Start -eq (Get-StartCode $s.Start))) } } }
    foreach ($x in @($t.Task)) { if ($x) { $st = Get-TaskState $x; if ($st) { $checks.Add([bool](-not $st.Enabled)) } } }
    if ($t.Custom -and $t.Custom.Test) { $checks.Add([bool](& $t.Custom.Test $bk)) }
    if ($checks.Count -eq 0) { return $null }
    return -not ($checks -contains $false)
}

function Invoke-ApplyTweak($t) {
    if ($script:OtherAccount -and $t.PerUser) { throw (T $OtherAccountWhy) }
    $bk = Get-Backup $t.Id
    if (-not $bk) {
        $regs = @(); $svcs = @(); $tasks = @()
        foreach ($r in @($t.Reg))  { if ($r) { $regs += Get-RegState $r } }
        foreach ($s in @($t.Svc))  { if ($s) { $st = Get-SvcState $s.Name; if ($st) { $svcs += $st } } }
        foreach ($x in @($t.Task)) { if ($x) { $st = Get-TaskState $x; if ($st) { $tasks += $st } } }
        $custom = $null
        if ($t.Custom -and $t.Custom.Backup) { $custom = & $t.Custom.Backup }
        $bk = [pscustomobject]@{ Time = (Get-Date).ToString('s'); Reg = $regs; Svc = $svcs; Task = $tasks; Custom = $custom }
        if (-not $t.Irreversible) { Save-Backup $t.Id $bk }
    }
    foreach ($r in @($t.Reg))  { if ($r) { Set-RegValue $r.Path $r.Name $r.Value $r.Kind } }
    foreach ($s in @($t.Svc))  { if ($s) { Set-SvcStart $s.Name (Get-StartCode $s.Start) ($s.Start -eq 'Delayed') } }
    foreach ($x in @($t.Task)) { if ($x) { Set-TaskEnabled $x $false } }
    if ($t.Custom -and $t.Custom.Apply) {
        # Apply may have saved data (e.g. the GUID it created, a new key's state): kept even if it fails halfway
        try { & $t.Custom.Apply $bk }
        finally { if (-not $t.Irreversible) { Save-Backup $t.Id $bk } }
    }
}

# Revert writes only what this tweak's apply step can write (its own values, services and tasks); anything else
# in backup.json (edited by hand, or by someone else) is skipped with a warning.
function Get-AllowedBackup($t, $bk) {
    $reg = @{}; foreach ($r in @($t.Reg) + @($t.Old.Reg)) { if ($r) { $reg["$($r.Path)|$($r.Name)"] = $true } }
    $svc = @{}; foreach ($s in @($t.Svc) + @($t.Old.Svc)) { if ($s) { $svc[[string]$s.Name] = $true } }
    $task = @{}; foreach ($x in @($t.Task) + @($t.Old.Task)) { if ($x) { $task[[string]$x] = $true } }
    $ok = [pscustomobject]@{ Reg = @(); Svc = @(); Task = @() }
    foreach ($s in @($bk.Reg)) {
        if (-not $s) { continue }
        if ($reg["$($s.Path)|$($s.Name)"]) { $ok.Reg += $s } else { Write-Log "Copia de deshacer: se ignora $($s.Path)\$($s.Name), que este ajuste no cambia" 'WARN' }
    }
    foreach ($s in @($bk.Svc)) {
        if (-not $s) { continue }
        if (-not $svc[[string]$s.Name]) { Write-Log "Copia de deshacer: se ignora el servicio $($s.Name), que este ajuste no cambia" 'WARN'; continue }
        $n = 0; if ([int]::TryParse("$($s.Start)", [ref]$n) -and $n -ge 2 -and $n -le 4) { $ok.Svc += $s }   # only start types the panel sets
    }
    foreach ($s in @($bk.Task)) {
        if (-not $s) { continue }
        if ($task[[string]$s.Task]) { $ok.Task += $s } else { Write-Log "Copia de deshacer: se ignora la tarea $($s.Task), que este ajuste no cambia" 'WARN' }
    }
    $ok
}

function Invoke-RevertTweak($t) {
    if ($script:OtherAccount -and $t.PerUser) { throw (T $OtherAccountWhy) }   # before anything: its undo copy has to stay for the right account
    # without the backups, "revert" would write the Windows defaults over what the user had
    if ($script:SecureOk -eq $false) { throw (T 'La carpeta segura de OptiEleven no es de fiar: esta acción no se puede hacer ahora. Mira Actividad (activa «Mostrar detalles técnicos»).') }
    $bk = Get-Backup $t.Id
    # its original values may be in the old folder that is not used: do not write the defaults over that
    if (-not $bk -and $script:OldSecureNote) { throw (T $script:OldSecureNote) }
    if ($t.Custom -and $t.Custom.Revert) { & $t.Custom.Revert $bk }
    if ($bk) {
        $ok = Get-AllowedBackup $t $bk
        foreach ($s in @($ok.Reg))  { if ($s) { if ($s.Exists) { Set-RegValue $s.Path $s.Name $s.Value $s.Kind } else { Remove-RegValue $s.Path $s.Name } } }
        foreach ($s in @($ok.Svc))  { if ($s) { Set-SvcStart $s.Name ([int]$s.Start) ([bool]$s.Delayed) } }
        foreach ($s in @($ok.Task)) { if ($s -and $s.Enabled) { Set-TaskEnabled $s.Task $true } }
        Remove-Backup $t.Id
    }
    else {
        # no backup (applied outside the panel): go back to the Windows defaults
        foreach ($r in @($t.Reg))  { if ($r) { if ($null -ne $r.Default) { Set-RegValue $r.Path $r.Name $r.Default $r.Kind } else { Remove-RegValue $r.Path $r.Name } } }
        foreach ($s in @($t.Svc))  { if ($s) { Set-SvcStart $s.Name (Get-StartCode $s.Default) ($s.Default -eq 'Delayed') } }
        foreach ($x in @($t.Task)) { if ($x) { Set-TaskEnabled $x $true } }
    }
}

function New-RestorePoint {
    $k = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore'
    $set = $false
    try {
        Enable-ComputerRestore -Drive "$env:SystemDrive\" -ErrorAction SilentlyContinue
        $old = (Get-ItemProperty $k -Name SystemRestorePointCreationFrequency -ErrorAction SilentlyContinue).SystemRestorePointCreationFrequency
        Set-ItemProperty $k -Name SystemRestorePointCreationFrequency -Value 0 -Type DWord
        $set = $true
        Write-Log 'Creando punto de restauración (puede tardar un minuto)...'
        Checkpoint-Computer -Description 'OptiEleven' -RestorePointType MODIFY_SETTINGS
        Write-Log 'Punto de restauración creado.' 'OK'
        return $true
    }
    catch { Write-Log "No se pudo crear el punto de restauración: $($_.Exception.Message)" 'ERROR'; return $false }
    finally {
        # the 24-hour limit comes back even if Checkpoint-Computer failed
        if ($set) {
            try {
                if ($null -eq $old) { Remove-ItemProperty $k -Name SystemRestorePointCreationFrequency -ErrorAction Stop }
                else { Set-ItemProperty $k -Name SystemRestorePointCreationFrequency -Value $old -Type DWord -ErrorAction Stop }
            } catch { Write-Log "No se pudo restaurar SystemRestorePointCreationFrequency: $($_.Exception.Message)" 'WARN' }
        }
    }
}

function Invoke-Tweaks($List, [string]$Mode) {
    Sync-Store
    $script:AppxNames = $null   # "already applied?" reads the installed apps live, not the list cached for the detail view
    $reboot = $false; $ok = 0; $fail = 0
    $i = 0
    foreach ($t in $List) {
        $chg = $null; Set-JobStage $t.Name ($i++ / @($List).Count)
        try {
            if ($Mode -eq 'Apply') {
                if ((Test-Tweak $t) -eq $true) { Write-Log "Ya aplicado: $($t.Name)"; continue }
                if ($t.Retired) { Write-Log "Retirado, no se aplica: $($t.Name)" 'WARN'; continue }
                Write-Log "Aplicando: $($t.Name)"
                $chg = Get-ChangeList $t $false
                Invoke-ApplyTweak $t
            }
            elseif ($t.Irreversible) {
                # nothing comes back: its Revert only cleans what it can and explains; not counted nor logged as a revert
                if ($t.Custom -and $t.Custom.Revert) { & $t.Custom.Revert (Get-Backup $t.Id) }
                Write-Log "No se puede deshacer desde el panel: $($t.Name)" 'WARN'
                continue
            }
            else {
                Write-Log "Revirtiendo: $($t.Name)"
                $chg = Get-ChangeList $t $true
                Invoke-RevertTweak $t
            }
            $ok++; if ($t.Reboot) { $reboot = $true }
            Add-History 'tweak' $Mode.ToLower() '' $t.Id $true $chg
        }
        catch { $fail++; Write-Log "$($t.Name): $($_.Exception.Message)" 'ERROR'; Add-History 'tweak' $Mode.ToLower() '' $t.Id $false $chg $_.Exception.Message }
    }
    Write-Log ("Terminado: {0} correctos, {1} con error." -f $ok, $fail) $(if ($fail) { 'WARN' } else { 'OK' })   # not green when something failed
    $script:LastTweakFail = $fail   # for the Apply button's warning
    return $reboot
}

# the changes of the Apply button and of undo in History, as a job: what to apply and what to revert, by id
function Invoke-TweakChanges([string[]]$Apply, [string[]]$Revert) {
    $reboot = $false; $fails = 0
    foreach ($x in @(@('Apply', $Apply), @('Revert', $Revert))) {
        $list = @($Tweaks | Where-Object { $x[1] -contains $_.Id })
        if (-not $list.Count) { continue }
        if (Invoke-Tweaks $list $x[0]) { $reboot = $true }
        $fails += $script:LastTweakFail
    }
    [pscustomobject]@{ Reboot = $reboot; Fails = $fails }
}
function Restart-Explorer {
    Write-Log 'Reiniciando el Explorador...'
    Stop-Process -Name explorer -Force -ErrorAction SilentlyContinue
    # Windows restarts it on its own; starting it from here (elevated) would give a desktop with administrator rights
    for ($i = 0; $i -lt 40 -and -not (Get-Process explorer -ErrorAction SilentlyContinue); $i++) { Start-Sleep -Milliseconds 250 }
    # (nor with another account, which would give the desktop of that account)
    if (-not $script:OtherAccount -and -not (Get-Process explorer -ErrorAction SilentlyContinue)) { runas /trustlevel:0x20000 explorer.exe }
}

# ============================================================ diff: exactly what each tweak touches
$StartNames = @{ 2 = 'auto'; 3 = 'manual'; 4 = 'disabled' }
function Format-RegState($s) { if (-not $s -or -not $s.Exists) { '(no existe)' } else { "$($s.Value) ($($s.Kind))" } }
function Format-SvcState($s) { if (-not $s) { '(no existe)' } elseif ($s.Start -eq 2 -and $s.Delayed) { 'auto (retrasado)' } else { $StartNames[[int]$s.Start] } }
function Get-ShortKey([string]$p) {
    $p -replace '^HKLM:\\SOFTWARE\\Policies\\Microsoft\\', 'HKLM\Policies\' -replace '^HKCU:\\Software\\Policies\\Microsoft\\', 'HKCU\Policies\' `
       -replace '^HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\', 'HKLM\...\CurrentVersion\' -replace '^HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\', 'HKCU\...\CurrentVersion\' `
       -replace '^HKLM:\\SYSTEM\\CurrentControlSet\\', 'HKLM\SYSTEM\CCS\' -replace '^HKLM:', 'HKLM' -replace '^HKCU:', 'HKCU'
}
# what will actually change, for the history (only the lines that change)
function Get-ChangeList($t, [bool]$Revert) {
    # through a variable: Get-TweakDiff gives its list as one object, and a pipeline would look at all its lines as if they were one
    try { $d = Get-TweakDiff $t $Revert; @($d | Where-Object { -not $_.Same } | ForEach-Object { [ordered]@{ what = $_.Target; before = $_.Before; after = $_.After } }) } catch { $null }
}
function New-DiffLine([string]$Kind, [string]$Target, [string]$Before, [string]$After) {
    [pscustomobject]@{ Kind = $Kind; Target = $Target; Before = $Before; After = $After; Same = ($Before -eq $After) }
}
# $Revert: $true = show what will happen on revert (from the backup or the Windows defaults)
function Get-TweakDiff($t, [bool]$Revert) {
    if ($script:OtherAccount -and $t.PerUser) { return }
    $bk = Get-Backup $t.Id
    $out = New-Object System.Collections.Generic.List[object]
    # what only an older version changed counts if this backup has it
    $old = @{ Reg = @(); Svc = @(); Task = @() }
    if ($Revert -and $bk -and $t.Old) {
        $old.Reg  = @(foreach ($r in $t.Old.Reg)  { if (@($bk.Reg)  | Where-Object { $_.Path -eq $r.Path -and $_.Name -eq $r.Name }) { $r } })
        $old.Svc  = @(foreach ($s in $t.Old.Svc)  { if (@($bk.Svc)  | Where-Object { $_.Name -eq $s.Name }) { $s } })
        $old.Task = @(foreach ($x in $t.Old.Task) { if (@($bk.Task) | Where-Object { $_.Task -eq $x }) { $x } })
    }
    foreach ($r in @($t.Reg) + $old.Reg) {
        if (-not $r) { continue }
        $now = Format-RegState (Get-RegState $r)
        if ($Revert) {
            $orig = if ($bk) { @($bk.Reg) | Where-Object { $_.Path -eq $r.Path -and $_.Name -eq $r.Name } | Select-Object -First 1 }
            $then = if ($orig) { Format-RegState $orig } elseif ($null -ne $r.Default) { "$($r.Default) ($($r.Kind))" } else { '(no existe)' }
        }
        else { $then = "$($r.Value) ($($r.Kind))" }
        $out.Add((New-DiffLine 'reg' "$(Get-ShortKey $r.Path)\$($r.Name)" $now $then))
    }
    foreach ($s in @($t.Svc) + $old.Svc) {
        if (-not $s) { continue }
        $cur = Get-SvcState $s.Name
        if (-not $cur) { continue }   # the service doesn't exist in this Windows version
        $now = Format-SvcState $cur
        if ($Revert) {
            $orig = if ($bk) { @($bk.Svc) | Where-Object { $_.Name -eq $s.Name } | Select-Object -First 1 }
            $then = if ($orig) { Format-SvcState $orig } else { @{ Auto = 'auto'; Delayed = 'auto (retrasado)'; Manual = 'manual'; Disabled = 'disabled' }[$s.Default] }
        }
        else { $then = $StartNames[(Get-StartCode $s.Start)] }
        $out.Add((New-DiffLine 'svc' "servicio $($s.Name)" $now $then))
    }
    foreach ($x in @($t.Task) + $old.Task) {
        if (-not $x) { continue }
        $cur = Get-TaskState $x
        if (-not $cur) { continue }
        $now = if ($cur.Enabled) { 'activa' } else { 'desactivada' }
        $then = if ($Revert) { if ($bk) { $o = @($bk.Task) | Where-Object { $_.Task -eq $x } | Select-Object -First 1; if ($o -and -not $o.Enabled) { 'desactivada' } else { 'activa' } } else { 'activa' } } else { 'desactivada' }
        $out.Add((New-DiffLine 'task' "tarea $($x -replace '^\\Microsoft\\Windows\\', '')" $now $then))
    }
    if ($t.Custom) {
        $fn = $CustomDiff[$t.Id]
        if (-not $fn -and $t.Custom.Diff) { $fn = $t.Custom.Diff }
        if ($fn) { foreach ($l in @(& $fn $bk $Revert)) { if ($l) { $out.Add($l) } } }
        else { $out.Add((New-DiffLine 'custom' 'acción a medida' '' 'ver la descripción')) }
    }
    $arr = New-Object object[] $out.Count   # plain array: @() over List[object] fails in PowerShell 5.1
    for ($i = 0; $i -lt $out.Count; $i++) { $arr[$i] = $out[$i] }
    , $arr
}
# diffs of the custom tweaks
$OverlayNames = @{ 'ded574b5-45a0-4f42-8737-46345c09c238' = 'máximo rendimiento'; '00000000-0000-0000-0000-000000000000' = 'equilibrado'; '961cc777-2547-4f9d-8174-7d86181b8a7a' = 'máxima eficiencia' }
function Get-AppDiff([string[]]$List, [bool]$Revert) {
    $present = Get-DebloatPresent $List
    if (-not $present) { return , (New-DiffLine 'app' "$($List.Count) paquetes de la lista" 'ninguno instalado' 'ninguno instalado') }
    foreach ($n in $present) { New-DiffLine 'app' "appx $n" 'instalada' $(if ($Revert) { 'instalada (sin cambios)' } else { 'eliminada' }) }
}
$CustomDiff = @{
    'perf-powermode' = { param($bk, $rev) $g = Get-OverlayGuid; $n = $OverlayNames[$g]; if (-not $n) { $n = $g }
                         New-DiffLine 'power' 'modo de energía (powrprof overlay)' $n $(if ($rev) { if ($bk -and $bk.Custom.Prev) { $OverlayNames[$bk.Custom.Prev] } else { 'equilibrado' } } else { 'máximo rendimiento' }) }
    'perf-ultimate'  = { param($bk, $rev) $now = if ((powercfg /getactivescheme) -match '\((.+)\)') { $Matches[1] } else { '?' }
                         New-DiffLine 'power' 'plan de energía activo' $now $(if ($rev) { 'el plan anterior' } else { 'Rendimiento máximo (copia de e9a42b02...)' }) }
    'ui-context'     = { param($bk, $rev) $e = Test-Path 'HKCU:\Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32'
                         New-DiffLine 'reg' 'HKCU\Software\Classes\CLSID\{86ca1aa0...}\InprocServer32' $(if ($e) { "'' (REG_SZ)" } else { '(no existe)' }) $(if ($rev) { '(no existe)' } else { "'' (REG_SZ)" }) }
    'app-debloat'    = { param($bk, $rev) Get-AppDiff $DebloatApps $rev }
    'app-phonelink'  = { param($bk, $rev) Get-AppDiff $PhoneApps $rev }
    'app-xbox'       = { param($bk, $rev) Get-AppDiff $XboxApps $rev
                         $fix = Get-XboxPopupTweak; if ($fix -and (-not $rev -or (Get-Backup $fix.Id))) { (Get-TweakDiff $fix $rev) } }
    'app-onedrive'   = { param($bk, $rev) $e = (Test-Path "$env:LOCALAPPDATA\Microsoft\OneDrive\OneDrive.exe") -or (Test-Path "$env:ProgramFiles\Microsoft OneDrive\OneDrive.exe")
                         New-DiffLine 'app' 'winget Microsoft.OneDrive' $(if ($e) { 'instalado' } else { 'no instalado' }) $(if ($rev) { $(if ($e) { 'instalado' } else { 'no instalado' }) } else { 'desinstalado' }) }
    'app-edge'       = { param($bk, $rev) $e = Test-Path "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
                         New-DiffLine 'app' 'msedge.exe' $(if ($e) { 'instalado' } else { 'no instalado' }) $(if ($rev) { $(if ($e) { 'instalado' } else { 'no instalado' }) } else { 'desinstalado' })
                         New-DiffLine 'reg' 'HKLM\SOFTWARE\Microsoft\EdgeUpdate\DoNotUpdateToEdgeWithChromium' (Format-RegState (Get-RegState @{ Path = 'HKLM:\SOFTWARE\Microsoft\EdgeUpdate'; Name = 'DoNotUpdateToEdgeWithChromium' })) $(if ($rev) { '(no existe)' } else { '1 (DWord)' }) }
    'app-capabilities' = { param($bk, $rev) foreach ($oc in $OldCapabilities) { $e = Test-Path $oc.File
                         New-DiffLine 'cap' "capacidad $($oc.Cap.TrimEnd('*'))" $(if ($e) { 'instalada' } else { 'no instalada' }) $(if ($rev -or -not $e) { $(if ($e) { 'instalada' } else { 'no instalada' }) } else { 'eliminada' }) } }
    'lat-memcomp'    = { param($bk, $rev) $on = try { [bool](Get-MMAgent -ErrorAction Stop).MemoryCompression } catch { $null }
                         New-DiffLine 'mm' 'MMAgent MemoryCompression' $(if ($null -eq $on) { '?' } elseif ($on) { 'activada' } else { 'desactivada' }) $(if ($rev) { 'activada' } else { 'desactivada' }) }
    'perf-hibernate' = { param($bk, $rev) $v = try { (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Power' -Name HibernateEnabled -ErrorAction Stop).HibernateEnabled } catch { '?' }
                         New-DiffLine 'power' 'powercfg /hibernate (HibernateEnabled)' "$v" $(if ($rev) { '1' } else { '0' }) }
}

# ============================================================ no-UI modes
if ($StatusData) {
    # one object per tweak: { Id, Applied } (true / false / null when it can't be checked); read by Update-Status
    $script:AppxNames = try { @(Get-AppNames) } catch { @() }   # empty: Get-DebloatPresent asks again, and its error means "not known"
    # the package list goes to the window too (reserved id, no tweak can use it): its app cards then don't read it again on every click
    [pscustomobject]@{ Id = '__appx'; Names = $script:AppxNames }
    foreach ($t in $Tweaks) { [pscustomobject]@{ Id = $t.Id; Applied = $(try { Test-Tweak $t } catch { $null }) } }
    return
}
if ($PanelJob) {
    foreach ($e in @($PanelJob.Engines)) { if ($e) { . $e } }
    $jp = $PanelJob.Params
    & $PanelJob.Do @jp
    return
}
if ($QuickBoost) {
    if (-not $script:IsAdmin -or $script:SecureOk -eq $false -or $BoostToken -notmatch '^[0-9a-f]{32}$') { return }   # the window says that it couldn't be done
    $lock = $null
    try {
        # counts as an open panel, so an update waits until it ends
        . $script:UpdateLib; $lock = New-OEMutex $PSScriptRoot 'panel'
        . (Join-Path $PSScriptRoot 'Quick.ps1'); foreach ($e in $QuickEngines[$QuickBoost]) { . (Join-Path $QuickTools "$e.ps1") }
        $r = Invoke-Quick $QuickBoost @("$CloseApps" -split ',') @("$CleanIds" -split ',')
        $r.Done = $true; Write-QuickBoost $r
    }
    catch { Write-Log "Boost rápido: $($_.Exception.Message)" 'ERROR'; try { Write-QuickBoost @{ Done = $true; Error = $_.Exception.Message } } catch {} }
    finally { if ($lock) { $lock.Dispose() } }
    return
}
if ($Status) {
    $Tweaks | ForEach-Object {
        $s = try { Test-Tweak $_ } catch { 'error' }
        $row = [ordered]@{}
        $row[(T 'Categoría')] = T $_.Cat; $row[(T 'Ajuste')] = T $_.Name; $row[(T 'Riesgo')] = T $_.Risk
        $row['Presets'] = ($_.Presets -join ','); $row[(T 'Aplicado')] = T $(if ($s -eq $true) { 'sí' } elseif ($s -eq $false) { 'no' } else { [string]$s })
        [pscustomobject]$row
    } | Format-Table -AutoSize
    return
}
if ($NoGui) {
    if (-not $script:IsAdmin) { Write-Log 'Hay que ejecutarlo como administrador.' 'ERROR'; exit 1 }
    if ($Config) {
        $ids = Import-Profile $Config
        $list = @($Tweaks | Where-Object { $ids -contains $_.Id })
        Write-Log "Perfil ${Config}: $($list.Count) ajustes."
    }
    elseif ($Preset) {
        $code = if ($Preset -eq 'Recomendado') { 'R' } else { 'A' }   # 'Competitivo' is accepted as the old name of Avanzado
        $list = @($Tweaks | Where-Object { $_.Presets -contains $code })
    }
    else { Write-Log 'Indica -Preset Recomendado|Avanzado o -Config perfil.json.' 'ERROR'; exit 1 }
    # without the restore point there is no safety net (a profile can include changes that can't be undone): stop
    if (-not (New-RestorePoint)) { Write-Log 'Sin punto de restauración no se aplica nada. Activa la Protección del sistema en C: y vuelve a probar.' 'ERROR'; exit 2 }
    $r = Invoke-Tweaks $list 'Apply'
    if ($r) { Write-Log 'Reinicia el equipo para completar los cambios.' 'WARN' }
    exit 0
}

# ============================================================ UI
# Fluent design (Windows 11): Mica, Segoe UI Variable, Segoe Fluent Icons and a single teal accent, used sparingly.
# Each item's state shows in its control (toggle, chip, number); technical detail goes in "More info".
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase, System.Drawing
if (-not ('GP.Dwm' -as [type])) {
    Add-Type -Namespace GP -Name Dwm -MemberDefinition '[DllImport("dwmapi.dll")] public static extern int DwmSetWindowAttribute(IntPtr h, int attr, ref int val, int size);'
}

# Fluent (Windows 11): neutral grays, a single teal accent and no gradients or glows.
# Each theme has its solid colors plus the Mica ones (translucent backgrounds), used when the window has Mica.
$Themes = @{
    Light = @{ Dark = $false; Paper = '#f3f3f3'; Side = '#f3f3f3'; Layer = '#f9f9f9'; LayerEdge = '#e5e5e5'; Paper2 = '#ffffff'; Paper3 = '#f0f0f0'
               Card = '#ffffff'; CardEdge = '#e5e5e5'; CardHover = '#f6f6f6'; Control = '#fbfbfb'; ControlEdge = '#d6d6d6'; ControlHover = '#f3f3f3'
               Subtle = '#0a000000'; Flyout = '#f9f9f9'; Disabled = '#a0a0a0'
               Ink = '#1a1a1a'; Ink2 = '#5c5c5c'; Muted = '#686868'; Rule = '#e5e5e5'; RuleStrong = '#d1d1d1'
               Accent = '#0d7a72'; AccentInk = '#ffffff'; AccentSoft = '#e1f1ef'; AccentEdge = '#0a6660'; AccentHover = '#1fffffff'; Accent2 = '#0d7a72'
               Glass = '#ffffff'; GlassEdge = '#e5e5e5'; GlassHi = '#f6f6f6'; Glow = '#00000000'; Glow2 = '#00000000'
               Green = '#0f7b0f'; GreenSoft = '#dff6dd'; Amber = '#9d5d00'; AmberSoft = '#fff4ce'; Red = '#c42b1c'; RedSoft = '#fde7e9'
               Grid = '#ededed'; Track = '#d1d1d1'; KeyLight = '#00ffffff'; Wash = '#e1f1ef'
               'Cat-Privacidad' = '#2e6bb5'; 'Cat-Servicios' = '#0d7a72'; 'Cat-Rendimiento' = '#b3541e'; 'Cat-Latencia' = '#b07d00'
               'Cat-Juegos' = '#2f8a3e'; 'Cat-Actualizaciones' = '#4f6bb0'; 'Cat-Interfaz' = '#a8466f'; 'Cat-Apps' = '#7a5a2e'; 'Cat-Sistema' = '#7048c2'; 'Cat-Tools' = '#5c5c5c'
               Mica = @{ Paper = '#00000000'; Side = '#00000000'; Layer = '#80ffffff'; LayerEdge = '#0f000000'; Card = '#b3ffffff'; CardEdge = '#0f000000'; CardHover = '#80f9f9f9'; Glass = '#b3ffffff'; GlassEdge = '#0f000000'; GlassHi = '#80f9f9f9' } }
    Dark  = @{ Dark = $true; Paper = '#202020'; Side = '#202020'; Layer = '#272727'; LayerEdge = '#1c1c1c'; Paper2 = '#2b2b2b'; Paper3 = '#383838'
               Card = '#2d2d2d'; CardEdge = '#383838'; CardHover = '#323232'; Control = '#2d2d2d'; ControlEdge = '#404040'; ControlHover = '#353535'
               Subtle = '#0fffffff'; Flyout = '#2c2c2c'; Disabled = '#6e6e6e'
               Ink = '#ffffff'; Ink2 = '#cfcfcf'; Muted = '#a3a3a3'; Rule = '#3a3a3a'; RuleStrong = '#4a4a4a'
               Accent = '#4cc3b6'; AccentInk = '#00201d'; AccentSoft = '#173a37'; AccentEdge = '#6fd6ca'; AccentHover = '#1f000000'; Accent2 = '#4cc3b6'
               Glass = '#2d2d2d'; GlassEdge = '#383838'; GlassHi = '#323232'; Glow = '#00000000'; Glow2 = '#00000000'
               Green = '#6ccb5f'; GreenSoft = '#1e3a1c'; Amber = '#f2c94c'; AmberSoft = '#3a3115'; Red = '#ff99a4'; RedSoft = '#442726'
               Grid = '#2a2a2a'; Track = '#4a4a4a'; KeyLight = '#00ffffff'; Wash = '#173a37'
               'Cat-Privacidad' = '#6ca6e8'; 'Cat-Servicios' = '#4cc3b6'; 'Cat-Rendimiento' = '#e8925a'; 'Cat-Latencia' = '#e5c04a'
               'Cat-Juegos' = '#6ccb7a'; 'Cat-Actualizaciones' = '#8fa7e8'; 'Cat-Interfaz' = '#e58ab8'; 'Cat-Apps' = '#c9a46a'; 'Cat-Sistema' = '#b39af0'; 'Cat-Tools' = '#a0a0a0'
               Mica = @{ Paper = '#00000000'; Side = '#00000000'; Layer = '#4c3a3a3a'; LayerEdge = '#19000000'; Card = '#0dffffff'; CardEdge = '#19000000'; CardHover = '#15ffffff'; Glass = '#0dffffff'; GlassEdge = '#19000000'; GlassHi = '#15ffffff' } }
}# each brand's real color (Simple Icons); in the dark theme, black brands switch to the light ink
$BrandColors = @{
    'brand-steam' = '#000000'; 'brand-epicgames' = '#313131'; 'brand-gogdotcom' = '#86328a'; 'brand-ea' = '#000000'; 'brand-ubisoft' = '#000000'
    'brand-battledotnet' = '#148eff'; 'brand-discord' = '#5865f2'; 'brand-obsstudio' = '#302e31'; 'brand-msi' = '#ff0000'; 'brand-7zip' = '#000000'
    'brand-vlcmediaplayer' = '#ff8800'; 'brand-firefoxbrowser' = '#ff7139'; 'brand-brave' = '#fb542b'; 'brand-dotnet' = '#512bd4'
    'brand-cloudflare' = '#f38020'; 'brand-google' = '#4285f4'; 'brand-docker' = '#2496ed'; 'brand-spotify' = '#1db954'
    'brand-1password' = '#3b66bc'; 'brand-anydesk' = '#ef443b'; 'brand-audacity' = '#0000cc'; 'brand-bitwarden' = '#175ddc'; 'brand-blender' = '#e87d0d'; 'brand-curseforge' = '#f16436'
    'brand-dropbox' = '#0061ff'; 'brand-filezilla' = '#bf0000'; 'brand-foobar2000' = '#000000'; 'brand-gimp' = '#5c5543'; 'brand-git' = '#f05032'; 'brand-github' = '#181717'; 'brand-googlechrome' = '#4285f4'
    'brand-googledrive' = '#4285f4'; 'brand-inkscape' = '#000000'; 'brand-kdenlive' = '#527eb2'; 'brand-keepassxc' = '#6cac4d'; 'brand-krita' = '#3babff'; 'brand-libreoffice' = '#18a303'; 'brand-malwarebytes' = '#0d3ecc'
    'brand-modrinth' = '#00af5c'; 'brand-mpv' = '#691f69'; 'brand-nodedotjs' = '#5fa04e'; 'brand-notepadplusplus' = '#90e59a'; 'brand-notion' = '#000000'; 'brand-obsidian' = '#7c3aed'; 'brand-opera' = '#ff1b2d'
    'brand-operagx' = '#ee2950'; 'brand-plex' = '#ebaf00'; 'brand-python' = '#3776ab'; 'brand-qbittorrent' = '#2f67ba'; 'brand-rustdesk' = '#024eff'; 'brand-sharex' = '#2885f1'; 'brand-signal' = '#3b45fd'
    'brand-slack' = '#4a154b'; 'brand-tailscale' = '#242424'; 'brand-teamspeak' = '#4b69b6'; 'brand-teamviewer' = '#050a52'; 'brand-telegram' = '#26a5e4'; 'brand-thunderbird' = '#0a84ff'; 'brand-vivaldi' = '#ef3939'
    'brand-wireguard' = '#88171a'; 'brand-zoom' = '#0b5cff'
    'brand-adobecreativecloud' = '#da1f26'; 'brand-amd' = '#ed1c24'; 'brand-nvidia' = '#76b900'; 'brand-steamdeck' = '#1a9fff'
}

[xml]$xaml = @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        Title="OptiEleven" Width="1360" Height="860" MinWidth="900" MinHeight="500"
        WindowStartupLocation="CenterScreen" UseLayoutRounding="True" SnapsToDevicePixels="True"
        Background="{DynamicResource Paper}" Foreground="{DynamicResource Ink}"
        FontFamily="Segoe UI Variable Text, Segoe UI" FontSize="14">
  <Window.Resources>
    <!-- the template of Windows paints a disabled list white: the whole left side went white in the dark theme while the panel worked -->
    <ControlTemplate x:Key="PlainList" TargetType="ListBox">
      <Border Background="{TemplateBinding Background}" BorderBrush="{TemplateBinding BorderBrush}" BorderThickness="{TemplateBinding BorderThickness}" Padding="{TemplateBinding Padding}">
        <ScrollViewer Focusable="False"><ItemsPresenter/></ScrollViewer>
      </Border>
    </ControlTemplate>
    <SolidColorBrush x:Key="Paper" Color="#f3f3f3"/>
    <FontFamily x:Key="Display">Segoe UI Variable Display, Segoe UI</FontFamily>
    <FontFamily x:Key="Mono">Cascadia Mono, Consolas</FontFamily>
    <FontFamily x:Key="Icons">Segoe Fluent Icons, Segoe MDL2 Assets</FontFamily>

    <!-- Fluent (Windows 11): radius 4 on controls and 8 on cards, a single accent, short transitions -->
    <Style TargetType="ContextMenu">
      <Setter Property="OverridesDefaultStyle" Value="True"/>
      <Setter Property="FontFamily" Value="Segoe UI Variable Text, Segoe UI"/>
      <Setter Property="Foreground" Value="{DynamicResource Ink}"/>
      <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="ContextMenu">
        <Border Background="{DynamicResource Flyout}" BorderBrush="{DynamicResource RuleStrong}" BorderThickness="1" CornerRadius="8" Padding="4" MinWidth="220">
          <StackPanel IsItemsHost="True"/>
        </Border>
      </ControlTemplate></Setter.Value></Setter>
    </Style>
    <Style TargetType="MenuItem">
      <Setter Property="Foreground" Value="{DynamicResource Ink}"/>
      <Setter Property="FontSize" Value="14"/>
      <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="MenuItem">
        <Border x:Name="bd" Background="Transparent" CornerRadius="4" Padding="10,7,16,7">
          <Grid>
            <Grid.ColumnDefinitions><ColumnDefinition Width="28"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
            <ContentPresenter ContentSource="Icon" VerticalAlignment="Center"/>
            <ContentPresenter Grid.Column="1" ContentSource="Header" VerticalAlignment="Center"/>
          </Grid>
        </Border>
        <ControlTemplate.Triggers>
          <Trigger Property="IsHighlighted" Value="True"><Setter TargetName="bd" Property="Background" Value="{DynamicResource Subtle}"/></Trigger>
          <Trigger Property="IsEnabled" Value="False"><Setter Property="Opacity" Value="0.4"/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate></Setter.Value></Setter>
    </Style>
    <Style x:Key="{x:Static MenuItem.SeparatorStyleKey}" TargetType="Separator">
      <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="Separator">
        <Border Height="1" Margin="8,4" Background="{DynamicResource Rule}"/>
      </ControlTemplate></Setter.Value></Setter>
    </Style>

    <!-- standard button: control fill, thin border; slightly lighter on hover -->
    <Style x:Key="Btn" TargetType="Button">
      <Setter Property="Background" Value="{DynamicResource Control}"/>
      <Setter Property="Foreground" Value="{DynamicResource Ink}"/>
      <Setter Property="BorderBrush" Value="{DynamicResource ControlEdge}"/>
      <Setter Property="Padding" Value="14,0"/>
      <Setter Property="MinHeight" Value="32"/>
      <Setter Property="Cursor" Value="Hand"/>
      <Setter Property="FocusVisualStyle" Value="{x:Null}"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="Button">
            <Grid x:Name="root">
              <Border x:Name="ring" CornerRadius="7" Margin="-3" BorderThickness="2" BorderBrush="{DynamicResource Ink}" Opacity="0"/>
              <Border x:Name="b" Background="{TemplateBinding Background}" BorderBrush="{TemplateBinding BorderBrush}" BorderThickness="1" CornerRadius="4"/>
              <Border x:Name="hover" CornerRadius="4" Background="{DynamicResource ControlHover}" Opacity="0" IsHitTestVisible="False"/>
              <ContentPresenter Margin="{TemplateBinding Padding}" HorizontalAlignment="Center" VerticalAlignment="Center"/>
            </Grid>
            <ControlTemplate.Triggers>
              <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="hover" Property="Opacity" Value="1"/></Trigger>
              <Trigger Property="IsPressed" Value="True"><Setter TargetName="hover" Property="Opacity" Value="0.5"/><Setter Property="Foreground" Value="{DynamicResource Ink2}"/></Trigger>
              <Trigger Property="IsKeyboardFocused" Value="True"><Setter TargetName="ring" Property="Opacity" Value="1"/></Trigger>
              <Trigger Property="IsEnabled" Value="False">
                <Setter Property="Foreground" Value="{DynamicResource Disabled}"/>
                <Setter TargetName="b" Property="Background" Value="{DynamicResource Subtle}"/>
                <Setter Property="Cursor" Value="Arrow"/>
              </Trigger>
            </ControlTemplate.Triggers>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>
    <!-- primary button: the accent, flat -->
    <Style x:Key="BtnPrimary" TargetType="Button" BasedOn="{StaticResource Btn}">
      <Setter Property="Background" Value="{DynamicResource Accent}"/>
      <Setter Property="Foreground" Value="{DynamicResource AccentInk}"/>
      <Setter Property="BorderBrush" Value="{DynamicResource Accent}"/>
      <Setter Property="FontWeight" Value="SemiBold"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="Button">
            <Grid x:Name="root">
              <Border x:Name="ring" CornerRadius="7" Margin="-3" BorderThickness="2" BorderBrush="{DynamicResource Ink}" Opacity="0"/>
              <Border x:Name="b" Background="{TemplateBinding Background}" CornerRadius="4"/>
              <Border x:Name="hover" CornerRadius="4" Background="{DynamicResource AccentHover}" Opacity="0" IsHitTestVisible="False"/>
              <ContentPresenter Margin="{TemplateBinding Padding}" HorizontalAlignment="Center" VerticalAlignment="Center"/>
            </Grid>
            <ControlTemplate.Triggers>
              <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="hover" Property="Opacity" Value="1"/></Trigger>
              <Trigger Property="IsPressed" Value="True"><Setter TargetName="root" Property="Opacity" Value="0.85"/></Trigger>
              <Trigger Property="IsKeyboardFocused" Value="True"><Setter TargetName="ring" Property="Opacity" Value="1"/></Trigger>
              <Trigger Property="IsEnabled" Value="False">
                <Setter TargetName="b" Property="Background" Value="{DynamicResource Subtle}"/>
                <Setter Property="Foreground" Value="{DynamicResource Disabled}"/>
                <Setter Property="Cursor" Value="Arrow"/>
              </Trigger>
            </ControlTemplate.Triggers>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>
    <!-- Windows 11 toggle switch: 40 x 20, thumb grows on hover -->
    <Style x:Key="Switch" TargetType="ToggleButton">
      <Setter Property="Width" Value="40"/>
      <Setter Property="Height" Value="20"/>
      <Setter Property="Cursor" Value="Hand"/>
      <Setter Property="FocusVisualStyle" Value="{x:Null}"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="ToggleButton">
            <Grid x:Name="root" Background="Transparent">
              <Border x:Name="ring" CornerRadius="13" Margin="-3" BorderThickness="2" BorderBrush="{DynamicResource Ink}" Opacity="0"/>
              <Border x:Name="track" CornerRadius="10" Background="{DynamicResource Control}" BorderBrush="{DynamicResource Ink2}" BorderThickness="1"/>
              <Ellipse x:Name="thumb" Width="12" Height="12" HorizontalAlignment="Left" Margin="4,0,0,0" Fill="{DynamicResource Ink2}">
                <Ellipse.RenderTransform><TranslateTransform x:Name="tt" X="0"/></Ellipse.RenderTransform>
              </Ellipse>
            </Grid>
            <ControlTemplate.Triggers>
              <Trigger Property="IsChecked" Value="True">
                <Setter TargetName="track" Property="Background" Value="{DynamicResource Accent}"/>
                <Setter TargetName="track" Property="BorderBrush" Value="{DynamicResource Accent}"/>
                <Setter TargetName="thumb" Property="Fill" Value="{DynamicResource AccentInk}"/>
                <Trigger.EnterActions><BeginStoryboard><Storyboard>
                  <DoubleAnimation Storyboard.TargetName="tt" Storyboard.TargetProperty="X" To="20" Duration="0:0:0.15"><DoubleAnimation.EasingFunction><CubicEase EasingMode="EaseOut"/></DoubleAnimation.EasingFunction></DoubleAnimation>
                </Storyboard></BeginStoryboard></Trigger.EnterActions>
                <Trigger.ExitActions><BeginStoryboard><Storyboard>
                  <DoubleAnimation Storyboard.TargetName="tt" Storyboard.TargetProperty="X" To="0" Duration="0:0:0.15"><DoubleAnimation.EasingFunction><CubicEase EasingMode="EaseOut"/></DoubleAnimation.EasingFunction></DoubleAnimation>
                </Storyboard></BeginStoryboard></Trigger.ExitActions>
              </Trigger>
              <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="thumb" Property="Width" Value="14"/><Setter TargetName="thumb" Property="Height" Value="14"/><Setter TargetName="thumb" Property="Margin" Value="3,0,0,0"/></Trigger>
              <Trigger Property="IsKeyboardFocused" Value="True"><Setter TargetName="ring" Property="Opacity" Value="1"/></Trigger>
              <Trigger Property="IsEnabled" Value="False"><Setter TargetName="root" Property="Opacity" Value="0.4"/></Trigger>
            </ControlTemplate.Triggers>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>

    <!-- filter: pill; the selected one uses the soft accent -->
    <Style x:Key="TabToggle" TargetType="ToggleButton">
      <Setter Property="Foreground" Value="{DynamicResource Ink}"/>
      <Setter Property="FontSize" Value="13"/>
      <Setter Property="Cursor" Value="Hand"/>
      <Setter Property="Margin" Value="0,0,8,8"/>
      <Setter Property="FocusVisualStyle" Value="{x:Null}"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="ToggleButton">
            <Grid>
              <Border x:Name="b" Background="{DynamicResource Control}" BorderBrush="{DynamicResource ControlEdge}" BorderThickness="1" CornerRadius="4" MinHeight="30"/>
              <ContentPresenter Margin="12,0,10,0" VerticalAlignment="Center"/>
            </Grid>
            <ControlTemplate.Triggers>
              <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="b" Property="Background" Value="{DynamicResource ControlHover}"/></Trigger>
              <Trigger Property="IsChecked" Value="True">
                <Setter TargetName="b" Property="Background" Value="{DynamicResource AccentSoft}"/>
                <Setter TargetName="b" Property="BorderBrush" Value="{DynamicResource Accent}"/>
                <Setter Property="FontWeight" Value="SemiBold"/>
              </Trigger>
              <Trigger Property="IsKeyboardFocused" Value="True"><Setter TargetName="b" Property="BorderBrush" Value="{DynamicResource Ink}"/></Trigger>
            </ControlTemplate.Triggers>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>

    <!-- tweak or action card (Windows SettingsCard): radius 4, thin border, lightens and lifts a little on hover -->
    <!-- a card or a text that works as a button: looks like its content, and the keyboard and screen readers reach it -->
    <Style x:Key="FocusRing"><Setter Property="Control.Template"><Setter.Value><ControlTemplate><Rectangle Margin="-2" RadiusX="6" RadiusY="6" StrokeThickness="2" Stroke="{DynamicResource Ink}"/></ControlTemplate></Setter.Value></Setter></Style>
    <Style x:Key="Bare" TargetType="Button">
      <Setter Property="FocusVisualStyle" Value="{StaticResource FocusRing}"/>
      <Setter Property="Foreground" Value="{DynamicResource Ink}"/>
      <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="Button"><ContentPresenter/></ControlTemplate></Setter.Value></Setter>
    </Style>
    <Style x:Key="RuleRow" TargetType="Border">
      <Setter Property="Background" Value="{DynamicResource Card}"/>
      <Setter Property="BorderBrush" Value="{DynamicResource CardEdge}"/>
      <Setter Property="BorderThickness" Value="1"/>
      <Setter Property="CornerRadius" Value="4"/>
      <Setter Property="Margin" Value="0,0,0,4"/>
      <Setter Property="Padding" Value="16,12,16,12"/>
      <Setter Property="RenderTransform"><Setter.Value><TranslateTransform/></Setter.Value></Setter>
      <Style.Triggers>
        <Trigger Property="IsMouseOver" Value="True">
          <Setter Property="Background" Value="{DynamicResource CardHover}"/>
          <Trigger.EnterActions><BeginStoryboard><Storyboard><DoubleAnimation Storyboard.TargetProperty="(UIElement.RenderTransform).(TranslateTransform.Y)" To="-1" Duration="0:0:0.12"/></Storyboard></BeginStoryboard></Trigger.EnterActions>
          <Trigger.ExitActions><BeginStoryboard><Storyboard><DoubleAnimation Storyboard.TargetProperty="(UIElement.RenderTransform).(TranslateTransform.Y)" To="0" Duration="0:0:0.16"/></Storyboard></BeginStoryboard></Trigger.ExitActions>
        </Trigger>
      </Style.Triggers>
    </Style>
    <Style x:Key="Tile" TargetType="Border">
      <Setter Property="Background" Value="{DynamicResource Card}"/>
      <Setter Property="BorderBrush" Value="{DynamicResource CardEdge}"/>
      <Setter Property="BorderThickness" Value="1"/>
      <Setter Property="CornerRadius" Value="8"/>
      <Setter Property="Padding" Value="16,14"/>
    </Style>
    <Style x:Key="Row" TargetType="Border" BasedOn="{StaticResource Tile}">
      <Setter Property="RenderTransform"><Setter.Value><TranslateTransform/></Setter.Value></Setter>
      <Style.Triggers>
        <Trigger Property="IsMouseOver" Value="True">
          <Setter Property="Background" Value="{DynamicResource CardHover}"/>
          <Trigger.EnterActions><BeginStoryboard><Storyboard><DoubleAnimation Storyboard.TargetProperty="(UIElement.RenderTransform).(TranslateTransform.Y)" To="-2" Duration="0:0:0.12"/></Storyboard></BeginStoryboard></Trigger.EnterActions>
          <Trigger.ExitActions><BeginStoryboard><Storyboard><DoubleAnimation Storyboard.TargetProperty="(UIElement.RenderTransform).(TranslateTransform.Y)" To="0" Duration="0:0:0.16"/></Storyboard></BeginStoryboard></Trigger.ExitActions>
        </Trigger>
      </Style.Triggers>
    </Style>

    <!-- navigation: subtle fill and a small accent bar on the left of the selected item -->
    <Style TargetType="ListBoxItem">
      <Setter Property="HorizontalContentAlignment" Value="Stretch"/>
      <Setter Property="Cursor" Value="Hand"/>
      <Setter Property="Margin" Value="0,0,0,2"/>
      <Setter Property="AutomationProperties.Name" Value="{Binding RelativeSource={RelativeSource Self}, Path=Content.(AutomationProperties.Name)}"/>
      <Setter Property="FocusVisualStyle" Value="{x:Null}"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="ListBoxItem">
            <Grid>
              <Border x:Name="b" Background="Transparent" CornerRadius="4" Padding="12,7"><ContentPresenter/></Border>
              <Border x:Name="pill" Width="3" Height="16" CornerRadius="2" HorizontalAlignment="Left" Background="{DynamicResource Accent}" Visibility="Hidden"/>
            </Grid>
            <ControlTemplate.Triggers>
              <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="b" Property="Background" Value="{DynamicResource Subtle}"/></Trigger>
              <Trigger Property="IsSelected" Value="True"><Setter TargetName="b" Property="Background" Value="{DynamicResource Subtle}"/><Setter TargetName="pill" Property="Visibility" Value="Visible"/></Trigger>
              <Trigger Property="IsKeyboardFocused" Value="True"><Setter TargetName="b" Property="BorderBrush" Value="{DynamicResource Ink}"/><Setter TargetName="b" Property="BorderThickness" Value="1"/></Trigger>
            </ControlTemplate.Triggers>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>

    <Style TargetType="ToolTip">
      <Setter Property="Background" Value="{DynamicResource Flyout}"/>
      <Setter Property="Foreground" Value="{DynamicResource Ink}"/>
      <Setter Property="BorderBrush" Value="{DynamicResource RuleStrong}"/>
      <Setter Property="BorderThickness" Value="1"/>
      <Setter Property="Padding" Value="9,6"/>
      <Setter Property="FontSize" Value="12"/>
    </Style>
    <Style TargetType="ScrollBar">
      <Setter Property="Width" Value="8"/>
      <Setter Property="MinWidth" Value="0"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="ScrollBar">
            <Track x:Name="PART_Track" IsDirectionReversed="True">
              <Track.Thumb>
                <Thumb><Thumb.Template><ControlTemplate TargetType="Thumb">
                  <Border CornerRadius="3" Background="{DynamicResource RuleStrong}" Margin="1,0"/>
                </ControlTemplate></Thumb.Template></Thumb>
              </Track.Thumb>
            </Track>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>
    <!-- text box (search): accent bottom border while typing, like in Windows -->
    <Style x:Key="Field" TargetType="TextBox">
      <Setter Property="Background" Value="{DynamicResource Control}"/>
      <Setter Property="Foreground" Value="{DynamicResource Ink}"/>
      <Setter Property="CaretBrush" Value="{DynamicResource Ink}"/>
      <Setter Property="BorderBrush" Value="{DynamicResource ControlEdge}"/>
      <Setter Property="FontSize" Value="14"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="TextBox">
            <Grid>
              <Border x:Name="b" Background="{TemplateBinding Background}" BorderBrush="{TemplateBinding BorderBrush}" BorderThickness="1" CornerRadius="4"/>
              <Border x:Name="line" Height="2" VerticalAlignment="Bottom" CornerRadius="0,0,4,4" Background="{DynamicResource Accent}" Visibility="Hidden"/>
              <ScrollViewer x:Name="PART_ContentHost" Margin="32,0,8,0" VerticalAlignment="Center"/>
            </Grid>
            <ControlTemplate.Triggers>
              <Trigger Property="IsKeyboardFocused" Value="True"><Setter TargetName="line" Property="Visibility" Value="Visible"/><Setter TargetName="b" Property="Background" Value="{DynamicResource Card}"/></Trigger>
              <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="b" Property="Background" Value="{DynamicResource ControlHover}"/></Trigger>
            </ControlTemplate.Triggers>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>
  </Window.Resources>

  <Grid x:Name="Root">
    <Grid.RowDefinitions><RowDefinition x:Name="TitleRow" Height="0"/><RowDefinition Height="*"/><RowDefinition Height="Auto"/></Grid.RowDefinitions>
    <Grid.ColumnDefinitions>
      <ColumnDefinition x:Name="NavCol" Width="260"/>
      <ColumnDefinition Width="*"/>
      <ColumnDefinition Width="Auto"/>
    </Grid.ColumnDefinitions>

    <!-- custom title bar when Mica is on (Windows draws the close and minimize buttons on the right) -->
    <StackPanel Grid.ColumnSpan="3" Orientation="Horizontal" Margin="16,0,0,0" VerticalAlignment="Center">
      <Border Width="16" Height="16" CornerRadius="4" Background="{DynamicResource Accent}">
        <ContentControl x:Name="TitleMark" Focusable="False" HorizontalAlignment="Center" VerticalAlignment="Center"/>
      </Border>
      <TextBlock Text="OptiEleven" FontSize="12" Margin="12,0,0,0" VerticalAlignment="Center" Foreground="{DynamicResource Ink2}"/>
    </StackPanel>

    <!-- navigation pane -->
    <DockPanel Grid.Row="1" Margin="8,6,8,10">
      <Grid DockPanel.Dock="Top" Margin="8,4,4,12">
        <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
        <StackPanel Orientation="Horizontal">
          <Border Width="28" Height="28" CornerRadius="6" Background="{DynamicResource Accent}">
            <ContentControl x:Name="BrandMark" Focusable="False" HorizontalAlignment="Center" VerticalAlignment="Center"/>
          </Border>
          <TextBlock Text="OptiEleven" FontFamily="{StaticResource Display}" FontSize="16" FontWeight="SemiBold" Margin="10,0,0,0" VerticalAlignment="Center"/>
        </StackPanel>
        <Button x:Name="BtnLang" TabIndex="1" Grid.Column="1" Style="{StaticResource Btn}" Padding="8,0" MinHeight="28" ToolTip="Idioma" AutomationProperties.Name="Idioma">
          <StackPanel Orientation="Horizontal">
            <ContentControl x:Name="LangIcon" Focusable="False" VerticalAlignment="Center" Margin="0,0,6,0"/>
            <TextBlock x:Name="LangCode" FontSize="12" FontWeight="SemiBold" VerticalAlignment="Center"/>
          </StackPanel>
        </Button>
      </Grid>
      <Grid DockPanel.Dock="Top" Margin="4,0,4,10">
        <TextBox x:Name="SearchBox" TabIndex="2" Style="{StaticResource Field}" Height="34" AutomationProperties.Name="Buscar"/>
        <TextBlock Text="&#xE721;" FontFamily="{StaticResource Icons}" FontSize="14" Foreground="{DynamicResource Ink2}" Margin="11,0,0,0" VerticalAlignment="Center" IsHitTestVisible="False"/>
        <TextBlock x:Name="SearchHint" Text="Buscar" Foreground="{DynamicResource Muted}" Margin="33,0,0,0" VerticalAlignment="Center" IsHitTestVisible="False"/>
        <Border HorizontalAlignment="Right" Margin="0,0,8,0" VerticalAlignment="Center" CornerRadius="3" Padding="5,1" BorderThickness="1" BorderBrush="{DynamicResource ControlEdge}" IsHitTestVisible="False">
          <TextBlock x:Name="SearchKey" Text="Ctrl K" FontSize="11" Foreground="{DynamicResource Muted}"/>
        </Border>
        <Popup x:Name="SearchPopup" PlacementTarget="{Binding ElementName=SearchBox}" Placement="Bottom" StaysOpen="False" AllowsTransparency="True" VerticalOffset="4">
          <Border Background="{DynamicResource Flyout}" BorderBrush="{DynamicResource RuleStrong}" BorderThickness="1" CornerRadius="8" Padding="4" Width="420" MaxHeight="440">
            <ListBox x:Name="SearchList" Template="{StaticResource PlainList}" Background="Transparent" BorderThickness="0" ScrollViewer.HorizontalScrollBarVisibility="Disabled"/>
          </Border>
        </Popup>
      </Grid>
      <Grid DockPanel.Dock="Bottom" Margin="4,8,4,0">
        <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
        <Button x:Name="BtnAdmin" TabIndex="5" Style="{StaticResource Bare}" Margin="0,0,6,0"><Border x:Name="AdminChip" CornerRadius="4" Padding="10,6" Background="{DynamicResource Subtle}" MinHeight="32">
          <Grid VerticalAlignment="Center">
            <Grid.ColumnDefinitions><ColumnDefinition Width="Auto"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
            <ContentControl x:Name="AdminIcon" Focusable="False" VerticalAlignment="Center" Margin="0,0,10,0"/>
            <TextBlock x:Name="AdminTitle" Grid.Column="1" FontSize="12" VerticalAlignment="Center" TextWrapping="Wrap"/>
          </Grid>
        </Border></Button>
        <Button x:Name="BtnTheme" TabIndex="6" Grid.Column="1" Style="{StaticResource Btn}" Padding="9,0" AutomationProperties.Name="Cambiar tema">
          <ContentControl x:Name="ThemeIcon" Focusable="False"/>
        </Button>
        <Button x:Name="BtnSettings" TabIndex="7" Grid.Column="2" Style="{StaticResource Btn}" Padding="9,0" Margin="6,0,0,0" ToolTip="Ajustes" AutomationProperties.Name="Ajustes">
          <ContentControl x:Name="SettingsIcon" Focusable="False"/>
        </Button>
      </Grid>
      <Border x:Name="ProRow" DockPanel.Dock="Bottom" CornerRadius="4" Padding="12,8" Margin="4,8,4,0" Background="Transparent" Cursor="Hand"
              ToolTip="Claves del registro, servicios y tareas de cada ajuste, y el registro de actividad.">
        <Grid>
          <Grid.ColumnDefinitions><ColumnDefinition Width="Auto"/><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
          <ContentControl x:Name="ProIcon" Focusable="False" VerticalAlignment="Center" Margin="0,0,12,0"/>
          <TextBlock Grid.Column="1" Text="Mostrar detalles técnicos" FontSize="13" VerticalAlignment="Center" TextWrapping="Wrap"/>
          <ToggleButton x:Name="ProSwitch" TabIndex="4" Grid.Column="2" Style="{StaticResource Switch}" VerticalAlignment="Center" Margin="8,0,0,0" AutomationProperties.Name="Mostrar detalles técnicos"/>
        </Grid>
      </Border>
      <ListBox x:Name="Nav" TabIndex="3" KeyboardNavigation.TabNavigation="Once" KeyboardNavigation.DirectionalNavigation="Contained" Template="{StaticResource PlainList}" Background="Transparent" BorderThickness="0" ScrollViewer.HorizontalScrollBarVisibility="Disabled"/>
    </DockPanel>

    <!-- content: a slightly lighter layer over Mica, with the top corner rounded -->
    <Border x:Name="Layer" Grid.Row="1" Grid.Column="1" Grid.ColumnSpan="2" Background="{DynamicResource Layer}" BorderBrush="{DynamicResource LayerEdge}" BorderThickness="1,1,0,0" CornerRadius="8,0,0,0"/>
    <Grid Grid.Row="1" Grid.Column="1">
      <Grid.RowDefinitions><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/><RowDefinition Height="*"/></Grid.RowDefinitions>
      <Grid Margin="40,28,36,12">
        <Grid.RowDefinitions><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/></Grid.RowDefinitions>
        <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
        <StackPanel>
          <Button x:Name="BtnCrumb" Style="{StaticResource Bare}" HorizontalAlignment="Left" Margin="0,0,0,4" Cursor="Hand" Visibility="Collapsed"><TextBlock x:Name="Crumb" FontSize="14" Foreground="{DynamicResource Ink2}"/></Button>
          <StackPanel Orientation="Horizontal"><ContentControl x:Name="PageIcon" Focusable="False" Margin="0,0,14,0" VerticalAlignment="Center"/><TextBlock x:Name="PageTitle" FontFamily="{StaticResource Display}" FontSize="28" FontWeight="SemiBold" VerticalAlignment="Center"/></StackPanel>
          <TextBlock x:Name="PageDesc" Foreground="{DynamicResource Ink2}" FontSize="14" Margin="0,4,0,0" TextWrapping="Wrap" MaxWidth="620" HorizontalAlignment="Left"/>
        </StackPanel>
        <StackPanel x:Name="PresetBar" Grid.Column="1" Orientation="Horizontal" VerticalAlignment="Bottom" Margin="20,0,0,0">
          <Button x:Name="BtnComp" Style="{StaticResource Btn}" Margin="0,0,8,0"
                  ToolTip="Más a fondo: puede quitar funciones que uses. Revisa cada ajuste antes de aplicar."/>
          <Button x:Name="BtnRec" Style="{StaticResource BtnPrimary}"
                  ToolTip="Seguro para casi todos los equipos."/>
        </StackPanel>
      </Grid>
      <StackPanel x:Name="InfoHost" Grid.Row="1" Margin="40,0,36,4"/>
      <ScrollViewer x:Name="TabScroll" Grid.Row="2" HorizontalScrollBarVisibility="Disabled" VerticalScrollBarVisibility="Disabled" Margin="40,2,36,4">
        <WrapPanel x:Name="Tabs" Orientation="Horizontal"/>
      </ScrollViewer>
      <ScrollViewer x:Name="TweakPage" Grid.Row="3" VerticalScrollBarVisibility="Auto" Padding="40,4,30,24">
        <StackPanel x:Name="TweakList"/>
      </ScrollViewer>
      <ScrollViewer x:Name="ToolsPage" Grid.Row="3" VerticalScrollBarVisibility="Auto" Padding="40,4,30,24" Visibility="Collapsed">
        <StackPanel x:Name="ToolGrid"/>
      </ScrollViewer>
      <Border x:Name="LogPage" Grid.Row="3" Visibility="Collapsed" Margin="40,0,36,24" Background="{DynamicResource Card}" CornerRadius="8"
              BorderBrush="{DynamicResource CardEdge}" BorderThickness="1">
        <TextBox x:Name="Log" FlowDirection="LeftToRight" IsReadOnly="True" Background="Transparent" BorderThickness="0" Foreground="{DynamicResource Ink2}"
                 FontFamily="{StaticResource Mono}" FontSize="12.5" Padding="14,12" TextWrapping="Wrap" VerticalScrollBarVisibility="Auto"/>
      </Border>
      <ScrollViewer x:Name="ModulePage" Grid.Row="3" VerticalScrollBarVisibility="Auto" Padding="40,4,30,24" Visibility="Collapsed">
        <ContentControl x:Name="ModuleHost" Focusable="False"/>
      </ScrollViewer>
    </Grid>

    <!-- side rail: tweak details and change sheet -->
    <Border x:Name="Rail" Grid.Row="1" Grid.Column="2" Width="340" BorderBrush="{DynamicResource Rule}" BorderThickness="1,0,0,0">
      <DockPanel>
        <Border x:Name="Ledger" DockPanel.Dock="Bottom" Margin="16,8,16,16" CornerRadius="8" BorderBrush="{DynamicResource CardEdge}" BorderThickness="1" Background="{DynamicResource Card}">
          <Grid>
            <Grid.RowDefinitions><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/></Grid.RowDefinitions>
            <Grid Margin="16,14,16,8">
              <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
              <StackPanel VerticalAlignment="Center">
                <TextBlock Text="Cambios pendientes" FontWeight="SemiBold"/>
                <TextBlock x:Name="LedgerSub" FontSize="12" Foreground="{DynamicResource Ink2}" Margin="0,2,0,0"/>
              </StackPanel>
              <TextBlock x:Name="LedgerCount" Grid.Column="1" Text="0" FontFamily="{StaticResource Display}" FontSize="28" FontWeight="SemiBold" Foreground="{DynamicResource Accent}" VerticalAlignment="Center"/>
            </Grid>
            <Grid x:Name="LedgerStats" Grid.Row="1" Margin="16,0,16,4">
              <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="*"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
              <StackPanel><TextBlock Text="Aplicar" FontSize="12" Foreground="{DynamicResource Ink2}"/><TextBlock x:Name="LedgerApply" Text="0" FontSize="15" FontWeight="SemiBold"/></StackPanel>
              <StackPanel Grid.Column="1"><TextBlock Text="Revertir" FontSize="12" Foreground="{DynamicResource Ink2}"/><TextBlock x:Name="LedgerRevert" Text="0" FontSize="15" FontWeight="SemiBold"/></StackPanel>
              <StackPanel Grid.Column="2"><TextBlock Text="Reinicio" FontSize="12" Foreground="{DynamicResource Ink2}"/><TextBlock x:Name="LedgerReboot" Text="no" FontSize="15" FontWeight="SemiBold"/></StackPanel>
            </Grid>
            <Border x:Name="LedgerGrid" Grid.Row="2" MaxHeight="150" BorderBrush="{DynamicResource Rule}" BorderThickness="0,1,0,0" Margin="0,6,0,0">
              <ScrollViewer VerticalScrollBarVisibility="Auto"><StackPanel x:Name="LedgerList" Margin="16,8,16,6"/></ScrollViewer>
            </Border>
            <Grid Grid.Row="3" Margin="16,4,16,16">
              <Grid.ColumnDefinitions><ColumnDefinition Width="Auto"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
              <Button x:Name="BtnDiscard" Style="{StaticResource Btn}" Content="Descartar" Margin="0,0,8,0"/>
              <Button x:Name="BtnApply" Grid.Column="1" Style="{StaticResource BtnPrimary}" Content="Aplicar cambios"/>
            </Grid>
          </Grid>
        </Border>
        <ScrollViewer VerticalScrollBarVisibility="Auto" Focusable="False">
          <StackPanel x:Name="Detail" Margin="20,24,20,8"/>
        </ScrollViewer>
      </DockPanel>
    </Border>

    <!-- status bar -->
    <Border Grid.Row="2" Grid.ColumnSpan="3" Background="{DynamicResource Layer}" BorderBrush="{DynamicResource Rule}" BorderThickness="0,1,0,0" Padding="20,0">
      <Grid MinHeight="30">
        <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
        <StackPanel x:Name="StatList" Orientation="Horizontal" VerticalAlignment="Center"/>
        <StackPanel Grid.Column="1" Orientation="Horizontal" VerticalAlignment="Center">
          <TextBlock Text="Pendientes" Foreground="{DynamicResource Ink2}" FontSize="12" Margin="0,0,6,0" VerticalAlignment="Center"/>
          <Border x:Name="QueuePill" CornerRadius="4" Padding="7,0" Background="{DynamicResource Subtle}">
            <TextBlock x:Name="QueueText" Text="0" FontSize="12" FontWeight="SemiBold"/>
          </Border>
        </StackPanel>
      </Grid>
    </Border>
  </Grid>
</Window>
'@

# ---------- tools: each folder in tools\ brings its tool.json and tool.ps1; the core knows none of them by name
$script:AppDir = $PSScriptRoot
function Get-Tools([string]$Dir) {
    $seen = @{}; $taken = @(foreach ($t in $Tweaks) { $t.Cat }) + @('all', 'tools', 'log')
    foreach ($f in Get-ChildItem -LiteralPath $Dir -Filter 'tool.json' -Recurse -ErrorAction SilentlyContinue | Sort-Object FullName) {
        try {
            $m = [IO.File]::ReadAllText($f.FullName, [Text.Encoding]::UTF8) | ConvertFrom-Json
            $miss = @(foreach ($k in 'id', 'kind', 'category', 'name', 'icon', 'view', 'risk', 'requiresAdmin', 'reversible', 'undo') { if ($null -eq $m.$k) { $k } })
            if ($miss.Count) { throw "faltan $($miss -join ', ')" }
            if ($m.risk -notin 'safe', 'moderate', 'advanced') { throw "riesgo desconocido: $($m.risk)" }
            if ($seen.ContainsKey($m.id)) { throw "id repetido: $($m.id)" }
            # page keys are case-insensitive: "apps" would overwrite the "Apps" tweaks tab
            if ($m.id -in $taken -or $m.id -like 'h-*' -or $m.id -like 'c-*') { throw "id reservado: $($m.id)" }
            $seen[$m.id] = $true
            $m | Add-Member -NotePropertyName Dir -NotePropertyValue $f.DirectoryName
            $m
        } catch { Write-Log "Herramienta no cargada ($($f.Directory.Name)): $($_.Exception.Message)" 'WARN' }   # one broken tool doesn't take down the rest
    }
}
$script:Tools = @(Get-Tools (Join-Path $PSScriptRoot 'tools'))
# PS 5.1: ConvertFrom-Json returns the list as a single object; going through a variable unrolls it
$ToolCats = @(try { $j = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'tools\categories.json'), [Text.Encoding]::UTF8) | ConvertFrom-Json; $j } catch { })
function ConvertTo-PageDef($m) {
    @{ Label = Get-ToolText $m.name; Icon = $m.icon; Module = $m.view; Color = $m.color; OnShow = $m.onShow; Tool = $m
       Title = $(if ($m.title) { Get-ToolText $m.title } else { Get-ToolText $m.name }); Desc = Get-ToolText $m.summary }
}
function Get-CatTools([string]$Cat) { @($script:Tools | Where-Object category -eq $Cat | Sort-Object { [int]$_.order }) }

# Pages: the navigation only has Home, History and the categories from tools\categories.json. Each category opens its
# page (a "hub") with its tools and tweak groups; if it has only one, that one opens directly.
$Pages = [ordered]@{}
foreach ($c in @($ToolCats | Sort-Object { [int]$_.order })) {
    $items = @()
    foreach ($m in Get-CatTools $c.id) { $items += [pscustomobject]@{ Order = [int]$m.order; Key = $m.id; Def = (ConvertTo-PageDef $m) } }
    foreach ($g in @($c.tweaks)) {
        if (-not $g) { continue }
        $items += [pscustomobject]@{ Order = [int]$g.order; Key = $g.id; Def = @{ Tab = $g.id; Color = "Cat-$($g.id)"; Label = (Get-ToolText $g.name); Title = (Get-ToolText $g.name); Desc = (Get-ToolText $g.summary); Icon = $g.icon } }
    }
    $items = @($items | Sort-Object { [bool]$_.Def.Tab }, Order)   # what does something first, then the groups of tweaks
    if ($c.id -eq 'start') { foreach ($it in $items) { $it.Def.Nav = $true; $Pages[$it.Key] = $it.Def }; continue }
    if (-not $items.Count) { continue }
    $hub = "c-$($c.id)"; $col = if ($c.color) { $c.color } else { 'Accent' }
    foreach ($it in $items) { if (-not $it.Def.Color) { $it.Def.Color = $col } }
    $Pages[$hub] = @{ Label = (Get-ToolText $c.name); Title = (Get-ToolText $c.name); Desc = (Get-ToolText $c.summary); Icon = $c.icon; Color = $col; Nav = $true; Hub = [Collections.ArrayList]@($items | ForEach-Object { $_.Key }) }
    foreach ($it in $items) { $it.Def.Parent = $hub; $Pages[$it.Key] = $it.Def }
}
# core pages: all tweaks together (with filters), backups and profiles, and the activity log (with technical details)
$Pages['all'] = @{ Tab = 'all'; Icon = 'sliders-horizontal'; Color = 'Accent'; Label = 'Todos los ajustes'; Title = 'Todos los ajustes'; Desc = 'Los 61 ajustes en una lista, con filtros por grupo.' }
$Pages['tools'] = @{ Label = 'Copias y perfiles'; Icon = 'archive'; Title = 'Copias y perfiles'; Desc = 'Punto de restauración, perfiles para otros equipos y copias de seguridad.'; Parent = 'c-system'; Color = 'Cat-Sistema' }
$Pages['log'] = @{ Label = 'Actividad'; Icon = 'scroll'; Title = 'Actividad'; Desc = 'Lo que ha hecho el panel en esta sesión.'; Parent = 'c-system'; Color = 'Cat-Sistema'; ProOnly = $true }
if ($Pages.Contains('c-system')) { [void]$Pages['c-system'].Hub.Add('tools'); [void]$Pages['c-system'].Hub.Add('log') }
$ToolDefs = @(
    @{ Icon = 'clock-counter-clockwise'; Name = 'Punto de restauración'; Desc = 'Una copia del sistema a la que volver si algo sale mal.'; Button = 'Crear punto'; Admin = $true
       Action = { if (Confirm-Admin) { Start-PanelJob 'New-RestorePoint' -Title 'Creando el punto de restauración' } } }
    @{ Icon = 'export'; Name = 'Exportar perfil'; Desc = 'Los ajustes que tienes activados, en un .json para otro PC o una instalación nueva.'; Button = 'Exportar'; Admin = $false
       Action = {
           $dlg = New-Object Microsoft.Win32.SaveFileDialog
           $dlg.FileName = 'optieleven-profile.json'; $dlg.Filter = T 'Perfil de OptiEleven (*.json)|*.json'
           if ($dlg.ShowDialog($window)) {
               $ids = @($script:Rows.Values | Where-Object { $_.Switch.IsChecked } | ForEach-Object { $_.Tweak.Id })
               Export-Profile $dlg.FileName $ids
               Write-Log "Perfil exportado con $($ids.Count) ajustes: $($dlg.FileName)" 'OK'
           } } }
    @{ Icon = 'tray-arrow-down'; Name = 'Importar perfil'; Desc = 'Deja los interruptores como en el perfil. Revisa la hoja de cambios y aplica.'; Button = 'Importar'; Admin = $false
       Action = {
           $dlg = New-Object Microsoft.Win32.OpenFileDialog
           $dlg.Filter = T 'Perfil de OptiEleven (*.json)|*.json'
           if ($dlg.ShowDialog($window)) {
               $ids = Import-Profile $dlg.FileName
               foreach ($row in $script:Rows.Values) { if ($null -ne $row.Applied) { $row.Switch.IsChecked = $ids -contains $row.Tweak.Id } }
               Update-Pending
               Write-Log "Perfil cargado ($($ids.Count) ajustes). Revisa la hoja de cambios y pulsa Aplicar." 'OK'
               Select-NavKey 'all'
           } } }
    @{ Icon = 'folder-open'; Name = 'Explorador de Windows'; Desc = 'Reinicia la barra de tareas y el escritorio para ver los cambios de interfaz.'; Button = 'Reiniciar'; Admin = $true
       Action = { if (Confirm-Admin) { Start-PanelJob 'Restart-Explorer' -Title 'Reiniciando el Explorador' } } }
    @{ Icon = 'archive'; Name = 'Copias de seguridad'; Desc = 'La carpeta con el estado original de cada ajuste y el registro del panel.'; Button = 'Abrir carpeta'; Admin = $false
       Action = { Open-Outside $script:Root } }
)

try {
    # the window shows in the taskbar as OptiEleven, with its logo, not as just another PowerShell window
    try { [void][GP.Shell]::SetCurrentProcessExplicitAppUserModelID('OptiEleven.Panel') } catch {}
    # fixed window texts: translated in the XAML before loading it (x:Name values are left alone)
    $script:Motion = [GP.Look]::Animations()   # Settings > Accessibility > Visual effects > Animation effects
    foreach ($node in $xaml.SelectNodes('//*')) {
        foreach ($a in @($node.Attributes)) {
            if ($a.LocalName -eq 'Duration' -and -not $script:Motion) { $a.Value = '0:0:0' }
            if ($a.LocalName -in 'Text', 'Content', 'ToolTip', 'Title', 'Header', 'AutomationProperties.Name' -and $a.NamespaceURI -eq '' -and $a.Value -and -not $a.Value.StartsWith('{')) { $a.Value = T $a.Value }
        }
    }
    $window = [Windows.Markup.XamlReader]::Load((New-Object System.Xml.XmlNodeReader $xaml))
    # Windows keeps the window out of sight (cloaked) until its first page is drawn, and the notice of OptiEleven.exe goes just before it shows:
    # never the two at the same time, nor an empty window. This is the first ContentRendered: no other one can fail before it.
    function Set-Cloak([bool]$On) { $h = (New-Object Windows.Interop.WindowInteropHelper $window).Handle; $v = [int]$On; if ($h -ne [IntPtr]::Zero) { [void][GP.Dwm]::DwmSetWindowAttribute($h, 13, [ref]$v, 4) } }
    $window.Add_SourceInitialized({ Set-Cloak $true })
    $window.Add_ContentRendered({ if ($script:Splash) { $script:Splash::Close() }; Set-Cloak $false })
    # An error inside a button must not close the whole panel: it is logged, the user is told and the window stays open.
    $window.Dispatcher.Add_UnhandledException({
        param($src, $e)
        $e.Handled = $true
        $ex = $e.Exception; while ($ex.InnerException) { $ex = $ex.InnerException }
        if ($script:Splash) { $script:Splash::Close() }; Set-Cloak $false   # if it was still opening
        try { Write-Log "Error inesperado: $($ex.Message)" 'ERROR' } catch {}
        try { if ($script:Busy) { Set-Busy $false } } catch {}
        try { [void][Windows.MessageBox]::Show($window, (T 'Algo ha fallado, pero el panel sigue abierto. Los detalles están en Actividad (activa «Mostrar detalles técnicos»).') + "`n`n$($ex.Message)", 'OptiEleven', 'OK', 'Warning') } catch {}
    })
    if ($script:Rtl) { $window.FlowDirection = 'RightToLeft' }
    $wa = [System.Windows.SystemParameters]::WorkArea
    $window.Height = [math]::Min($window.Height, $wa.Height - 24)
    $window.Width  = [math]::Min($window.Width, $wa.Width - 24)
    $ui = @{}
    foreach ($n in 'Root', 'TitleRow', 'TitleMark', 'Layer', 'SearchBox', 'SearchHint', 'SearchKey', 'SearchPopup', 'SearchList', 'Crumb', 'BtnCrumb', 'InfoHost', 'Nav', 'BrandMark', 'BtnLang', 'LangIcon', 'LangCode', 'ProRow', 'ProIcon', 'ProSwitch', 'LedgerStats','BtnAdmin', 'AdminChip', 'AdminIcon', 'AdminTitle', 'BtnTheme', 'ThemeIcon', 'BtnSettings', 'SettingsIcon','PageIcon', 'PageTitle', 'PageDesc', 'PresetBar', 'BtnRec', 'BtnComp',
                   'Tabs', 'TabScroll', 'TweakPage', 'TweakList', 'ToolsPage', 'ToolGrid', 'LogPage', 'Log', 'ModulePage', 'ModuleHost', 'Rail', 'Detail',
                   'Ledger', 'LedgerSub', 'LedgerCount', 'LedgerApply', 'LedgerRevert', 'LedgerReboot', 'LedgerGrid', 'LedgerList', 'BtnDiscard', 'BtnApply',
                   'StatList', 'QueuePill', 'QueueText') {
        $ui[$n] = $window.FindName($n)
    }
    $script:LogBox = $ui.Log
    # small screens and 150-200 % scaling: the minimum never exceeds the work area, the navigation column narrows
    # below 1100 DIP, and so does the side rail; the preset buttons go under the title (next to it they left it no room)
    function Set-MinSize([double]$Width, [double]$Height) { $window.MinWidth = [math]::Min([double]900, $Width - 24); $window.MinHeight = [math]::Min([double]500, $Height - 24) }
    Set-MinSize $wa.Width $wa.Height
    $window.Add_DpiChanged({ param($src, $e) $a = [GP.Place]::WorkArea((New-Object Windows.Interop.WindowInteropHelper $window).Handle); Set-MinSize ($a[0] / $e.NewDpi.DpiScaleX) ($a[1] / $e.NewDpi.DpiScaleY) })   # another screen
    # Settings > Accessibility > Text size. Everything grows with the text, and only as far as the window still has room for the smallest layout
    $script:TextSize = 1.0; $script:Zoom = 1.0
    function Get-Zoom([double]$TextSize, [double]$Width, [double]$Height) { [math]::Round([math]::Max([double]1, [math]::Min($TextSize, [math]::Min($Width / 900, $Height / 500))), 2) }
    function Set-Zoom {
        $z = Get-Zoom $script:TextSize $window.ActualWidth $window.ActualHeight; if ($z -eq $script:Zoom) { return }
        $script:Zoom = $z; $ui.Root.LayoutTransform = [Windows.Media.ScaleTransform]::new($z, $z)
        if ($ui.TitleRow.Height.Value) { $ui.TitleRow.Height = [Windows.GridLength]::new(32 / $z) }   # as tall as the buttons that Windows draws in it
    }
    $script:NavCol = $window.FindName('NavCol')
    $script:FitLayout = { Set-Zoom; $room = $window.ActualWidth / $script:Zoom
        $w = if ($room -lt 1100) { 200 } else { 260 }; if ($script:NavCol -and $script:NavCol.Width.Value -ne $w) { $script:NavCol.Width = [Windows.GridLength]::new($w) }
        $narrow = $room -lt 1100
        $ui.Rail.Width = if ($room -lt 900) { 220 } elseif ($narrow) { 270 } else { 340 }
        [Windows.Controls.Grid]::SetRow($ui.PresetBar, [int]$narrow); [Windows.Controls.Grid]::SetColumn($ui.PresetBar, [int](-not $narrow))
        [Windows.Controls.Grid]::SetColumnSpan($ui.PresetBar, 1 + [int]$narrow); $ui.PresetBar.Margin = if ($narrow) { '0,12,0,0' } else { '20,0,0,0' }
    }
    $window.Add_SizeChanged($script:FitLayout)
    # Pro view: keys, services, tasks and paths. Without it, the panel shows only what you need to decide.
    $script:ProFile = Join-Path $script:Root 'pro.txt'
    $script:Pro = (Read-Pref 'pro.txt') -notin '', 'off'
    $script:ProOnly = @()
    $FgProp = [Windows.Controls.TextBlock]::ForegroundProperty
    $BgProp = [Windows.Controls.Border]::BackgroundProperty
    $FillProp = [Windows.Shapes.Shape]::FillProperty

    # ---------- shared building blocks (the modules use them too)
    function New-Text([string]$Text, [double]$Size = 14, [string]$Brush = 'Ink', [string]$Weight = 'Normal') {
        $tb = [Windows.Controls.TextBlock]::new()
        $tb.Text = (T $Text); $tb.FontSize = $Size; $tb.FontWeight = $Weight; $tb.TextWrapping = 'Wrap'
        $tb.SetResourceReference($FgProp, $Brush)
        $tb
    }
    function New-Mono([string]$Text, [double]$Size = 13, [string]$Brush = 'Ink') {
        $tb = New-Text $Text $Size $Brush; $tb.FontFamily = $window.FindResource('Mono'); $tb.TextWrapping = 'NoWrap'; $tb
    }
    # Icons: Segoe Fluent Icons, the Windows 11 icon font, for everything functional (the usual names
    # map to their glyph); Simple Icons (CC0, assets\icons.json) only for brands, which get their real color.
    $IconGlyphs = @{
        'app-window' = 0xECAA; 'archive' = 0xE7B8; 'arrow-circle-down' = 0xE896; 'arrow-circle-up' = 0xE898; 'arrow-counter-clockwise' = 0xE7A7
        'arrows-clockwise' = 0xE72C; 'arrows-counter-clockwise' = 0xE777; 'arrows-down-up' = 0xE8CB; 'arrows-in' = 0xE73F; 'battery-warning' = 0xE83F
        'brackets-curly' = 0xE943; 'broadcast' = 0xEC05; 'broom' = 0xEA99; 'browser' = 0xE774; 'browsers' = 0xE774; 'bug' = 0xEBE8; 'calendar-x' = 0xE787
        'chat-circle-dots' = 0xE8F2; 'check' = 0xE73E; 'circuitry' = 0xE964; 'clock-counter-clockwise' = 0xE81C; 'cloud' = 0xE753; 'cloud-arrow-down' = 0xE753
        'cloud-slash' = 0xE753; 'code' = 0xE943; 'copy' = 0xE8C8; 'cpu' = 0xE964; 'crosshair' = 0xE707; 'cube' = 0xE7B8; 'device-mobile' = 0xE8EA; 'devices' = 0xE772
        'download' = 0xE896; 'download-simple' = 0xE896; 'export' = 0xEDE1; 'eye-slash' = 0xED1A; 'file-pdf' = 0xEA90; 'files' = 0xE7C3; 'file-text' = 0xE8A5
        'file-zip' = 0xE7B8; 'film-strip' = 0xE8B2; 'fire' = 0xECAD; 'first-aid-kit' = 0xE95E; 'floppy-disk' = 0xE74E; 'folder-dashed' = 0xE8B7; 'folder-open' = 0xED25
        'folder-user' = 0xE8B7; 'folder' = 0xE8B7; 'game-controller' = 0xE7FC; 'gauge' = 0xEC4A; 'gear-six' = 0xE713; 'globe' = 0xE774; 'globe-simple' = 0xE774
        'graphics-card' = 0xF211; 'hard-drive' = 0xEDA2; 'hard-drives' = 0xEDA2; 'headset' = 0xE95B; 'house-line' = 0xE80F; 'image' = 0xE8B9; 'images' = 0xE8B9
        'joystick' = 0xE7FC; 'keyboard' = 0xE765; 'laptop' = 0xE7F8; 'layout' = 0xE8A9; 'lightning' = 0xE945; 'list-dashes' = 0xE8FD; 'lock-simple' = 0xE72E
        'magic-wand' = 0xE771; 'magnifying-glass' = 0xE721; 'map-pin' = 0xE707; 'megaphone' = 0xE789; 'memory' = 0xEEA0; 'microphone-slash' = 0xF781
        'microsoft-teams-logo' = 0xE716; 'microsoft-word-logo' = 0xE8A5; 'monitor-play' = 0xE7F4; 'moon' = 0xE708; 'moon-stars' = 0xE708; 'mouse' = 0xE962
        'music-notes' = 0xE8D6; 'network' = 0xE839; 'newspaper' = 0xE7C3; 'package' = 0xE7B8; 'paint-brush' = 0xE790; 'play-circle' = 0xE768; 'plugs' = 0xE83E
        'plugs-connected' = 0xE83E; 'plus' = 0xE710; 'power' = 0xE7E8; 'printer' = 0xE749; 'pulse' = 0xE9D9; 'puzzle-piece' = 0xEA86; 'ranking' = 0xE9D2
        'record' = 0xE7C8; 'rocket-launch' = 0xE945; 'scissors' = 0xE8C6; 'scroll' = 0xE7C3; 'share-network' = 0xE72D; 'shield-check' = 0xEA18; 'shield-slash' = 0xE83D
        'sign-in' = 0xE785; 'sliders-horizontal' = 0xE9E9; 'speaker-high' = 0xE767; 'stethoscope' = 0xE95E; 'storefront' = 0xE719; 'sun' = 0xE706; 'sun-horizon' = 0xE706
        'terminal' = 0xE756; 'terminal-window' = 0xE756; 'thermometer' = 0xE9CA; 'timer' = 0xE916; 'toggle-left' = 0xE9E9; 'trash' = 0xE74D; 'trash-simple' = 0xE74D
        'tray-arrow-down' = 0xE8B5; 'tree-structure' = 0xE8A4; 'usb' = 0xE88E; 'warning-octagon' = 0xE7BA; 'wave-sine' = 0xE9D9; 'wifi-high' = 0xE701; 'wifi-x' = 0xEB55
        'windows-logo' = 0xE7F4; 'wrench' = 0xE90F; 'x-circle' = 0xEA39; 'x-square' = 0xE711; 'info' = 0xE946; 'warning' = 0xE7BA; 'error' = 0xE783
        'chevron' = 0xE76C; 'chevron-down' = 0xE70D; 'chevron-up' = 0xE70E; 'search' = 0xE721; 'history' = 0xE81C; 'admin' = 0xE7EF; 'apps' = 0xE71D; 'eraser' = 0xE75C
    }
    if ($script:Rtl) { $IconGlyphs['chevron'] = 0xE76B }
    $script:IconData = $null; $script:GeoCache = @{}
    try { $script:IconData = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'assets\icons.json') -Raw -Encoding UTF8 | ConvertFrom-Json } catch {}
    function New-Icon($Code, [double]$Size = 18, [string]$Brush = 'Ink2') {
        if ($Code -is [string] -and $IconGlyphs.ContainsKey($Code)) { $Code = $IconGlyphs[$Code] }
        if ($Code -is [string] -and $script:IconData -and $script:IconData.PSObject.Properties[$Code]) {
            $ic = $script:IconData.$Code
            if (-not $script:GeoCache.ContainsKey($Code)) { $geo = [Windows.Media.Geometry]::Parse($ic.d); $geo.Freeze(); $script:GeoCache[$Code] = $geo }
            $p = [Windows.Shapes.Path]::new(); $p.Data = $script:GeoCache[$Code]
            if ($BrandColors.ContainsKey($Code) -and $Brush -eq 'Ink2') { $Brush = "Brand-$Code" }
            $p.SetResourceReference($FillProp, $Brush)
            $c = [Windows.Controls.Canvas]::new(); $c.Width = $ic.vb; $c.Height = $ic.vb; [void]$c.Children.Add($p)
            $v = [Windows.Controls.Viewbox]::new(); $v.Width = $Size; $v.Height = $Size; $v.Child = $c; $v.VerticalAlignment = 'Center'
            $v.FlowDirection = 'LeftToRight'   # a drawing is not mirrored in Arabic
            return $v
        }
        if ($Code -is [string]) { $Code = 0xE713 }
        $tb = [Windows.Controls.TextBlock]::new()
        $tb.Text = [string][char]$Code; $tb.FontSize = $Size; $tb.FontFamily = $window.FindResource('Icons'); $tb.VerticalAlignment = 'Center'
        $tb.SetResourceReference($FgProp, $Brush)
        $tb
    }
    function New-BtnIcon($Code, [double]$Size = 18) {
        # icon that takes the button's text color (so it dims like the text when the button is disabled)
        $ic = New-Icon $Code $Size 'Ink'
        $bd = [Windows.Data.Binding]::new('Foreground'); $bd.RelativeSource = [Windows.Data.RelativeSource]::new([Windows.Data.RelativeSourceMode]::FindAncestor, [Windows.Controls.Button], 1)
        if ($ic -is [Windows.Controls.Viewbox]) { [void]$ic.Child.Children[0].SetBinding($FillProp, $bd) } else { [void]$ic.SetBinding($FgProp, $bd) }
        $ic
    }
    function Set-IconBrush($Icon, [string]$Brush) {
        if ($Icon -is [Windows.Controls.Viewbox]) { $Icon.Child.Children[0].SetResourceReference($FillProp, $Brush) }
        else { $Icon.SetResourceReference($FgProp, $Brush) }
    }
    function New-IconWell($Code, [double]$Box = 38, [string]$Brush = 'Ink2') {
        # a category color tints the icon and gives it a soft rounded well; brands keep their own color
        $w = [Windows.Controls.Border]::new(); $w.Width = $Box; $w.Height = $Box; $w.VerticalAlignment = 'Center'
        if (-not $Brush) { $Brush = 'Ink2' }
        if ($Brush -like 'Cat-*' -or $Brush -eq 'Accent') { $w.CornerRadius = [math]::Round($Box * 0.3); $w.SetResourceReference($BgProp, $(if ($Brush -eq 'Accent') { 'AccentSoft' } else { "Soft$Brush" })) }
        $isBrand = $Code -is [string] -and $Code -like 'brand-*'
        $ic = New-Icon $Code ([math]::Round($Box * $(if ($isBrand) { 0.6 } else { 0.5 }))) $(if ($Brush -eq 'Ink2' -and -not $isBrand) { 'Ink' } else { $Brush })
        $ic.HorizontalAlignment = 'Center'; $w.Child = $ic
        $w
    }
    function New-Chip([string]$Text, [string]$Bg = 'Paper3', [string]$Fg = 'Ink2') {
        $c = [Windows.Controls.Border]::new(); $c.CornerRadius = 4; $c.Padding = '8,2,8,3'; $c.Margin = '0,0,6,0'; $c.VerticalAlignment = 'Center'
        $c.SetResourceReference($BgProp, $Bg)
        $t = New-Text $Text 12 $Fg 'SemiBold'; $t.TextWrapping = 'NoWrap'; $c.Child = $t
        $c
    }
    function Set-Chip($Chip, [string]$Text, [string]$Bg, [string]$Fg) {
        if (-not $Text) { $Chip.Visibility = 'Collapsed'; return }
        $Chip.Visibility = 'Visible'; $Chip.Child.Text = (T $Text)
        $Chip.SetResourceReference($BgProp, $Bg); $Chip.Child.SetResourceReference($FgProp, $Fg)
    }
    function New-Btn([string]$Text, [switch]$Primary) {
        $b = [Windows.Controls.Button]::new()
        $b.Style = $window.FindResource($(if ($Primary) { 'BtnPrimary' } else { 'Btn' })); $b.Content = (T $Text)
        $b
    }
    function New-Section([string]$Text) { $t = New-Text $Text 18 'Ink' 'SemiBold'; $t.FontFamily = $window.FindResource('Display'); $t.Margin = '0,22,0,8'; $t }
    function New-Ruled { $s = [Windows.Controls.Border]::new(); $s.SetResourceReference([Windows.Controls.Border]::BorderBrushProperty, 'Rule'); $s.BorderThickness = '0,1,0,0'; $s.Margin = '0,0,0,8'; $s }
    function New-Cols([string[]]$Widths) {
        $g = [Windows.Controls.Grid]::new()
        foreach ($w in $Widths) {
            $cd = [Windows.Controls.ColumnDefinition]::new()
            if ($w -eq '*') { $cd.Width = [Windows.GridLength]::new(1, [Windows.GridUnitType]::Star) }
            elseif ($w -match '^(\d+)\*$') { $cd.Width = [Windows.GridLength]::new([double]$Matches[1], [Windows.GridUnitType]::Star) }
            elseif ($w -eq 'Auto') { $cd.Width = [Windows.GridLength]::Auto }
            else { $cd.Width = [Windows.GridLength]::new([double]$w) }
            $g.ColumnDefinitions.Add($cd)
        }
        $g
    }
    function Add-At($Grid, $El, [int]$Col) { [Windows.Controls.Grid]::SetColumn($El, $Col); [void]$Grid.Children.Add($El); $El }
    # an icon with a text next to it has no name for a screen reader: it takes the one of the text, also when it changes
    function Set-BtnLabel($Btn, $Text) { [Windows.Automation.AutomationProperties]::SetLabeledBy($Btn, $Text) }
    # makes a card work as a button ($Do gets it as the first argument, with $Tag in it)
    function New-Bare($Content, [string]$Name, $Tag, [scriptblock]$Do) {
        $b = [Windows.Controls.Button]::new(); $b.Style = $window.FindResource('Bare'); $b.Content = $Content; $b.Tag = $Tag
        [Windows.Automation.AutomationProperties]::SetName($b, (T $Name)); $b.Add_Click($Do); $b
    }
    # Narrator and voice control "toggle" a switch without the Click event that every switch here listens to: it moved and did nothing.
    # IsCurrent: the user changed it (a click or the toggle action), not our code. A click has already raised Click when the queued check runs.
    function Add-ToggleClick {
        $tb = [Windows.Controls.Primitives.ToggleButton]
        [Windows.EventManager]::RegisterClassHandler($tb, [Windows.Controls.Primitives.ButtonBase]::ClickEvent, [Windows.RoutedEventHandler] {
            param($src)
            $script:TogglePending = $null
            if (-not $src.TemplatedParent) { $src.IsChecked = $src.IsChecked }   # makes it the local value: going back to that one would not count as IsCurrent
        })
        $moved = [Windows.RoutedEventHandler] {
            param($src)
            if ($src.TemplatedParent -or -not [Windows.DependencyPropertyHelper]::GetValueSource($src, [Windows.Controls.Primitives.ToggleButton]::IsCheckedProperty).IsCurrent) { return }
            $script:TogglePending = $src
            [void]$src.Dispatcher.BeginInvoke([Action] {
                $s = $script:TogglePending; $script:TogglePending = $null
                if ($s) { $s.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Primitives.ButtonBase]::ClickEvent, $s)) }
            })
        }
        foreach ($ev in $tb::CheckedEvent, $tb::UncheckedEvent) { [Windows.EventManager]::RegisterClassHandler($tb, $ev, $moved) }
    }
    Add-ToggleClick
    function New-Switch { $s = [Windows.Controls.Primitives.ToggleButton]::new(); $s.Style = $window.FindResource('Switch'); $s.VerticalAlignment = 'Center'; $s }
    function New-Timer([double]$Seconds, [scriptblock]$Tick) {
        $t = New-Object System.Windows.Threading.DispatcherTimer; $t.Interval = [TimeSpan]::FromSeconds($Seconds); $t.Add_Tick($Tick); $t
    }
    # Slow work in the background: $Work runs on another thread (it can't see the panel's functions: it must be self-contained) and
    # $Done gets its result back on the window thread, which doesn't freeze in the meantime.
    # $Progress (optional) is a shared table that $Work can fill in and $OnTick can read.
    $script:BgJobs = [Collections.Generic.List[object]]::new()
    $script:BgTimer = $null
    function Start-Bg([scriptblock]$Work, [object[]]$ArgList = @(), [scriptblock]$Done, [hashtable]$Progress, [scriptblock]$OnTick) {
        $ps = [powershell]::Create()
        [void]$ps.AddScript($Work.ToString())
        foreach ($a in $ArgList) { [void]$ps.AddArgument($a) }
        if ($null -ne $Progress) { [void]$ps.AddParameter('P', $Progress) }   # by name: the $Work blocks that use it call it $P
        Add-BgJob @{ Ps = $ps; Handle = $ps.BeginInvoke(); Done = $Done; Tick = $OnTick; Progress = $Progress }
    }
    function Add-BgJob([hashtable]$Job) {
        $script:BgJobs.Add($Job)
        if (-not $script:BgTimer) {
            $script:BgTimer = [System.Windows.Threading.DispatcherTimer]::new(); $script:BgTimer.Interval = [TimeSpan]::FromMilliseconds(120)
            $script:BgTimer.Add_Tick({
                foreach ($j in @($script:BgJobs)) {
                    if ($j.Tick) { try { & $j.Tick $j.Progress } catch { if (-not $j.TickErr) { $j.TickErr = $true; Write-Log "Segundo plano: $($_.Exception.Message)" 'WARN' } } }
                    if (-not $j.Handle.IsCompleted) { continue }
                    [void]$script:BgJobs.Remove($j)
                    $res = $null; $err = $null
                    try { $res = @($j.Ps.EndInvoke($j.Handle)) } catch { $err = $_.Exception.InnerException; if (-not $err) { $err = $_.Exception } }
                    # non-terminating errors of the job (they don't reach EndInvoke) would be lost otherwise
                    try { foreach ($e in @($j.Ps.Streams.Error | Select-Object -First 5)) { Write-Log "Segundo plano: $($e.Exception.Message)" 'WARN' } } catch { Write-Log "Segundo plano: $($_.Exception.Message)" 'WARN' }
                    $j.Ps.Dispose()
                    if ($err) { Write-Log "Segundo plano: $($err.Message)" 'WARN' }
                    if ($j.Done) { try { & $j.Done $res } catch { Write-Log "Segundo plano: $($_.Exception.Message)" 'ERROR' } }
                }
                if ($script:BgJobs.Count -eq 0) { $script:BgTimer.Stop() }
            })
        }
        $script:BgTimer.Start()
    }
    function New-ActionRow($Icon, [string]$Title, [string]$Desc, $Action) {
        $row = [Windows.Controls.Border]::new(); $row.Style = $window.FindResource('RuleRow')
        $g = New-Cols @('54', '*', 'Auto')
        [void](Add-At $g (New-IconWell $Icon) 0)
        $sp = [Windows.Controls.StackPanel]::new(); $sp.VerticalAlignment = 'Center'
        [void]$sp.Children.Add((New-Text $Title 14.5 'Ink' 'SemiBold'))
        if ($Desc) { $d = New-Text $Desc 13.5 'Muted'; $d.Margin = '0,2,0,0'; [void]$sp.Children.Add($d) }
        [void](Add-At $g $sp 1)
        if ($Action) {
            $Action.Margin = '16,0,0,0'; $Action.VerticalAlignment = 'Center'; [void](Add-At $g $Action 2)
            foreach ($x in @($Action) + @($Action.Children)) { if ($x -is [Windows.Controls.Primitives.ToggleButton]) { [Windows.Automation.AutomationProperties]::SetName($x, (T $Title)) } }
        }
        $row.Child = $g
        $row
    }
    function Get-ExeIcon([string]$Path, [int]$Size = 24) {
        try {
            $exe = ($Path -replace '^"([^"]+)".*$', '$1') -replace '\s+--?.*$', ''
            if (-not (Test-Path -LiteralPath $exe)) { return $null }
            $ico = [System.Drawing.Icon]::ExtractAssociatedIcon($exe)
            try { $src = [System.Windows.Interop.Imaging]::CreateBitmapSourceFromHIcon($ico.Handle, [Windows.Int32Rect]::Empty, [Windows.Media.Imaging.BitmapSizeOptions]::FromWidthAndHeight($Size, $Size)); $src.Freeze() }
            finally { $ico.Dispose() }   # frees the HICON: the BitmapSource already has its own copy
            $img = [Windows.Controls.Image]::new(); $img.Source = $src; $img.Width = $Size; $img.Height = $Size
            $img
        }
        catch { $null }
    }
    # entrance micro-animation: fades in and rises a few pixels, with an optional delay to stagger lists
    $script:EaseOut = [Windows.Media.Animation.CubicEase]::new(); $script:EaseOut.EasingMode = 'EaseOut'; $script:EaseOut.Freeze()
    function Start-FadeIn($El, [double]$DelayMs = 0, [double]$Rise = 10) {
        if (-not $script:Motion -or -not $window.IsVisible) { return }   # opening: the first drawing already has everything in its place
        $dur = [Windows.Duration][TimeSpan]::FromMilliseconds(260); $begin = [TimeSpan]::FromMilliseconds($DelayMs)
        $o = [Windows.Media.Animation.DoubleAnimation]::new(0, 1, $dur); $o.BeginTime = $begin; $o.EasingFunction = $script:EaseOut
        $El.Opacity = 0
        $El.BeginAnimation([Windows.UIElement]::OpacityProperty, $o)
        if ($Rise -gt 0) {
            $tt = [Windows.Media.TranslateTransform]::new(0, $Rise); $El.RenderTransform = $tt
            $m = [Windows.Media.Animation.DoubleAnimation]::new($Rise, 0, $dur); $m.BeginTime = $begin; $m.EasingFunction = $script:EaseOut
            $tt.BeginAnimation([Windows.Media.TranslateTransform]::YProperty, $m)
        }
    }
    # loading indicator: a spinning arc and a text, so the window never looks hung
    function New-Spinner([double]$Size = 22) {
        $arc = [Windows.Shapes.Path]::new(); $arc.Data = [Windows.Media.Geometry]::Parse('M 11,2 A 9,9 0 1 1 2,11'); $arc.Width = 22; $arc.Height = 22
        $arc.StrokeThickness = 3; $arc.StrokeStartLineCap = 'Round'; $arc.StrokeEndLineCap = 'Round'; $arc.SetResourceReference([Windows.Shapes.Shape]::StrokeProperty, 'Accent')
        $rot = [Windows.Media.RotateTransform]::new(0, 11, 11); $arc.RenderTransform = $rot
        $spin = [Windows.Media.Animation.DoubleAnimation]::new(0, 360, [Windows.Duration][TimeSpan]::FromSeconds(0.9)); $spin.RepeatBehavior = [Windows.Media.Animation.RepeatBehavior]::Forever
        # only while it is on screen, and stopping its clock: a spinner taken off the page kept turning, and the window drawing frames, until the
        # garbage collector came by (BeginAnimation with $null lets go of the clock but does not stop it)
        $clock = $spin.CreateClock(); $clock.Controller.Stop(); $rot.ApplyAnimationClock([Windows.Media.RotateTransform]::AngleProperty, $clock); $arc.Tag = $clock.Controller
        $arc.Add_IsVisibleChanged({ param($src, $e) if ($e.NewValue) { $src.Tag.Begin() } else { $src.Tag.Stop() } })
        $vb = [Windows.Controls.Viewbox]::new(); $vb.Width = $Size; $vb.Height = $Size; $vb.Child = $arc; $vb.VerticalAlignment = 'Center'
        $vb
    }
    function New-Loader([string]$Text) {
        $sp = [Windows.Controls.StackPanel]::new(); $sp.Orientation = 'Horizontal'; $sp.Margin = '4,24,0,24'
        $tb = New-Text $Text 14.5 'Ink2' 'Medium'; $tb.VerticalAlignment = 'Center'; $tb.Margin = '14,0,0,0'
        [void]$sp.Children.Add((New-Spinner 22)); [void]$sp.Children.Add($tb)
        $sp
    }
    # Working overlay inside the panel (not another window): dims what's behind, spinning circle in the middle, what it is
    # doing and a bar. Returns its parts so the text can be updated; Close-Working removes it.
    function Show-Working([string]$Title, [string]$Detail, [scriptblock]$OnCancel) {
        $ov = [Windows.Controls.Grid]::new()
        [Windows.Controls.Grid]::SetRowSpan($ov, 10); [Windows.Controls.Grid]::SetColumnSpan($ov, 10); [Windows.Controls.Panel]::SetZIndex($ov, 90)
        $ov.Background = [Windows.Media.SolidColorBrush]::new([Windows.Media.Color]::FromArgb(0x80, 0x00, 0x00, 0x00))
        $card = [Windows.Controls.Border]::new(); $card.CornerRadius = 8; $card.Padding = '36,32,36,28'; $card.Width = 420; $card.BorderThickness = 1
        $card.HorizontalAlignment = 'Center'; $card.VerticalAlignment = 'Center'
        $card.SetResourceReference($BgProp, 'Paper2'); $card.SetResourceReference([Windows.Controls.Border]::BorderBrushProperty, 'RuleStrong')
        $card.Effect = [Windows.Media.Effects.DropShadowEffect]::new(); $card.Effect.BlurRadius = 32; $card.Effect.ShadowDepth = 8; $card.Effect.Direction = 270; $card.Effect.Opacity = 0.28
        $sp = [Windows.Controls.StackPanel]::new()
        $sv = New-Spinner 48; $sv.HorizontalAlignment = 'Center'
        $t = New-Text $Title 20 'Ink' 'SemiBold'; $t.FontFamily = $window.FindResource('Display'); $t.TextAlignment = 'Center'; $t.Margin = '0,22,0,0'
        $d = New-Text $Detail 14 'Ink2'; $d.TextAlignment = 'Center'; $d.Margin = '0,8,0,0'; $d.MinHeight = 40
        $track = [Windows.Controls.Border]::new(); $track.Height = 4; $track.CornerRadius = 2; $track.Margin = '0,18,0,0'; $track.SetResourceReference($BgProp, 'Paper3')
        $bar = [Windows.Controls.Border]::new(); $bar.CornerRadius = 2; $bar.HorizontalAlignment = 'Left'; $bar.Width = 0; $bar.SetResourceReference($BgProp, 'Accent')
        $track.Child = $bar
        foreach ($x in $sv, $t, $d, $track) { [void]$sp.Children.Add($x) }
        $cb = $null
        if ($OnCancel) {
            $cb = New-Btn 'Cancelar'; $cb.Margin = '0,20,0,0'; $cb.HorizontalAlignment = 'Center'; $cb.MinWidth = 140; $cb.Tag = $OnCancel
            $cb.IsCancel = $true   # Esc cancels
            $cb.Add_Click({ param($src) $src.IsEnabled = $false; & $src.Tag })
            [void]$sp.Children.Add($cb)
        }
        $card.Child = $sp
        [void]$ov.Children.Add($card)
        # keyboard and screen readers stay inside the overlay: what's behind is disabled until it closes, and the title is announced
        $off = @(foreach ($c in @($window.Content.Children)) { if ($c.IsEnabled) { $c.IsEnabled = $false; $c } })
        [Windows.Input.KeyboardNavigation]::SetTabNavigation($ov, 'Cycle')
        try { [Windows.Automation.AutomationProperties]::SetLiveSetting($t, 'Assertive') } catch {}   # .NET 4.7.1 and later
        [void]$window.Content.Children.Add($ov)
        Start-FadeIn $card 0 14
        if ($cb) { [void]$cb.Focus() } else { $ov.Focusable = $true; [void]$ov.Focus() }
        Update-Ui
        @{ Overlay = $ov; Title = $t; Detail = $d; Bar = $bar; Track = $track; Disabled = $off }
    }
    function Set-WorkingProgress($W, [double]$Fraction) { if ($W) { $W.Bar.Width = [math]::Max([double]0, [math]::Min([double]1, $Fraction)) * $W.Track.ActualWidth } }
    function Close-Working($W) {
        if ($W -and $W.Overlay) { [void]$window.Content.Children.Remove($W.Overlay) }
        if ($W -and $W.Disabled) { foreach ($c in @($W.Disabled)) { $c.IsEnabled = $true }; $W.Disabled = $null }
    }
    # Everything that changes the PC and can take more than a moment runs here, not on the window thread: one tweak that waits for a
    # service or an app removal kept the whole window frozen, and Windows then puts its own white copy on top of it. This script runs
    # itself in the background with -PanelJob, loads the $Engines (files of tools\, without any window code) and calls $Do with $Params.
    # What it logs reaches the window through $Progress. $Done gets the result ($null if it failed) back on the window thread.
    # With $Work (an overlay the caller already has) the caller also closes it and calls Set-Busy $false.
    function Start-PanelJob([string]$Do, [hashtable]$Params = @{}, [string[]]$Engines = @(), [string]$Title, [scriptblock]$Done, $Work) {
        if ($script:PanelJobNow) { return }
        $P = [hashtable]::Synchronized(@{ Log = [Collections.Concurrent.ConcurrentQueue[string]]::new(); Detail = ''; Fraction = 0.0 })
        if (-not $script:Busy) { Set-Busy $true }
        $own = -not $Work
        if ($own) { $Work = Show-Working (T $Title) (T 'Trabajando...') }
        $script:PanelJobNow = @{ Done = $Done; Work = $Work; Own = $own; P = $P }
        $a = @{ Script = $PSCommandPath; Job = @{ Do = $Do; Params = $Params; Engines = @($Engines | ForEach-Object { Join-Path $PSScriptRoot "tools\$_\engine.ps1" }); Progress = $P
                Root = $script:Root; Secure = $script:Secure; BackupFile = $script:BackupFile; SecureOk = $script:SecureOk; OldSecureNote = $script:OldSecureNote } }
        Start-Bg -Work { param($A) & $A.Script -PanelJob $A.Job } -ArgList @($a) -OnTick { Update-PanelJob } -Done {
            param($r)
            Update-PanelJob
            $j = $script:PanelJobNow; $script:PanelJobNow = $null
            Sync-Store   # the job wrote its own copy of backup.json
            if ($j.Own) { Close-Working $j.Work; Set-Busy $false }
            if ($j.Done) { & $j.Done (@($r) | Select-Object -Last 1) }
        }
    }
    function Update-PanelJob {
        $j = $script:PanelJobNow; if (-not $j) { return }
        $line = ''; $n = 0
        while ($j.P.Log.TryDequeue([ref]$line)) { $script:LogBox.AppendText($line + "`r`n"); $n++ }
        if ($n) { $script:LogBox.ScrollToEnd() }
        if ($j.P.Detail) { $j.Work.Detail.Text = $j.P.Detail }
        if ($j.P.Fraction) { Set-WorkingProgress $j.Work $j.P.Fraction }
    }
    function Start-Stagger($Items, [int]$Max = 14) {
        if (-not $window.IsVisible) { return }
        $i = 0
        foreach ($it in $Items) { if ($i -ge $Max) { break }; if ($it.Visibility -eq 'Visible') { Start-FadeIn $it ($i * 28) 8; $i++ } }
    }
    # The code of a tool is read when a page needs it and, the rest, right after the window is on the screen: the 18 files are the slowest part of opening.
    $script:ToolsRead = @{}
    function Import-Tool($OETool) {
        if (-not $OETool -or $script:ToolsRead[$OETool.id]) { return }
        $script:ToolsRead[$OETool.id] = $true
        $OEFile = Join-Path $OETool.Dir 'tool.ps1'
        if (-not (Test-Path -LiteralPath $OEFile)) { return }
        # Read from in here, the functions and tables of the file would end with this function: they are handed to the script, where they have always been
        $OEHad = @{}; foreach ($OEItem in Get-ChildItem function:) { $OEHad[$OEItem.Name] = $OEItem.ScriptBlock.Ast }
        $OEVars = @{ OEVars = 1; OEItem = 1 }; foreach ($OEItem in Get-Variable -Scope 0) { $OEVars[$OEItem.Name] = 1 }
        . $OEFile
        foreach ($OEItem in Get-ChildItem function:) { if (-not [object]::ReferenceEquals($OEHad[$OEItem.Name], $OEItem.ScriptBlock.Ast)) { Set-Item -LiteralPath "function:script:$($OEItem.Name)" -Value $OEItem.ScriptBlock } }
        foreach ($OEItem in Get-Variable -Scope 0) { if (-not $OEVars[$OEItem.Name]) { Set-Variable -Scope Script -Name $OEItem.Name -Value $OEItem.Value } }
    }
    # the ones of the first page, right here in the script, which is quicker than Import-Tool
    $firstTool = $Pages[$(if ($Pages.Contains($Page)) { $Page } else { 'home' })].Tool
    foreach ($tool in $script:Tools) {
        if ($null -eq $firstTool.uses -or ($tool.id -ne $firstTool.id -and $firstTool.uses -notcontains $tool.id)) { continue }
        $p = Join-Path $tool.Dir 'tool.ps1'; $script:ToolsRead[$tool.id] = $true; if (Test-Path -LiteralPath $p) { . $p }
    }
    function Import-Tools { foreach ($t in $script:Tools) { Import-Tool $t } }
    # a page whose tool.json says what it uses only waits for that; the others may use anything
    function Import-PageTools($Tool) { if ($Tool -and $null -ne $Tool.uses) { foreach ($t in $script:Tools) { if ($t.id -eq $Tool.id -or $Tool.uses -contains $t.id) { Import-Tool $t } } } else { Import-Tools } }

    # ---------- what the window does not need to be drawn: one step at a time once it is on the screen, with the lowest priority, so it answers
    # meanwhile. The first click or key finishes what is left before anything else happens (Complete-Later). A screen reader can press a button
    # without either: a page still reads what it needs (Import-PageTools), and the rest takes a couple of seconds.
    $script:Later = [Collections.Generic.Queue[scriptblock]]::new(); $script:LaterOn = $false; $script:LaterWait = $false
    function Add-Later([scriptblock]$Do) { $script:Later.Enqueue($Do); if ($script:LaterOn) { Start-Later } }
    function Invoke-Later { $do = $script:Later.Dequeue(); try { & $do } catch { Write-Log "Segundo plano: $($_.Exception.Message)" 'ERROR' } }
    function Complete-Later { while ($script:Later.Count) { Invoke-Later } }
    function Start-Later {
        $script:LaterOn = $true
        if ($script:LaterWait -or -not $script:Later.Count) { return }
        $script:LaterWait = $true
        [void]$window.Dispatcher.BeginInvoke([Windows.Threading.DispatcherPriority]::Background, [Action] { $script:LaterWait = $false; if ($script:Later.Count) { Invoke-Later }; Start-Later })
    }
    $window.Add_PreviewMouseDown({ Complete-Later }); $window.Add_PreviewKeyDown({ Complete-Later })
    $window.Add_ContentRendered({ Start-Later })

    # ---------- theme
    function Get-Luma([string]$Hex) { $c = [Windows.Media.ColorConverter]::ConvertFromString($Hex); (0.2126 * $c.R + 0.7152 * $c.G + 0.0722 * $c.B) / 255 }
    # what the user chose: 'Light', 'Dark' or 'System' (the one of Windows). Until 2.8 theme.txt always had the theme on screen, chosen or not:
    # if it is the same as the one of Windows, it counts as not chosen
    function Get-ThemeChoice([string]$Saved, [bool]$WindowsDark) {
        if ($Saved -match '\A(Light|Dark) chosen\z') { return $Matches[1] }
        $old = @{ Furrow = 'Light'; FurrowNoche = 'Dark'; Light = 'Light'; Dark = 'Dark' }[$Saved]   # the first two, from 1.x
        if ($old -and ($old -eq 'Dark') -ne $WindowsDark) { $old } else { 'System' }
    }
    # Contrast themes of Windows: only its colors, as they are, so what the user picked to be able to read is what they get
    function Get-ContrastTheme([hashtable]$C) {
        $t = @{ Dark = (Get-Luma $C.Window) -lt 0.5; Mica = @{} }
        foreach ($k in $Themes.Light.Keys) {
            if ($k -in 'Dark', 'Mica') { continue }
            $t[$k] = switch -Regex ($k) {
                '^(Ink2?|Muted|Green|Amber|Red|Rule|RuleStrong|LayerEdge|CardEdge|ControlEdge|GlassEdge|Cat-.+)$' { $C.Text; break }
                '^Accent2?$' { $C.Mark; break }
                '^AccentInk$' { $C.MarkText; break }
                '^AccentEdge$' { $C.Link; break }
                '^(Disabled|Track)$' { $C.Gray; break }
                '^(AccentHover|Glow2?|KeyLight)$' { '#00000000'; break }
                default { $C.Window }
            }
        }
        $t
    }
    function Read-Look([string]$Key = 'HKEY_CURRENT_USER\Software\Microsoft') {
        $l = @{ Dark = [Microsoft.Win32.Registry]::GetValue("$Key\Windows\CurrentVersion\Themes\Personalize", 'AppsUseLightTheme', 1) -eq 0; Motion = [GP.Look]::Animations(); Contrast = $null }
        $size = [Microsoft.Win32.Registry]::GetValue("$Key\Accessibility", 'TextScaleFactor', 100)   # 100 to 225
        $l.Text = if ($size -is [int]) { [math]::Max(100, [math]::Min(225, $size)) / 100 } else { 1.0 }
        if ([GP.Look]::HighContrast()) { $l.Contrast = @{ Window = [GP.Look]::Color(5); Text = [GP.Look]::Color(8); Mark = [GP.Look]::Color(13); MarkText = [GP.Look]::Color(14); Gray = [GP.Look]::Color(17); Link = [GP.Look]::Color(26) } }
        $l
    }
    # what changed in Windows while the panel is open: with its timer, and when the user comes back to the window
    function Sync-Look {
        $l = Read-Look; $was = $script:Look; $script:Look = $l; $script:Motion = $l.Motion
        if ($l.Text -ne $script:TextSize) { $script:TextSize = $l.Text; & $script:FitLayout }
        $a, $b = foreach ($x in $was, $l) { "$($x.Dark) $(if ($x.Contrast) { ($x.Contrast.Keys | Sort-Object | ForEach-Object { $x.Contrast[$_] }) -join ' ' })" }
        if ($a -ne $b) { Set-Theme $script:ThemeChoice }
    }
    function Set-Theme([string]$Choice) {
        $script:ThemeChoice = $Choice
        $script:ThemeName = if ($Choice -ne 'System') { $Choice } elseif ($script:Look.Dark) { 'Dark' } else { 'Light' }
        $contrast = $script:Look.Contrast; $th = if ($contrast) { Get-ContrastTheme $contrast } else { $Themes[$script:ThemeName] }
        $script:Theme = $th; Set-Backdrop (-not $contrast)
        # All colors go into a new dictionary that replaces the old one in one go: changing the resources
        # one by one makes WPF walk the whole window for each color (with ~100 colors, several seconds).
        $cols = @{}; foreach ($k in $th.Keys) { if ($k -notin 'Dark', 'Mica') { $cols[$k] = $th[$k] } }
        if ($script:Mica) { foreach ($k in $th.Mica.Keys) { $cols[$k] = $th.Mica[$k] } }   # with Mica, translucent backgrounds
        $rd = [Windows.ResourceDictionary]::new()
        foreach ($k in $cols.Keys) {
            $b = [Windows.Media.SolidColorBrush]::new([Windows.Media.Color][Windows.Media.ColorConverter]::ConvertFromString($cols[$k])); $b.Freeze(); $rd[$k] = $b
            if ($k -like 'Cat-*') {   # soft background for each color (used by bars and data swatches)
                $c = [Windows.Media.Color][Windows.Media.ColorConverter]::ConvertFromString($cols[$k]); $c.A = $(if ($th.Dark) { 0x30 } else { 0x24 })
                $sb = [Windows.Media.SolidColorBrush]::new($c); $sb.Freeze(); $rd["Soft$k"] = $sb
            }
        }
        foreach ($bk in $BrandColors.Keys) {
            $hex = $BrandColors[$bk]; if ($contrast -or $th.Dark -and (Get-Luma $hex) -lt 0.3) { $hex = $th.Ink }
            $b = [Windows.Media.SolidColorBrush]::new([Windows.Media.Color][Windows.Media.ColorConverter]::ConvertFromString($hex)); $b.Freeze(); $rd["Brand-$bk"] = $b
        }
        # old names some sections still use: the "gradient" is now the flat accent, and the glows are nothing
        $rd['AccentGrad'] = $rd['Accent']; $rd['PageGlow'] = [Windows.Media.Brushes]::Transparent; $rd['PageGlow2'] = [Windows.Media.Brushes]::Transparent
        if (-not $script:ThemeDict) { foreach ($k in @($rd.Keys)) { if ($window.Resources.Contains($k)) { $window.Resources.Remove($k) } } }   # the XAML's default colors
        $oldRd = $script:ThemeDict
        $window.Resources.MergedDictionaries.Add($rd); $script:ThemeDict = $rd
        if ($oldRd) { [void]$window.Resources.MergedDictionaries.Remove($oldRd) }
        $h = (New-Object Windows.Interop.WindowInteropHelper $window).Handle
        if ($h -ne [IntPtr]::Zero) { $v = [int]$th.Dark; [void][GP.Dwm]::DwmSetWindowAttribute($h, 20, [ref]$v, 4) }
        $ui.BtnTheme.IsEnabled = -not $contrast
        $ui.ThemeIcon.Content = if ($th.Dark) { New-Icon 'sun' 16 'Ink' } else { New-Icon 'moon' 16 'Ink' }
        $ui.BtnTheme.ToolTip = T $(if ($th.Dark) { 'Tema claro' } else { 'Tema oscuro' })
        try { Set-Content -LiteralPath (Join-Path $script:Root 'theme.txt') -Value $(if ($Choice -eq 'System') { $Choice } else { "$Choice chosen" }) } catch {}   # launcher\Words.cs reads it too
    }
    # Mica (Windows 11 22H2 or later): Windows paints the background with the blurred desktop color. WPF has to make
    # its background transparent and extend the frame over the whole window (WindowChrome); Windows draws the title bar buttons.
    # Not with a contrast theme: there the title bar is the one of Windows, in the colors of the user.
    $script:MicaOk = [Environment]::OSVersion.Version.Build -ge 22621 -and -not $env:OPTIELEVEN_NO_MICA; $script:Mica = $false
    # when maximized, Windows puts the resize border off screen: compensate so the content isn't cut off
    $script:FitFrame = { $ui.Root.Margin = if ($script:Mica -and $window.WindowState -eq 'Maximized') { '7' } else { '0' } }
    function Set-Backdrop([bool]$On) {
        if (-not $script:MicaOk) { return }
        if ($On -ne $script:Mica) {
            $script:Mica = $On; $chrome = $null
            if ($On) {
                $chrome = [Windows.Shell.WindowChrome]::new()
                $chrome.GlassFrameThickness = [Windows.Thickness]::new(-1); $chrome.CaptionHeight = 32; $chrome.ResizeBorderThickness = [Windows.Thickness]::new(6)
                $chrome.UseAeroCaptionButtons = $true; $chrome.CornerRadius = [Windows.CornerRadius]::new(0)
            }
            [Windows.Shell.WindowChrome]::SetWindowChrome($window, $chrome)
            $ui.TitleRow.Height = [Windows.GridLength]::new($(if ($On) { 32 / $script:Zoom } else { 0 })); & $script:FitFrame
        }
        $h = (New-Object Windows.Interop.WindowInteropHelper $window).Handle; if ($h -eq [IntPtr]::Zero) { return }
        $m = if ($On) { 2 } else { 1 }; [void][GP.Dwm]::DwmSetWindowAttribute($h, 38, [ref]$m, 4)   # DWMWA_SYSTEMBACKDROP_TYPE: Mica, or none
        [Windows.Interop.HwndSource]::FromHwnd($h).CompositionTarget.BackgroundColor = if ($On) { [Windows.Media.Colors]::Transparent } else { [Windows.Media.ColorConverter]::ConvertFromString($script:Theme.Paper) }
    }
    if ($script:MicaOk) { $window.Add_StateChanged($script:FitFrame); $window.Add_ContentRendered($script:FitFrame) }
    # ---------- the window opens as the user left it: maximized the first time
    function Get-WindowPlace([string]$Text, [Windows.Rect]$Screen, [Windows.Size]$Min) {
        $p = @{ State = 'Maximized'; Bounds = $null }
        if ($Text -notmatch '\A(Maximized|Normal) (-?\d{1,5}) (-?\d{1,5}) (\d{1,5}) (\d{1,5})\z') { return $p }
        $p.State = $Matches[1]; $b = [Windows.Rect]::new([int]$Matches[2], [int]$Matches[3], [int]$Matches[4], [int]$Matches[5])
        # only if its title bar can still be reached: the other screen may be gone
        $bar = [Windows.Rect]::Intersect([Windows.Rect]::new($b.X, $b.Y, $b.Width, 32), $Screen)
        if ($b.Width -ge $Min.Width -and $b.Height -ge $Min.Height -and -not $bar.IsEmpty -and $bar.Width -ge 200 -and $bar.Height -ge 16) { $p.Bounds = $b }
        $p
    }
    $script:WindowFile = Join-Path $script:Root 'window.txt'
    $sp = [Windows.SystemParameters]
    $place = Get-WindowPlace (Read-Pref 'window.txt') ([Windows.Rect]::new($sp::VirtualScreenLeft, $sp::VirtualScreenTop, $sp::VirtualScreenWidth, $sp::VirtualScreenHeight)) ([Windows.Size]::new($window.MinWidth, $window.MinHeight))
    # (centered by hand: opened maximized, Windows would not center the size it goes back to)
    if (-not $place.Bounds) { $place.Bounds = [Windows.Rect]::new($wa.X + [Math]::Max(0, ($wa.Width - $window.Width) / 2), $wa.Y + [Math]::Max(0, ($wa.Height - $window.Height) / 2), $window.Width, $window.Height) }
    $window.WindowStartupLocation = 'Manual'; $window.Left = $place.Bounds.X; $window.Top = $place.Bounds.Y; $window.Width = $place.Bounds.Width; $window.Height = $place.Bounds.Height
    $window.WindowState = $place.State; $script:LastState = $place.State
    $window.Add_StateChanged({ if ($window.WindowState -ne 'Minimized') { $script:LastState = "$($window.WindowState)" } })
    # pixels divided by the scale of the main screen, wherever the window is
    $script:Px = [GP.Place]::GetDpiForSystem() / 96
    function Save-WindowPlace {
        $h = (New-Object Windows.Interop.WindowInteropHelper $window).Handle; if ($h -eq [IntPtr]::Zero) { return }
        $b = [GP.Place]::Get($h) | ForEach-Object { $_ / $script:Px }
        try { [IO.File]::WriteAllText($script:WindowFile, ('{0} {1:0} {2:0} {3:0} {4:0}' -f $script:LastState, $b[0], $b[1], $b[2], $b[3])) } catch {}   # read-only: it opens as before
    }
    function Show-Front { if ($window.WindowState -eq 'Minimized') { $window.WindowState = $script:LastState }; $window.Topmost = $true; $window.Topmost = $false; [void]$window.Activate() }
    $window.Add_SourceInitialized({
        $h = (New-Object Windows.Interop.WindowInteropHelper $window).Handle
        $b = $place.Bounds; [GP.Place]::Set($h, $b.X * $script:Px, $b.Y * $script:Px, $b.Width * $script:Px, $b.Height * $script:Px)
        $v = [int]$script:Theme.Dark; [void][GP.Dwm]::DwmSetWindowAttribute($h, 20, [ref]$v, 4); Set-Backdrop $script:Mica
        [void][GP.Session]::Watch($h, [Func[bool]] { [bool]$script:PanelJobNow }, [Action] {
            # a change halfway goes on for as long as Windows lets it. The booster is still on: the panel says so when it opens again
            Save-WindowPlace; Save-Pending
            if (-not $script:PanelJobNow) { $script:CloseNow = $true; $window.Close() }
        })
    })
    $script:Look = Read-Look; $script:TextSize = $script:Look.Text
    $saved = Read-Pref 'theme.txt'
    Set-Theme (Get-ThemeChoice $saved $script:Look.Dark)
    $window.Add_Activated({ Sync-Look })

    # ---------- logo: open ring (the "O" of Opti, like a power button) with the 11 inside
    function New-Logo([double]$Size) {
        $logo = [Windows.Controls.Canvas]::new(); $logo.Width = 64; $logo.Height = 64
        foreach ($p in @('M 47.56 18.44 A 22 22 0 1 1 16.44 18.44', 'M 23.5 12.5 L 27.5 8.5 L 27.5 31 M 36.5 12.5 L 40.5 8.5 L 40.5 31')) {
            $path = [Windows.Shapes.Path]::new(); $path.Data = [Windows.Media.Geometry]::Parse($p); $path.SetResourceReference([Windows.Shapes.Shape]::StrokeProperty, 'AccentInk')
            $path.StrokeThickness = 6.5; $path.StrokeStartLineCap = 'Round'; $path.StrokeEndLineCap = 'Round'; $path.StrokeLineJoin = 'Round'
            [void]$logo.Children.Add($path)
        }
        $vb = [Windows.Controls.Viewbox]::new(); $vb.Width = $Size; $vb.Height = $Size; $vb.Child = $logo; $vb.Margin = '0,1,0,0'; $vb.FlowDirection = 'LeftToRight'
        $vb
    }
    $ui.BrandMark.Content = New-Logo 20
    $ui.TitleMark.Content = New-Logo 12
    try { $window.Icon = [Windows.Media.Imaging.BitmapFrame]::Create([Uri](Join-Path $PSScriptRoot 'assets\optieleven.ico')) } catch {}

    # ---------- language (at the very top, next to the name)
    $ui.LangIcon.Content = (New-Icon 'globe-simple' 16 'Ink2')
    $ui.LangCode.Text = $script:LangCode.ToUpper()
    $langMenu = [Windows.Controls.ContextMenu]::new()
    $langMenu.PlacementTarget = $ui.BtnLang; $langMenu.Placement = 'Bottom'
    Add-Later { foreach ($l in @(Get-Languages)) {
        $mi = [Windows.Controls.MenuItem]::new()
        $mi.Header = "$($l.Name)"; $mi.Tag = $l.Code; $mi.IsCheckable = $false
        if ($l.Code -eq $script:LangCode) { $mi.Icon = (New-Icon 'check' 14 'Accent'); $mi.FontWeight = 'SemiBold' }
        $mi.Add_Click({
            param($sender)
            $code = [string]$sender.Tag
            if ($code -eq $script:LangCode) { return }
            if (@(Get-Pending).Count -and [Windows.MessageBox]::Show($window, (T 'Para cambiar de idioma, OptiEleven se vuelve a abrir. Los cambios sin aplicar de la hoja se pierden.'), 'OptiEleven', 'OKCancel', 'Question') -ne 'OK') { return }
            try { Set-Content -LiteralPath $script:LangFile -Value $code -Encoding ASCII } catch { Write-Log "No se pudo guardar el idioma: $($_.Exception.Message)" 'ERROR'; return }
            $script:Relaunch = if ($script:CurrentPage) { $script:CurrentPage } else { 'all' }
            $window.Close()
        })
        [void]$langMenu.Items.Add($mi)
    } }
    $ui.BtnLang.ContextMenu = $langMenu
    $ui.BtnLang.Add_Click({ $ui.BtnLang.ContextMenu.IsOpen = $true })

    [Windows.Automation.AutomationProperties]::SetName($ui.Log, (T 'Actividad'))
    # ---------- preset buttons: large, with an icon
    foreach ($pb in @(@($ui.BtnRec, 'shield-check', 'Recomendado'), @($ui.BtnComp, 'lightning', 'Avanzado'))) {
        $c = [Windows.Controls.StackPanel]::new(); $c.Orientation = 'Horizontal'
        $i = New-BtnIcon $pb[1] 19; $i.Margin = '0,0,9,0'
        $l = [Windows.Controls.TextBlock]::new(); $l.Text = T $pb[2]; $l.VerticalAlignment = 'Center'
        [void]$c.Children.Add($i); [void]$c.Children.Add($l); $pb[0].Content = $c; Set-BtnLabel $pb[0] $l
    }

    # ---------- notice on open
    $script:WarnFile = Join-Path $script:Root 'warning.ok'
    # Windows InfoBar: icon, one sentence and, if needed, a button; closed with the X
    function New-InfoBar([string]$Icon, [string]$Text, [string]$Tone = 'info', [string]$Button, [scriptblock]$OnButton, [scriptblock]$OnClose) {
        $bar = [Windows.Controls.Border]::new(); $bar.CornerRadius = 4; $bar.Padding = '14,8,8,8'; $bar.Margin = '0,0,0,8'; $bar.BorderThickness = 1
        $bar.SetResourceReference($BgProp, $(switch ($Tone) { 'warn' { 'AmberSoft' } 'ok' { 'GreenSoft' } default { 'AccentSoft' } }))
        $bar.SetResourceReference([Windows.Controls.Border]::BorderBrushProperty, 'CardEdge')
        $g = New-Cols @('Auto', '*', 'Auto', 'Auto')
        $ic = New-Icon $Icon 16 $(switch ($Tone) { 'warn' { 'Amber' } 'ok' { 'Green' } default { 'Accent' } }); $ic.Margin = '0,0,12,0'; [void](Add-At $g $ic 0)
        $tx = New-Text $Text 13 'Ink'; $tx.VerticalAlignment = 'Center'; [void](Add-At $g $tx 1)
        if ($Button) { $b = New-Btn $Button; $b.Margin = '12,0,4,0'; $b.Tag = $OnButton; $b.Add_Click({ param($s) & $s.Tag }); [void](Add-At $g $b 2) }
        $x = [Windows.Controls.Button]::new(); $x.Style = $window.FindResource('Btn'); $x.Background = [Windows.Media.Brushes]::Transparent; $x.BorderBrush = [Windows.Media.Brushes]::Transparent
        $x.Padding = '8,0'; $x.Content = New-Icon 'x-square' 12 'Ink2'; $x.ToolTip = T 'Cerrar'; $x.Tag = @{ Bar = $bar; Close = $OnClose }
        [Windows.Automation.AutomationProperties]::SetName($x, (T 'Cerrar'))
        $x.Add_Click({ param($s) if ($s.Tag.Close) { & $s.Tag.Close }; $p = $s.Tag.Bar.Parent; if ($p) { [void]$p.Children.Remove($s.Tag.Bar) } })
        [void](Add-At $g $x 3)
        $bar.Child = $g
        $bar
    }
    # the first time, a single line instead of the old wall of text
    if (-not (Read-Pref 'warning.ok')) {
        $script:WarnBar = New-InfoBar 'info' 'Casi todo se puede deshacer desde Historial. Crea un punto de restauración antes del primer cambio.' 'info' $(if ($script:IsAdmin) { 'Crear punto' } else { $null }) { if (Confirm-Admin) { Start-PanelJob 'New-RestorePoint' -Title 'Creando el punto de restauración' } } { try { Set-Content -LiteralPath $script:WarnFile -Value (Get-Date -Format s) } catch {} }
        [void]$ui.InfoHost.Children.Add($script:WarnBar)
    }
    if ($script:OtherAccount) { [void]$ui.InfoHost.Children.Add((New-InfoBar 'warning-octagon' ((T 'OptiEleven está abierto con otra cuenta de administrador y esta sesión es de {0}. Lo que es solo de tu cuenta (algunos ajustes, arranque, temporales, descargas y juegos) no se cambia desde aquí. Lo de todo el PC funciona como siempre.') -f $script:OtherAccount) 'warn')) }
    # what happened to secure\: without its backups nothing can be undone, so it is said in the window and not only in the log
    if ($script:SecureNote) { [void]$ui.InfoHost.Children.Add((New-InfoBar 'warning-octagon' $script:SecureNote 'warn')) }
    if ($script:OldSecureNote) { [void]$ui.InfoHost.Children.Add((New-InfoBar 'warning-octagon' $script:OldSecureNote 'warn')) }
    if ($script:IsAdmin -and -not $script:SecureOk) { [void]$ui.InfoHost.Children.Add((New-InfoBar 'warning-octagon' "La carpeta segura no se pudo proteger; no se leen ni se guardan copias de deshacer: $(T $script:SecureErr)" 'warn')) }
    # once the window is real only the dark title bar is missing; the colors are already set
    $ui.BtnTheme.Add_Click({ if ($script:ThemeName -eq 'Light') { Set-Theme 'Dark' } else { Set-Theme 'Light' } })

    # ---------- settings (gear next to the theme) and automatic updates (Update.ps1, loaded at the top)
    # One line in InfoHost for the update notices; the check itself runs in the background (Start-Bg).
    function Show-UpdateBar([string]$Icon, [string]$Text, [string]$Tone, [string]$Button, [scriptblock]$OnButton) {
        if ($script:UpdateBar -and $script:UpdateBar.Parent) { [void]$script:UpdateBar.Parent.Children.Remove($script:UpdateBar) }
        $script:UpdateBar = New-InfoBar $Icon $Text $Tone $Button $OnButton
        $ui.InfoHost.Children.Insert(0, $script:UpdateBar)
    }
    function Show-ReleaseNotes {
        $v = "$(Get-OEVersionAt $PSScriptRoot)".TrimStart('v')
        if ($v -match '^\d+(\.\d+){1,3}$') { Open-Outside "https://github.com/bila4l4/OptiEleven/releases/tag/v$v" }
    }
    function Restart-ForUpdate {
        if ($script:Busy) { return }
        if (Test-OEOtherPanel $PSScriptRoot) {
            Show-UpdateBar 'download-simple' (T 'Hay otro panel de OptiEleven abierto: ciérralo y pulsa Reiniciar.') 'ok' 'Reiniciar' { Restart-ForUpdate }
            return
        }
        if (@(Get-Pending).Count -and [Windows.MessageBox]::Show($window, (T 'Para reiniciar, los cambios sin aplicar de la hoja se pierden.'), 'OptiEleven', 'OKCancel', 'Question') -ne 'OK') { return }
        $script:UpdateRestart = if ($script:CurrentPage) { $script:CurrentPage } else { 'home' }   # the helper starts once the window has closed (end of this file)
        $window.Close()
        if ($window.IsVisible) { $script:UpdateRestart = $null }
    }
    function Show-UpdateResult($r, [bool]$Manual) {
        if (-not $r) { return }
        $script:UpdateInfo = $r
        switch ([string]$r.State) {
            'ready' {
                # called from an open console, this process doesn't end with the window: nothing to restart
                if (-not (Test-OEOwnProcess)) { Show-UpdateBar 'download-simple' ((T 'OptiEleven {0} está lista: cierra el panel y ábrelo con OptiEleven.exe para actualizar.') -f $r.Tag) 'ok'; return }
                $txt = if ((Get-OEHelperResult $PSScriptRoot) -in 'locked', 'busy') { T 'OptiEleven {0} está lista, pero otro programa usa su carpeta: cierra las ventanas y terminales abiertas en ella y pulsa Reiniciar.' }
                       else { T 'OptiEleven {0} está lista: reinicia para actualizar.' }
                Show-UpdateBar 'download-simple' ($txt -f $r.Tag) 'ok' 'Reiniciar' { Restart-ForUpdate }
            }
            { $_ -eq 'manual' -and $r.Reason -eq 'protected' -and -not $script:IsAdmin -and (Test-OEInstalled $PSScriptRoot) } { Show-UpdateBar 'info' ((T 'Hay una versión nueva de OptiEleven ({0}). Ábrelo como administrador para instalarla.') -f $r.Tag) 'info' 'Reiniciar como admin' { Restart-AsAdmin }; break }
            'manual' { Show-UpdateBar 'info' ((T 'Hay una versión nueva de OptiEleven ({0}). Esta carpeta no se puede actualizar sola: descárgala desde GitHub.') -f $r.Tag) 'info' 'Descargar' { if ($script:UpdateInfo.Page -like 'https://github.com/*') { Open-Outside $script:UpdateInfo.Page } } }
            'uptodate' { if ($Manual) { Show-UpdateBar 'check' ((T 'Tienes la última versión de OptiEleven ({0}).') -f $r.Current) 'ok' } }
            'skipped' { if ($Manual) { Show-UpdateBar 'info' ((T 'OptiEleven {0} no arrancó en este PC y se volvió a la versión anterior. Puedes descargarla desde GitHub.') -f $r.Tag) 'warn' 'Descargar' { if ($script:UpdateInfo.Page -like 'https://github.com/*') { Open-Outside $script:UpdateInfo.Page } } } }
            'noversion' { if ($Manual) { Show-UpdateBar 'info' 'Esta copia no tiene número de versión, así que no se actualiza sola.' 'info' } }
            'error' {
                Write-Log ((T 'No se pudo comprobar si hay actualizaciones: {0}') -f $r.Error) 'WARN'
                if ($Manual) { Show-UpdateBar 'warning-octagon' ((T 'No se pudo comprobar si hay actualizaciones: {0}') -f $r.Error) 'warn' }
            }
        }
    }
    function Start-UpdateCheck([switch]$Manual) {
        if (-not $script:UpdateReady -or $script:UpdateChecking) { return }
        if (-not $Manual) {
            if (-not (Get-OESettings).Enabled) { return }
        }
        $script:UpdateChecking = $true; $script:UpdateManual = [bool]$Manual
        if ($Manual) { Show-UpdateBar 'arrows-clockwise' 'Buscando actualizaciones...' 'info' }
        # the one that started with the panel (Start-OEUpdateJob) has not ended yet, or its answer is waiting
        if (-not $Manual -and $script:UpdateJob) { $script:UpdateJob.Done = { param($res) $script:UpdateChecking = $false; Show-UpdateResult (@($res) | Select-Object -Last 1) $false }; Add-BgJob $script:UpdateJob; $script:UpdateJob = $null; return }
        # the job gets the library as text: a new runspace may not be allowed to run script files
        $lib = [IO.File]::ReadAllText($script:UpdateLib, [Text.Encoding]::UTF8)
        Start-Bg -Work { param($LibText, $AppDir, $Force) . ([scriptblock]::Create(($LibText -replace '(?m)^#Requires.*$', ''))); Invoke-OEUpdateCheck -AppDir $AppDir -Force:$Force } -ArgList @($lib, $PSScriptRoot, [bool]$Manual) -Done {
            param($res)
            $script:UpdateChecking = $false
            if ($script:UpdateManual -and $script:UpdateBar -and $script:UpdateBar.Parent) { [void]$script:UpdateBar.Parent.Children.Remove($script:UpdateBar) }
            Show-UpdateResult (@($res) | Select-Object -Last 1) $script:UpdateManual
        }
    }
    $ui.SettingsIcon.Content = (New-Icon 'gear-six' 16 'Ink')
    $setMenu = [Windows.Controls.ContextMenu]::new()
    $setMenu.PlacementTarget = $ui.BtnSettings; $setMenu.Placement = 'Top'
    $miAuto = [Windows.Controls.MenuItem]::new(); $miAuto.Header = T 'Buscar actualizaciones automáticamente'
    $miAuto.Add_Click({
        param($sender)
        try { $on = -not (Get-OESettings).Enabled; Set-OESettings -Enabled $on; $sender.Icon = $(if ($on) { New-Icon 'check' 14 'Accent' } else { $null }) }
        catch { Write-Log ((T 'No se pudo guardar el ajuste: {0}') -f $_.Exception.Message) 'ERROR' }
    })
    $miNow = [Windows.Controls.MenuItem]::new(); $miNow.Header = T 'Buscar ahora'
    $miNow.Add_Click({ Start-UpdateCheck -Manual })
    $miVer = [Windows.Controls.MenuItem]::new(); $miVer.IsEnabled = $false
    # closing the window leaves the icon next to the clock (OptiEleven-Tray.exe); this closes both
    $miTheme = [Windows.Controls.MenuItem]::new(); $miTheme.Header = T 'Usar el tema de Windows'
    $miTheme.Add_Click({ Set-Theme $(if ($script:ThemeChoice -eq 'System') { $script:ThemeName } else { 'System' }) })
    $miExit = [Windows.Controls.MenuItem]::new(); $miExit.Header = T 'Salir de OptiEleven'
    $miExit.Add_Click({ $script:ExitAll = $true; $window.Close() })
    # one permission instead of one every time (Admin.ps1): only the copy of Program Files has it
    $miAsk = [Windows.Controls.MenuItem]::new(); $miAsk.Header = T 'Abrir sin pedir permiso cada vez'
    $miAsk.ToolTip = T 'Una tarea de Windows abre OptiEleven como administrador. Sin ella, Windows te pregunta siempre.'
    if ($script:OtherAccount) { $miAsk.Visibility = 'Collapsed' }   # the task would be of the other account
    $miAsk.Add_Click({
        try { Set-OEAsk ([bool](Get-OETask)); Write-Log $(if (Get-OETask) { 'OptiEleven se abre sin pedir permiso cada vez.' } else { 'Windows pide permiso cada vez que se abre OptiEleven.' }) }
        catch { Write-Log ((T 'No se pudo guardar el ajuste: {0}') -f $_.Exception.Message) 'ERROR' }
    })
    if (-not ($script:UpdateReady -and $script:IsAdmin -and (Test-OEInstalled $PSScriptRoot) -and -not (Test-OEAlwaysAsk))) { $miAsk.Visibility = 'Collapsed' }
    foreach ($mi in @($miAuto, $miNow, $miAsk, $miTheme, [Windows.Controls.Separator]::new(), $miVer, [Windows.Controls.Separator]::new(), $miExit)) { [void]$setMenu.Items.Add($mi) }
    $ui.BtnSettings.ContextMenu = $setMenu
    $ui.BtnSettings.Add_Click({
        $on = $false; $ver = $null
        if ($script:UpdateReady) { try { $on = (Get-OESettings).Enabled; $ver = Get-OEVersionAt $PSScriptRoot } catch {} }
        $miAuto.IsEnabled = $script:UpdateReady; $miNow.IsEnabled = $script:UpdateReady
        $miAuto.Icon = $(if ($on) { New-Icon 'check' 14 'Accent' } else { $null })
        $miAsk.Icon = $(if ($miAsk.Visibility -eq 'Visible' -and (Get-OETask)) { New-Icon 'check' 14 'Accent' } else { $null })
        $miTheme.Icon = $(if ($script:ThemeChoice -eq 'System') { New-Icon 'check' 14 'Accent' } else { $null })
        $miVer.Header = if ($ver) { (T 'Versión {0}') -f $ver } else { T 'Versión de desarrollo (sin version.txt)' }
        $ui.BtnSettings.ContextMenu.IsOpen = $true
    })
    $window.Add_ContentRendered({
        if ($script:UpdateError) { Write-Log ((T 'No se pudo actualizar: {0}') -f $script:UpdateError) 'WARN' }
        if (-not $script:UpdateReady) { return }
        try {
            # the window of a new version is on screen: it works, so the previous version is no longer kept
            if (Confirm-OEStart $PSScriptRoot) { Show-UpdateBar 'check' ((T 'OptiEleven se ha actualizado a {0}.') -f (Get-OEVersionAt $PSScriptRoot)) 'ok' 'Ver novedades' { Show-ReleaseNotes } }
            $rb = Get-OERollbackNotice $PSScriptRoot
            if ($rb) { Show-UpdateBar 'warning-octagon' ((T 'La actualización a OptiEleven {0} no arrancó: se ha vuelto a la versión anterior.') -f $rb) 'warn' }
            # these files run as administrator: say it if another account can change them (another user's folder, C:\ or a shared one)
            # (closing the notice is remembered in secure\: in the open folder, that other account could silence it)
            $okFile = Join-Path $script:Secure 'folder.ok'
            $others = try { @(Get-OEWriters $PSScriptRoot).Count } catch { 0 }   # a shared folder without permissions to read
            if ($script:IsAdmin -and $others -and "$(try { [IO.File]::ReadAllText($okFile) } catch {})" -ne $PSScriptRoot) {
                [void]$ui.InfoHost.Children.Add((New-InfoBar 'warning-octagon' 'Otra cuenta de este PC puede cambiar los archivos de OptiEleven, que se ejecutan como administrador. Mejor muévelo a una carpeta que solo pueda cambiar tu cuenta.' 'warn' '' $null { if ($script:SecureOk) { try { [IO.File]::WriteAllText((Join-Path $script:Secure 'folder.ok'), $PSScriptRoot) } catch {} } }))
            }
            Start-UpdateCheck
        }
        catch { Write-Log ((T 'No se pudo comprobar si hay actualizaciones: {0}') -f $_.Exception.Message) 'WARN' }
    })

    if ($script:IsAdmin) { $ui.AdminIcon.Content = (New-Icon 'shield-check' 16 'Green'); $ui.AdminTitle.Text = (T 'Admin'); $ui.AdminChip.ToolTip = (T 'Puedes aplicar y revertir ajustes.'); $ui.BtnAdmin.Focusable = $false; Set-BtnLabel $ui.BtnAdmin $ui.AdminTitle }
    else {
        # without admin rights everything is visible but nothing applies: the chip offers to reopen the panel as administrator
        $ui.AdminIcon.Content = (New-Icon 'lock-simple' 16 'Ink2')
        $ui.AdminTitle.Inlines.Clear()
        $ui.AdminTitle.Inlines.Add([Windows.Documents.Run]::new((T 'Solo lectura')))
        $ui.AdminTitle.Inlines.Add([Windows.Documents.LineBreak]::new())
        $lk = [Windows.Documents.Run]::new((T 'Reiniciar como admin')); $lk.SetResourceReference([Windows.Documents.TextElement]::ForegroundProperty, 'AccentEdge'); $lk.FontWeight = 'SemiBold'
        $ui.AdminTitle.Inlines.Add($lk)
        $ui.AdminChip.Cursor = 'Hand'; $ui.AdminChip.ToolTip = (T 'Vuelve a abrir el panel con permisos para aplicar cambios.')
        [Windows.Automation.AutomationProperties]::SetName($ui.BtnAdmin, (T 'Reiniciar como admin'))
        $ui.BtnAdmin.Add_Click({ Restart-AsAdmin })
    }
    # every action that changes the PC starts with this: without administrator rights the panel only shows things
    # (tests\ReadOnly.Tests.ps1 checks that none is missing)
    function Confirm-Admin {
        if ($script:IsAdmin) { return $true }
        if ([Windows.MessageBox]::Show($window, (T 'Sin administrador el panel solo muestra: no cambia nada. ¿Abrirlo como administrador?'), 'OptiEleven', 'YesNo', 'Information') -eq 'Yes') { Restart-AsAdmin }
        $false
    }
    function Restart-AsAdmin {
        if (@(Get-Pending).Count -and [Windows.MessageBox]::Show($window, (T 'Los cambios sin aplicar se pierden al volver a abrir el panel.'), 'OptiEleven', 'OKCancel', 'Question') -ne 'OK') { return }
        $page = if ($script:CurrentPage) { $script:CurrentPage } else { 'home' }
        try { Start-Panel $page -Admin }
        catch { Write-Log 'No se abrió como administrador (cancelado).' 'WARN'; return }   # if the user says no, the panel stays open
        $window.Close()
    }

    # ---------- navigation: Home, History and the categories; icon in the text color, the selected one with the small accent bar
    $script:NavParts = @{}
    foreach ($key in $Pages.Keys) {
        $pg = $Pages[$key]; if (-not $pg.Nav) { continue }
        $g = New-Cols @('Auto', '*', 'Auto'); $g.Tag = $key
        $ic = New-Icon $pg.Icon 16 $(if ($pg.Color) { $pg.Color } else { 'Ink2' }); $ic.Margin = '2,0,14,0'
        [void](Add-At $g $ic 0)
        $lb = New-Text $pg.Label 14 'Ink'; $lb.VerticalAlignment = 'Center'; $lb.TextWrapping = 'NoWrap'; [Windows.Automation.AutomationProperties]::SetName($g, $lb.Text)
        [void](Add-At $g $lb 1)
        $ch = New-Icon 'chevron-down' 11 'Muted'; $ch.VerticalAlignment = 'Center'; $ch.RenderTransformOrigin = '0.5,0.5'; $ch.RenderTransform = [Windows.Media.RotateTransform]::new(); [void](Add-At $g $ch 2)
        [void]$ui.Nav.Items.Add($g)
        $script:NavParts[$key] = @{ Icon = $ic; Label = $lb; Arrow = $ch }
    }
    # what a section has inside, in the menu itself: nobody has to guess what is behind "Optimize". One section open at a time.
    function Get-NavKids([string]$Key) {
        $k = @($Pages[$Key].Hub | Where-Object { $_ -and $Pages[$_] -and -not ($Pages[$_].ProOnly -and -not $script:Pro) })
        if ($k.Count -gt 1) { $k }   # with one page only, the section is that page
    }
    function Open-NavSection([string]$Key) {
        $kids = @(if ($Key) { Get-NavKids $Key })
        if ("$($script:NavOpen) $($script:NavKids)" -ne "$Key $kids") {
            foreach ($it in @($ui.Nav.Items | Where-Object { $script:NavKids -contains $_.Tag })) { $ui.Nav.Items.Remove($it); $script:NavParts.Remove([string]$it.Tag) }
            $script:NavOpen = $Key; $script:NavKids = $kids
            $at = 0; foreach ($it in $ui.Nav.Items) { $at++; if ($it.Tag -eq $Key) { break } }
            foreach ($k in $kids) {
                $g = [Windows.Controls.Grid]::new(); $g.Tag = $k; $g.Margin = '32,-2,0,-2'
                $lb = New-Text $Pages[$k].Label 13 'Ink2'; $lb.TextWrapping = 'NoWrap'; $lb.TextTrimming = 'CharacterEllipsis'; [void]$g.Children.Add($lb); [Windows.Automation.AutomationProperties]::SetName($g, $lb.Text)
                $ui.Nav.Items.Insert($at, $g); $at++; $script:NavParts[$k] = @{ Label = $lb }
            }
            Start-Stagger @($ui.Nav.Items | Where-Object { $kids -contains $_.Tag })
            if ($kids) { $ui.Nav.UpdateLayout(); $ui.Nav.ScrollIntoView($ui.Nav.Items[$at - 1]); $ui.Nav.ScrollIntoView($ui.Nav.Items[$at - 1 - $kids.Count]) }   # all of it in sight, in a small window
        }
        foreach ($k in $script:NavParts.Keys) {
            $a = $script:NavParts[$k].Arrow; if (-not $a) { continue }
            $a.Visibility = if (@(Get-NavKids $k).Count) { 'Visible' } else { 'Collapsed' }; $a.RenderTransform.Angle = $(if ($k -eq $script:NavOpen) { 180 } else { 0 })
        }
    }
    function Update-NavColors {
        foreach ($k in $script:NavParts.Keys) {
            $sel = $ui.Nav.SelectedItem -and $ui.Nav.SelectedItem.Tag -eq $k
            $np = $script:NavParts[$k]
            $np.Label.FontWeight = $(if ($sel) { 'SemiBold' } else { 'Normal' })
        }
    }
    # category page: one card per tool or tweak group, with its state
    function New-HubView([string]$Key) {
        $sp = [Windows.Controls.StackPanel]::new()
        foreach ($k in $Pages[$Key].Hub) {
            $pg = $Pages[$k]; if (-not $pg -or ($pg.ProOnly -and -not $script:Pro)) { continue }
            $row = [Windows.Controls.Border]::new(); $row.Style = $window.FindResource('RuleRow'); $row.Cursor = 'Hand'; $row.Padding = '16,14,16,14'
            $g = New-Cols @('40', '*', 'Auto', 'Auto')
            [void](Add-At $g (New-IconWell $pg.Icon 32 $pg.Color) 0)
            $tx = [Windows.Controls.StackPanel]::new(); $tx.VerticalAlignment = 'Center'
            [void]$tx.Children.Add((New-Text $pg.Label 14 'Ink'))
            if ($pg.Desc) { $dl = New-Text $pg.Desc 12 'Ink2'; $dl.TextTrimming = 'CharacterEllipsis'; $dl.TextWrapping = 'NoWrap'; [void]$tx.Children.Add($dl) }
            [void](Add-At $g $tx 1)
            if ($pg.Tab) {   # tweak group: how many are applied
                $rows = @($script:Rows.Values | Where-Object { $_.Tweak.Cat -eq $k })
                $on = @($rows | Where-Object { $_.Applied -eq $true }).Count
                $st = New-Text $(if ($script:StatusReady) { T "$on de $($rows.Count) aplicados" } else { T "$($rows.Count) ajustes" }) 12.5 'Ink2'; $st.VerticalAlignment = 'Center'; $st.Margin = '12,0,12,0'
                [void](Add-At $g $st 2)
            }
            $ch = New-Icon 'chevron' 12 'Ink2'; $ch.Margin = '8,0,0,0'; [void](Add-At $g $ch 3)
            $row.Child = $g
            [void]$sp.Children.Add((New-Bare $row $pg.Label $k { param($src) Select-NavKey ([string]$src.Tag) }))
        }
        $sp
    }
    $script:TabParts = [ordered]@{}
    foreach ($key in @(@('all') + @($Pages.Keys | Where-Object { $_ -ne 'all' }))) {   # "Todos" (All) first
        $pg = $Pages[$key]; if (-not $pg.Tab) { continue }
        $tb = [Windows.Controls.Primitives.ToggleButton]::new(); $tb.Style = $window.FindResource('TabToggle'); $tb.Tag = $key
        $n = if ($key -eq 'all') { $Tweaks.Count } else { @($Tweaks | Where-Object Cat -eq $key).Count }
        $tc = [Windows.Controls.StackPanel]::new(); $tc.Orientation = 'Horizontal'
        $tl = [Windows.Controls.TextBlock]::new(); $tl.Text = T $(if ($key -eq 'all') { 'Todos' } else { $pg.Label }); $tl.VerticalAlignment = 'Center'; [void]$tc.Children.Add($tl)
        $tn = [Windows.Controls.TextBlock]::new(); $tn.Text = "$n"; $tn.FontSize = 12; $tn.Opacity = 0.6; $tn.Margin = '8,0,0,0'; $tn.VerticalAlignment = 'Center'
        [void]$tc.Children.Add($tn)
        $tb.Content = $tc; $tb.ToolTip = (T "$n ajustes")
        $tb.Add_Click({ param($src, $e) Show-Page $src.Tag })
        [void]$ui.Tabs.Children.Add($tb)
        $script:TabParts[$key] = $tb
    }
    function Update-Tabs([string]$Key) { foreach ($k in $script:TabParts.Keys) { $script:TabParts[$k].IsChecked = ($k -eq $Key) } }

    # ---------- tweak cards (like Windows Settings): icon, name, one line, state and toggle;
    # "More info" expands the technical part (what it touches and its current state), computed only when opened
    $script:Rows = [ordered]@{}
    $script:GroupHeads = @{}
    $script:Selected = $null
    $riskChip = @{ Seguro = @('Seguro', 'GreenSoft', 'Green'); Moderado = @('Moderado', 'AmberSoft', 'Amber'); Avanzado = @('Avanzado', 'RedSoft', 'Red') }
    $cats = @($Pages.Keys | Where-Object { $Pages[$_].Tab -and $_ -ne 'all' })
    function Add-CategoryRows([string]$cat) {
        $list = @($Tweaks | Where-Object Cat -eq $cat)
        if (-not $list) { return }
        $head = New-Text $Pages[$cat].Title 14 'Ink' 'SemiBold'; $head.Margin = '2,18,0,8'   # only shown in "All tweaks"
        [void]$ui.TweakList.Children.Add($head)
        $script:GroupHeads[$cat] = @($head)
        foreach ($t in $list) {
            $card = [Windows.Controls.Border]::new(); $card.Style = $window.FindResource('RuleRow'); $card.Padding = '0'; $card.Tag = $t.Id
            $stack = [Windows.Controls.StackPanel]::new()
            $outer = New-Cols @('3', '*')
            $mark = [Windows.Controls.Border]::new(); $mark.SetResourceReference($BgProp, "Cat-$($t.Cat)"); $mark.Visibility = 'Hidden'; $mark.Margin = '0,14,0,14'; $mark.CornerRadius = 2
            [void](Add-At $outer $mark 0)
            $grid = New-Cols @('44', '*', 'Auto', 'Auto', 'Auto'); $grid.Margin = '10,12,10,12'; $grid.Background = [Windows.Media.Brushes]::Transparent; $grid.Cursor = 'Hand'; $grid.Tag = $t.Id
            $icon = if ($TweakIcons.ContainsKey($t.Id)) { $TweakIcons[$t.Id] } else { 'gear-six' }
            [void](Add-At $grid (New-IconWell $icon 32 "Cat-$($t.Cat)") 0)
            $left = [Windows.Controls.StackPanel]::new(); $left.VerticalAlignment = 'Center'
            $nm = New-Text $t.Name 14 'Ink'; $nm.TextWrapping = 'NoWrap'; $nm.TextTrimming = 'CharacterEllipsis'; $nm.ToolTip = $nm.Text
            $ds = New-Text $t.Desc 12 'Ink2'; $ds.TextWrapping = 'NoWrap'; $ds.TextTrimming = 'CharacterEllipsis'; $ds.ToolTip = $ds.Text
            [void]$left.Children.Add($nm); [void]$left.Children.Add($ds)
            [void](Add-At $grid $left 1)
            $chips = [Windows.Controls.StackPanel]::new(); $chips.Orientation = 'Horizontal'; $chips.Margin = '12,0,4,0'
            $rc = $riskChip[$t.Risk]
            if ($t.Risk -ne 'Seguro') { [void]$chips.Children.Add((New-Chip $rc[0] $rc[1] $rc[2])) }
            $state = New-Chip '...' 'Subtle' 'Ink2'; [void]$chips.Children.Add($state)
            [void](Add-At $grid $chips 2)
            $sw = New-Switch; $sw.Margin = '8,0,8,0'; $sw.IsEnabled = $false; $sw.Tag = $t.Id
            [Windows.Automation.AutomationProperties]::SetName($sw, $nm.Text)
            $sw.Add_Click({ param($src, $e) Update-Pending; Select-Row $script:Rows[$src.Tag] })
            [void](Add-At $grid $sw 3)
            $mb = [Windows.Controls.Button]::new(); $mb.Style = $window.FindResource('Btn'); $mb.Background = [Windows.Media.Brushes]::Transparent; $mb.BorderBrush = [Windows.Media.Brushes]::Transparent
            $mb.Padding = '8,0'; $mb.Tag = $t.Id; $mb.ToolTip = T 'Más info'; [Windows.Automation.AutomationProperties]::SetName($mb, ('{0}: {1}' -f (T 'Más info'), $nm.Text))
            $chev = New-Icon 'chevron-down' 12 'Ink2'; $mb.Content = $chev
            $mb.Add_Click({ param($src) Switch-TweakMore $script:Rows[$src.Tag] })
            [void](Add-At $grid $mb 4)
            [void](Add-At $outer $grid 1)
            [void]$stack.Children.Add($outer)
            $more = [Windows.Controls.Border]::new(); $more.Visibility = 'Collapsed'; $more.BorderThickness = '0,1,0,0'; $more.Padding = '57,12,20,14'
            $more.SetResourceReference([Windows.Controls.Border]::BorderBrushProperty, 'Rule')
            [void]$stack.Children.Add($more)
            $card.Child = $stack
            $grid.Add_MouseLeftButtonUp({
                param($src, $e)
                if ($e.OriginalSource -is [Windows.FrameworkElement] -and ($e.OriginalSource.TemplatedParent -is [Windows.Controls.Primitives.ButtonBase] -or $e.OriginalSource -is [Windows.Controls.Primitives.ButtonBase])) { return }
                Select-Row $script:Rows[$src.Tag]
            })
            $grid.Add_MouseLeftButtonDown({
                param($src, $e)
                if ($e.ClickCount -eq 2) { $row = $script:Rows[$src.Tag]; if ($row.Switch.IsEnabled -and -not $script:Busy) { $row.Switch.IsChecked = -not [bool]$row.Switch.IsChecked; Update-Pending; Select-Row $row } }
            })
            [void]$ui.TweakList.Children.Add($card)
            $script:Rows[$t.Id] = @{ Tweak = $t; Switch = $sw; Card = $card; Border = $card; State = $state; Mark = $mark; Applied = $null; Desc = $ds; More = $more; Chev = $chev }
        }
    }
    # "More info": the full description, whether it can be undone and what it really touches on this PC
    function Switch-TweakMore($row) {
        $m = $row.More
        if ($m.Visibility -eq 'Visible') { $m.Visibility = 'Collapsed'; $row.Chev.Text = [string][char]0xE70D; return }
        $t = $row.Tweak; $sp = [Windows.Controls.StackPanel]::new()
        $d = New-Text $(if ($t.Detail) { $t.Detail } else { $t.Desc }) 13 'Ink2'; $d.Margin = '0,0,0,8'; [void]$sp.Children.Add($d)
        $chips = [Windows.Controls.WrapPanel]::new(); $chips.Margin = '0,0,0,8'
        [void]$chips.Children.Add((New-Chip $(if ($t.Retired) { 'Retirado' } elseif ($t.Presets -contains 'R') { 'En Recomendado' } elseif ($t.Presets -contains 'A') { 'En Avanzado' } else { 'Solo a mano' }) 'Subtle' 'Ink2'))
        if ($t.Reboot) { [void]$chips.Children.Add((New-Chip 'Pide reinicio' 'Subtle' 'Ink2')) }
        [void]$chips.Children.Add((New-Chip $(if ($t.Irreversible) { 'Sin vuelta atrás' } else { 'Se puede deshacer' }) 'Subtle' 'Ink2'))
        [void]$sp.Children.Add($chips)
        if ($script:OtherAccount -and $t.PerUser) { [void]$sp.Children.Add((New-Text $OtherAccountWhy 12 'Ink2')); $m.Child = $sp; $m.Visibility = 'Visible'; $row.Chev.Text = [string][char]0xE70E; return }
        $revert = [bool]$row.Applied
        $diff = try { @(Get-TweakDiff $t $revert) } catch { @() }
        $ht = New-Text $(if ($revert) { 'Qué vuelve al revertir' } else { 'Qué cambia al aplicar' }) 12 'Ink' 'SemiBold'; $ht.Margin = '0,4,0,4'; [void]$sp.Children.Add($ht)
        $shown = 0
        foreach ($l in $diff) {
            if ($shown -ge 12) { [void]$sp.Children.Add((New-Text "y $($diff.Count - 12) más" 12 'Ink2')); break }
            $li = New-Cols @('*', 'Auto'); $li.Margin = '0,2,0,2'
            $tg = New-Mono $l.Target 11.5 'Ink2'; $tg.TextTrimming = 'CharacterEllipsis'; $tg.ToolTip = $l.Target; [void](Add-At $li $tg 0)
            $vv = New-Mono $(if ($l.Same) { T "$($l.Before)" } else { "$(T $l.Before)$(T '  →  ')$(T $l.After)" }) 11.5 $(if ($l.Same) { 'Muted' } else { 'Ink' }); $vv.Margin = '16,0,0,0'
            [void](Add-At $li $vv 1)
            [void]$sp.Children.Add($li); $shown++
        }
        if (-not $diff) { [void]$sp.Children.Add((New-Text 'Nada que cambiar en este equipo.' 12 'Ink2')) }
        $m.Child = $sp; $m.Visibility = 'Visible'; $row.Chev.Text = [string][char]0xE70E
        Start-FadeIn $sp 0 4
    }
    # Before showing the window, only the first two categories and only when a tweak page opens (Home shows none); the
    # rest once it is on the screen, so it appears sooner. Update-Status finishes these steps before it paints its answer.
    $script:FirstCats = if ($Pages.Contains($Page) -and $Pages[$Page].Tab) { 2 } else { 0 }
    foreach ($cat in @($cats | Select-Object -First $script:FirstCats)) { Add-CategoryRows $cat }
    Add-Later { Import-TweakCode }
    $script:CatsLeft = [Collections.Generic.Queue[string]]::new([string[]]@($cats | Select-Object -Skip $script:FirstCats))
    foreach ($cat in $script:CatsLeft) { Add-Later { Add-CategoryRows $script:CatsLeft.Dequeue() } }
    # a category page counts the rows of its groups, so it is painted again too
    Add-Later { if ($script:CurrentPage -and ($Pages[$script:CurrentPage].Tab -or $Pages[$script:CurrentPage].Hub)) { Show-Page $script:CurrentPage } }
    foreach ($tool in $script:Tools) { Add-Later { Import-Tool ($script:Tools | Where-Object { -not $script:ToolsRead[$_.id] } | Select-Object -First 1) } }

    # ---------- details: exactly what changes
    function Select-Row($row) {
        if ($script:Selected -and $script:Selected -ne $row) { $script:Selected.Card.ClearValue([Windows.Controls.Border]::BorderBrushProperty) }
        $script:Selected = $row
        if ($row) { $row.Card.SetResourceReference([Windows.Controls.Border]::BorderBrushProperty, "Cat-$($row.Tweak.Cat)") }
        Show-Detail $row
    }    function Show-Detail($row) {
        $d = $ui.Detail; $d.Children.Clear()
        if (-not $row) {
            $well = [Windows.Controls.Border]::new(); $well.Width = 40; $well.Height = 40; $well.CornerRadius = 8; $well.HorizontalAlignment = 'Left'
            $well.SetResourceReference($BgProp, 'AccentSoft')
            $wi = New-Icon 'sliders-horizontal' 18 'Accent'; $wi.HorizontalAlignment = 'Center'; $well.Child = $wi
            [void]$d.Children.Add($well)
            $et = New-Text 'Elige un ajuste' 20 'Ink' 'SemiBold'; $et.FontFamily = $window.FindResource('Display'); $et.Margin = '0,16,0,6'
            [void]$d.Children.Add($et)
            [void]$d.Children.Add((New-Text 'Toca un ajuste para ver qué cambia, o pulsa Recomendado.' 14 'Ink2'))
            return
        }
        $t = $row.Tweak
        $hd = New-Cols @('52', '*')
        [void](Add-At $hd (New-IconWell $(if ($TweakIcons.ContainsKey($t.Id)) { $TweakIcons[$t.Id] } else { 'gear-six' }) 40 "Cat-$($t.Cat)") 0)
        $tt = New-Text $t.Name 18 'Ink' 'SemiBold'; $tt.FontFamily = $window.FindResource('Display'); $tt.VerticalAlignment = 'Center'
        [void](Add-At $hd $tt 1)
        [void]$d.Children.Add($hd)
        $ds = New-Text $(if ($t.Detail) { $t.Detail } else { $t.Desc }) 13.5 'Ink2'; $ds.Margin = '0,10,0,10'; [void]$d.Children.Add($ds)

        $chips = [Windows.Controls.WrapPanel]::new()
        $rc = $riskChip[$t.Risk]; [void]$chips.Children.Add((New-Chip $rc[0] $rc[1] $rc[2]))
        [void]$chips.Children.Add((New-Chip $(if ($t.Retired) { 'Retirado' } elseif ($t.Presets -contains 'R') { 'En Recomendado' } elseif ($t.Presets -contains 'A') { 'En Avanzado' } else { 'Solo a mano' }) 'Paper3' 'Ink2'))
        if ($t.Reboot) { [void]$chips.Children.Add((New-Chip 'Reinicio' 'Paper3' 'Ink2')) }
        if ($t.Irreversible) { [void]$chips.Children.Add((New-Chip 'Sin vuelta atrás' 'Paper3' 'Ink2')) }
        [void]$d.Children.Add($chips)
        if ($script:OtherAccount -and $t.PerUser) { $ot = New-Text $OtherAccountWhy 13.5 'Ink'; $ot.Margin = '0,16,0,0'; [void]$d.Children.Add($ot); return }
        $revert = [bool]$row.Applied
        $diff = try { @(Get-TweakDiff $t $revert) } catch { @() }
        $changes = @($diff | Where-Object { -not $_.Same }).Count
        if (-not $script:Pro) {
            # simple view: no keys or values, only whether something changes and how to see it
            $n = $changes
            $box = [Windows.Controls.Border]::new(); $box.CornerRadius = 10; $box.Padding = '14,12'; $box.Margin = '0,16,0,0'
            $box.SetResourceReference($BgProp, 'Subtle')
            $bg = New-Cols @('Auto', '*')
            $bi = New-Icon $(if ($revert -or $n) { 'arrow-counter-clockwise' } else { 'check' }) 16 'Ink2'; $bi.Margin = '0,2,12,0'; $bi.VerticalAlignment = 'Top'
            [void](Add-At $bg $bi 0)
            $msg = if ($t.Irreversible -and -not $revert) { 'Este no se puede deshacer desde el panel. Lee bien la descripción.' }
                   elseif ($revert) { 'Está aplicado. Si lo desactivas, Windows vuelve a como estaba.' }
                   elseif ($n) { 'Al aplicarlo se guarda cómo estaba, para poder revertirlo cuando quieras.' }
                   else { 'En este equipo ya está así.' }
            [void](Add-At $bg (New-Text $msg 13.5 'Ink') 1)
            $box.Child = $bg
            [void]$d.Children.Add($box)
            $pro = New-Text 'Con «Mostrar detalles técnicos» ves las claves, servicios y tareas.' 12 'Ink2'; $pro.Margin = '0,12,0,0'
            [void]$d.Children.Add($pro)
            Start-FadeIn $d
            return
        }
        $bk = Get-Backup $t.Id
        $bkt = New-Text $(if ($bk) { "Copia de seguridad del $($bk.Time -replace 'T', ' a las ')" } else { 'Sin copia todavía: se guarda al aplicar.' }) 12.5 'Muted'
        $bkt.Margin = '0,10,0,0'; [void]$d.Children.Add($bkt)

        $h2 = New-Cols @('*', 'Auto'); $h2.Margin = '0,18,0,6'
        $h2t = New-Text $(if ($revert) { 'Qué vuelve al revertir' } else { 'Qué cambia al aplicar' }) 15 'Ink' 'SemiBold'; $h2t.FontFamily = $window.FindResource('Display')
        [void](Add-At $h2 $h2t 0)
        $h2c = New-Mono "$changes de $($diff.Count)" 12.5 'Muted'; $h2c.VerticalAlignment = 'Bottom'; [void](Add-At $h2 $h2c 1)
        [void]$d.Children.Add($h2)
        [void]$d.Children.Add((New-Ruled))
        $shown = 0
        foreach ($l in $diff) {
            if ($shown -ge 30) { $more = New-Text "y $($diff.Count - 30) más" 12.5 'Muted'; $more.Margin = '0,8,0,0'; [void]$d.Children.Add($more); break }
            $li = [Windows.Controls.Border]::new(); $li.SetResourceReference([Windows.Controls.Border]::BorderBrushProperty, 'Rule'); $li.BorderThickness = '0,0,0,1'; $li.Padding = '0,7'
            $sp = [Windows.Controls.StackPanel]::new()
            $tg = New-Mono $l.Target 12 'Ink2'; $tg.TextWrapping = 'Wrap'
            [void]$sp.Children.Add($tg)
            $vg = [Windows.Controls.WrapPanel]::new(); $vg.Margin = '0,3,0,0'
            if ($l.Same) { [void]$vg.Children.Add((New-Text "sin cambios: $($l.Before)" 12.5 'Muted')) }
            else {
                $b4 = New-Text $l.Before 12.5 'Muted'; $b4.TextDecorations = 'Strikethrough'
                $ar = New-Text '  →  ' 12.5 'Muted'
                $af = New-Text $l.After 12.5 $(if ($revert) { 'Ink' } else { 'Green' }) 'SemiBold'
                foreach ($x in $b4, $ar, $af) { [void]$vg.Children.Add($x) }
            }
            [void]$sp.Children.Add($vg)
            $li.Child = $sp
            [void]$d.Children.Add($li); $shown++
        }
        if (-not $diff) { [void]$d.Children.Add((New-Text 'Nada que cambiar en este equipo.' 13 'Muted')) }
        Start-FadeIn $d
    }

    # ---------- search (Ctrl+K): tools, tweak groups, each tweak, repair and backup action, and the apps to install, by name, description, id or keywords
    $script:SearchIndex = $null
    # without accents or capitals: "raton" finds "Ratón"
    function Get-PlainText([string]$Text) { ($Text.Normalize([Text.NormalizationForm]::FormD) -replace '\p{Mn}').ToLowerInvariant() }
    function Get-SearchIndex {
        $items = @()
        foreach ($k in $Pages.Keys) {
            $pg = $Pages[$k]
            if ($pg.Header -or $pg.Hub -or $k -eq 'all' -or ($pg.ProOnly -and -not $script:Pro)) { continue }
            $kw = if ($pg.Tool -and $pg.Tool.keywords) { @($pg.Tool.keywords) -join ' ' } else { '' }
            $cat = if ($pg.Parent) { T $Pages[$pg.Parent].Title } else { '' }
            $items += [pscustomobject]@{ Key = $k; Tweak = $null; Icon = $pg.Icon; Name = (T $pg.Label); Cat = $cat; Text = "$(T $pg.Label) $($pg.Label) $(T $pg.Desc) $k $kw"; Rank = 0; App = '' }
        }
        foreach ($row in $script:Rows.Values) {
            $tw = $row.Tweak
            $items += [pscustomobject]@{ Key = $tw.Cat; Tweak = $tw.Id; Icon = $(if ($TweakIcons.ContainsKey($tw.Id)) { $TweakIcons[$tw.Id] } else { 'gear-six' }); Name = $tw.Name
                                         Cat = (T $Pages[$tw.Cat].Title); Text = "$($tw.Name) $($tw.Desc) $($tw.Id) $($tw.Also)"; Rank = 1; App = '' }
        }
        foreach ($p in @('tools', $ToolDefs), @('repair', $RepairDefs)) {
            if (-not $Pages.Contains($p[0])) { continue }
            foreach ($d in $p[1]) { $items += [pscustomobject]@{ Key = $p[0]; Tweak = $null; Icon = $d.Icon; Name = (T $d.Name); Cat = (T $Pages[$p[0]].Label); Text = "$(T $d.Name) $($d.Name) $(T $d.Desc)"; Rank = 1; App = '' } }
        }
        if ($Pages.Contains('install')) {
            foreach ($grp in $AppCatalog.Keys) { foreach ($a in $AppCatalog[$grp]) {
                $items += [pscustomobject]@{ Key = 'install'; Tweak = $null; Icon = 'download-simple'; Name = (T $a.Name); Cat = (T $Pages['install'].Label); Text = "$(T $a.Name) $($a.Name) $($a.Id) $grp $(T $grp)"; Rank = 2; App = $a.Name }
            } }
        }
        foreach ($x in $items) { $x.Text = Get-PlainText $x.Text }
        $items
    }
    # the entries that have every word. If none has them (somebody wrote a whole sentence), the ones with the most of its long words.
    function Find-SearchHits($Index, [string]$Query, [int]$Max = 12) {
        $words = @((Get-PlainText $Query) -split '\s+' | Where-Object { $_ })
        if (-not $words.Count) { return }
        $long = @($words | Where-Object { $_.Length -ge 4 }); $full = @(); $some = @(); $at = 0
        foreach ($x in $Index) {
            $at++; $n = 0; foreach ($w in $words) { if ($x.Text.Contains($w)) { $n++ } }
            $m = 0; foreach ($w in $long) { if ($x.Text.Contains($w)) { $m++ } }
            if (-not $n) { continue }
            $name = Get-PlainText $x.Name
            $o = [pscustomobject]@{ Hit = $x; Long = $m; Order = 1000 * $(if ($name.StartsWith($words[0])) { 0 } elseif ($name.Contains($words[0])) { 1 } else { 2 }) + 10000 * $x.Rank * [int](-not $name.Contains($words[0])) + $at }
            if ($n -eq $words.Count) { $full += $o } elseif ($m) { $some += $o }
        }
        if (-not $full.Count -and $some.Count) { $top = ($some | Measure-Object Long -Maximum).Maximum; $full = @($some | Where-Object Long -eq $top) }
        $full | Sort-Object Order | Select-Object -First $Max | ForEach-Object { $_.Hit }
    }
    function Update-Search {
        $ui.SearchHint.Visibility = if ($ui.SearchBox.Text) { 'Collapsed' } else { 'Visible' }
        $q = $ui.SearchBox.Text.Trim()
        if (-not $q) { $ui.SearchPopup.IsOpen = $false; return }
        if (-not $script:SearchIndex) { $script:SearchIndex = @(Get-SearchIndex) }
        $hits = @(Find-SearchHits $script:SearchIndex $q)
        $ui.SearchList.Items.Clear()
        foreach ($h in $hits) {
            $g = New-Cols @('32', '*', 'Auto'); $g.Tag = $h; [Windows.Automation.AutomationProperties]::SetName($g, (@($h.Name, $h.Cat | Where-Object { $_ }) -join ', '))
            [void](Add-At $g (New-Icon $h.Icon 16 'Ink2') 0)
            $tx = [Windows.Controls.StackPanel]::new()
            $n = New-Text $h.Name 13.5 'Ink'; $n.TextTrimming = 'CharacterEllipsis'; $n.TextWrapping = 'NoWrap'; $n.Text = $h.Name; [void]$tx.Children.Add($n)
            if ($h.Cat) { $c = New-Text $h.Cat 11.5 'Ink2'; $c.Text = $h.Cat; [void]$tx.Children.Add($c) }
            [void](Add-At $g $tx 1)
            if ($h.Tweak) {
                $r = $script:Rows[$h.Tweak]
                $st = New-Text $(if ($r.Applied -eq $true) { 'Aplicado' } elseif ($r.Applied -eq $false) { 'No aplicado' } else { '' }) 11.5 $(if ($r.Applied -eq $true) { 'Green' } else { 'Ink2' })
                $st.VerticalAlignment = 'Center'; $st.Margin = '10,0,0,0'; [void](Add-At $g $st 2)
            }
            [void]$ui.SearchList.Items.Add($g)
        }
        if (-not $hits.Count) { $em = [Windows.Controls.ListBoxItem]::new(); $em.IsEnabled = $false; $em.Content = (New-Text 'Sin resultados' 13 'Ink2'); [void]$ui.SearchList.Items.Add($em) }
        else { $ui.SearchList.SelectedIndex = 0 }
        $ui.SearchPopup.IsOpen = $true
    }
    function Open-SearchHit($h) {
        if (-not $h) { return }
        $ui.SearchPopup.IsOpen = $false; $ui.SearchBox.Text = ''
        Select-NavKey $h.Key
        if ($h.App) { Set-AppView 'all'; $script:AppSearch.Text = $h.App }
        if ($h.Tweak) {
            $script:SearchJump = $script:Rows[$h.Tweak]; Select-Row $script:SearchJump
            [void]$window.Dispatcher.BeginInvoke([Action] { if ($script:SearchJump) { $script:SearchJump.Card.BringIntoView() } }, [Windows.Threading.DispatcherPriority]::Loaded)
        }
    }
    $ui.SearchHint.Text = T 'Buscar'
    $ui.SearchBox.Add_TextChanged({ Update-Search })
    $ui.SearchBox.Add_PreviewKeyDown({
        param($src, $e)
        $n = $ui.SearchList.Items.Count
        switch ($e.Key) {
            'Down'   { if ($n) { $ui.SearchList.SelectedIndex = [math]::Min($n - 1, $ui.SearchList.SelectedIndex + 1) }; $e.Handled = $true }
            'Up'     { if ($n) { $ui.SearchList.SelectedIndex = [math]::Max(0, $ui.SearchList.SelectedIndex - 1) }; $e.Handled = $true }
            'Return' { if ($ui.SearchList.SelectedItem -is [Windows.Controls.Grid]) { Open-SearchHit $ui.SearchList.SelectedItem.Tag }; $e.Handled = $true }
            'Escape' { $ui.SearchBox.Text = ''; $ui.SearchPopup.IsOpen = $false; [void]$ui.Nav.Focus(); $e.Handled = $true }
        }
    })
    $ui.SearchList.Add_MouseLeftButtonUp({ if ($ui.SearchList.SelectedItem -is [Windows.Controls.Grid]) { Open-SearchHit $ui.SearchList.SelectedItem.Tag } })
    $window.Add_PreviewKeyDown({
        param($src, $e)
        if ($e.Key -eq 'K' -and ([Windows.Input.Keyboard]::Modifiers -band [Windows.Input.ModifierKeys]::Control)) { [void]$ui.SearchBox.Focus(); $ui.SearchBox.SelectAll(); $e.Handled = $true }
        # Ctrl+F: the search box of the page on screen, if it has one; Esc inside it empties it
        elseif ($e.Key -eq 'F' -and $script:PageSearch -and ([Windows.Input.Keyboard]::Modifiers -band [Windows.Input.ModifierKeys]::Control)) {
            if ($script:PageSearch.IsVisible) { [void]$script:PageSearch.Focus(); try { $script:PageSearch.SelectAll() } catch {}; $e.Handled = $true }
        }
        elseif ($e.Key -eq 'Escape' -and $script:PageSearch -and $script:PageSearch.IsKeyboardFocusWithin -and $script:PageSearch.Text) { $script:PageSearch.Text = ''; $e.Handled = $true }
    })
    # ---------- Activity: one button copies a short report (version, Windows, admin, last 50 log lines) with no user folder in it
    $vf = Join-Path $PSScriptRoot 'version.txt'
    $script:ReportVersion = 'desarrollo'
    try { if (Test-Path -LiteralPath $vf) { $script:ReportVersion = ((Get-Content -LiteralPath $vf -TotalCount 1 -ErrorAction Stop) -replace '[^\w.+-]', '') } } catch { $script:ReportVersion = 'desarrollo' }
    if (-not $script:ReportVersion) { $script:ReportVersion = 'desarrollo' }
    $logView = $ui.LogPage.Child; $ui.LogPage.Child = $null
    $logDock = [Windows.Controls.DockPanel]::new()
    $btnReport = New-Btn 'Copiar para un reporte'; $btnReport.HorizontalAlignment = 'Right'; $btnReport.Margin = '0,10,12,0'
    $btnReport.ToolTip = T 'Copia la versión, tu Windows, si hay permisos de administrador y las últimas 50 líneas del registro. Tu carpeta de usuario sale como %USERPROFILE%.'
    [Windows.Controls.DockPanel]::SetDock($btnReport, 'Top')
    [void]$logDock.Children.Add($btnReport); [void]$logDock.Children.Add($logView)
    $ui.LogPage.Child = $logDock
    $btnReport.Add_Click({
        $win = '?'
        try {
            $cv = Get-ItemProperty -LiteralPath 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion' -ErrorAction Stop
            $win = "$($cv.CurrentBuild).$($cv.UBR) $($cv.DisplayVersion)".Trim()
        } catch { $win = [Environment]::OSVersion.Version.ToString() }
        $lines = @()
        try { $lines = @(Get-Content -LiteralPath $script:LogFile -Tail 50 -Encoding UTF8 -ErrorAction Stop) }
        catch { $lines = @(($script:LogBox.Text -split "`r?`n") | Where-Object { $_ } | Select-Object -Last 50) }
        $ver = if ($script:ReportVersion -eq 'desarrollo') { T 'desarrollo' } else { $script:ReportVersion }
        $text = (@("OptiEleven: $ver", "Windows: $win", "Admin: $(if ($script:IsAdmin) { 'yes' } else { 'no' })", '') + $lines) -join "`r`n"
        if ($env:USERPROFILE) { $text = $text -replace [regex]::Escape($env:USERPROFILE), '%USERPROFILE%' }
        try { [Windows.Clipboard]::SetText($text); Write-Log 'Informe copiado. Pégalo en tu reporte.' 'OK' }
        catch { Write-Log "No se pudo copiar al portapapeles: $($_.Exception.Message)" 'ERROR' }
    })
    # ---------- System
    [void]$ui.ToolGrid.Children.Add((New-Ruled))
    $fill = { for ($k = 0; $k -lt $ToolDefs.Count; $k++) {
        $td = $ToolDefs[$k]
        $btn = New-Btn $td.Button; $btn.Tag = $k
        if ($td.Admin -and -not $script:IsAdmin) { $btn.IsEnabled = $false; $btn.ToolTip = T 'Necesita permisos de administrador' }
        $btn.Add_Click({
            param($src, $e)
            $def = $ToolDefs[[int]$src.Tag]
            if ($def.Admin -and -not (Confirm-Admin)) { return }
            Set-Busy $true
            try { & $def.Action } catch { Write-Log "$($def.Name): $($_.Exception.Message)" 'ERROR' } finally { if (-not $script:PanelJobNow) { Set-Busy $false } }   # an action in the background ends it itself
        })
        [void]$ui.ToolGrid.Children.Add((New-ActionRow $td.Icon $td.Name $td.Desc $btn))
    } }
    if ($Page -eq 'tools') { & $fill } else { Add-Later $fill }

    # ---------- live monitor (in the background so the window doesn't freeze)
    $script:Telemetry = [hashtable]::Synchronized(@{ Stop = $false })
    $script:TelePs = [powershell]::Create()
    [void]$script:TelePs.AddScript({
        # One tick used to cost ~850 ms of WMI work (full Win32_OperatingSystem and two formatted perf classes that
        # sample twice). Now: RAM from GlobalMemoryStatusEx, CPU from a reused perf counter, GPU from the raw class
        # with one reused CIM session (~50 ms). Each source falls back to the old query if it can't be opened.
        $ci = $null; try { Add-Type -AssemblyName Microsoft.VisualBasic -ErrorAction Stop; $ci = [Microsoft.VisualBasic.Devices.ComputerInfo]::new() } catch {}
        $cpu = $null; try { $cpu = [Diagnostics.PerformanceCounter]::new('Processor', '% Processor Time', '_Total'); [void]$cpu.NextValue() } catch { $cpu = $null }
        $cim = @{}; try { $cim.CimSession = New-CimSession -ErrorAction Stop } catch {}
        # ServiceController is in System.ServiceProcess, which PowerShell 5.1 only loads once Get-Service runs: without
        # this the type isn't found, every tick throws before Ready and the monitor stays at "--"
        $svcNet = $false; try { Add-Type -AssemblyName System.ServiceProcess -ErrorAction Stop; $svcNet = $true } catch {}
        $prevGpu = @{}
        while (-not $T.Stop) {
            if ($T.Paused) { $prevGpu = @{}; Start-Sleep -Milliseconds 500; continue }   # window minimized: nothing to show, no WMI load
            try {
                if ($ci) { $T.RamTotal = [double]$ci.TotalPhysicalMemory; $T.RamUsed = $T.RamTotal - [double]$ci.AvailablePhysicalMemory }
                else { $o = Get-CimInstance Win32_OperatingSystem -Property TotalVisibleMemorySize, FreePhysicalMemory; $T.RamTotal = $o.TotalVisibleMemorySize * 1KB; $T.RamUsed = ($o.TotalVisibleMemorySize - $o.FreePhysicalMemory) * 1KB }
                $T.Cpu = if ($cpu) { [double]$cpu.NextValue() } else { [double](Get-CimInstance @cim Win32_PerfFormattedData_PerfOS_Processor -Filter "Name='_Total'" -Property PercentProcessorTime).PercentProcessorTime }
                # GPU: 3D engine busy time (100 ns units) since the last tick, summed over all instances like the formatted class did.
                # The first tick after start or restore has no previous sample: it keeps the last value (0 at start).
                $sum = 0.0; $now = @{}; $hadPrev = $prevGpu.Count -gt 0
                foreach ($g in @(Get-CimInstance @cim Win32_PerfRawData_GPUPerformanceCounters_GPUEngine -Filter "Name LIKE '%engtype_3D'" -Property Name, UtilizationPercentage, Timestamp_Sys100NS -ErrorAction SilentlyContinue)) {
                    $now[$g.Name] = $g; $p = $prevGpu[$g.Name]
                    if ($p -and $g.Timestamp_Sys100NS -gt $p.Timestamp_Sys100NS -and $g.UtilizationPercentage -ge $p.UtilizationPercentage) {
                        $sum += 100.0 * ([double]$g.UtilizationPercentage - [double]$p.UtilizationPercentage) / ([double]$g.Timestamp_Sys100NS - [double]$p.Timestamp_Sys100NS)
                    }
                }
                $prevGpu = $now; if ($hadPrev -or $null -eq $T.Gpu) { $T.Gpu = [math]::Max(0, [math]::Min(100, $sum)) }
                $T.Proc = [Diagnostics.Process]::GetProcesses().Length
                if ($svcNet) { $n = 0; foreach ($s in [ServiceProcess.ServiceController]::GetServices()) { if ($s.Status -eq 'Running') { $n++ } }; $T.Svc = $n }
                else { $T.Svc = @(Get-Service -ErrorAction SilentlyContinue | Where-Object Status -eq 'Running').Count }
                # of the graphics card (with two, the one with more memory). The one Windows gives for the board needs administrator rights and is often a fixed number
                $hot = @([GP.Gpu]::Read() | Where-Object Temperature | Sort-Object Memory -Descending)[0]
                $T.Temp = if ($hot) { [math]::Round($hot.Temperature) } else { $null }
                $T.Ready = $true
            }
            catch {}
            Start-Sleep -Milliseconds 1500
        }
        if ($cim.CimSession) { Remove-CimSession $cim.CimSession -ErrorAction SilentlyContinue }
        if ($cpu) { $cpu.Dispose() }
    })
    # it starts once the window is on screen: its runspace and WMI queries would only delay it
    Add-Later {
        $rs = [runspacefactory]::CreateRunspace(); $rs.Open(); $rs.SessionStateProxy.SetVariable('T', $script:Telemetry)
        $script:TelePs.Runspace = $rs
        [void]$script:TelePs.BeginInvoke()
    }
    $window.Add_Closed({ $script:Telemetry.Stop = $true })
    # don't close with the booster on without warning: paused services would stay paused
    $window.Add_Closing({
        param($src, $e)
        Save-WindowPlace; Import-Tools   # the Booster's, below
        if ($script:CloseNow) { return }
        if ($script:PanelJobNow) {
            # closing would cut the change halfway
            $e.Cancel = $true; $script:ExitAll = $false
            [void][Windows.MessageBox]::Show($window, (T 'OptiEleven está terminando un cambio en tu PC. Espera a que acabe para cerrarlo.'), 'OptiEleven', 'OK', 'Information')
            return
        }
        # no prompt when switching language or updating: the booster stays on and the new window reads it from boost.json
        if (-not $script:Relaunch -and -not $script:UpdateRestart -and $script:BoostFile -and (Test-Path $script:BoostFile) -and $script:IsAdmin) {
            $r = [Windows.MessageBox]::Show($window, (T "El Game Booster sigue activo: hay servicios pausados y apps cerradas.`n`n¿Restaurarlo todo antes de salir?"), 'OptiEleven', 'YesNoCancel', 'Warning')
            if ($r -eq 'Cancel') { $e.Cancel = $true; $script:ExitAll = $false }
            elseif ($r -eq 'Yes') { $e.Cancel = $true; Stop-Boost { $script:CloseNow = $true; $window.Close() } }   # it closes once everything is back
        }
    })

    $script:Stats = [ordered]@{}
    $StatColors = @{ Cpu = 'Ink'; Gpu = 'Ink'; Ram = 'Ink'; Temp = 'Ink'; Proc = 'Ink'; Svc = 'Ink'; Tweaks = 'Ink' }
    foreach ($s in @(@('Cpu', 'CPU'), @('Gpu', 'GPU'), @('Ram', 'RAM'), @('Temp', 'Temperatura GPU'), @('Proc', 'Procesos'), @('Svc', 'Servicios'), @('Tweaks', 'Ajustes aplicados'))) {
        $l = New-Text $s[1] 12 'Ink2'; $l.Margin = '0,0,6,0'; $l.VerticalAlignment = 'Center'
        $v = New-Text '--' 12 $StatColors[$s[0]] 'SemiBold'; $v.TextWrapping = 'NoWrap'; $v.Margin = '0,0,20,0'; $v.VerticalAlignment = 'Center'
        [void]$ui.StatList.Children.Add($l); [void]$ui.StatList.Children.Add($v)
        $script:Stats[$s[0]] = $v
        if ($s[0] -in 'Proc', 'Svc') { $script:ProOnly += $l, $v }   # not needed in the simple view
        if ($s[0] -eq 'Temp') { $v.Tag = $l; $l.Visibility = $v.Visibility = 'Collapsed' }   # only on screen while the driver says it
    }
    $updateStats = {
        $T = $script:Telemetry
        if (-not $T.Ready) { return }
        $script:Stats.Cpu.Text = (T '{0:N0} %') -f $T.Cpu
        $script:Stats.Gpu.Text = (T '{0:N0} %') -f $T.Gpu
        $script:Stats.Ram.Text = (T '{0:N1} / {1:N0} GB') -f ($T.RamUsed / 1GB), ($T.RamTotal / 1GB)
        # no Update-HomeStats here: the Home ring uses none of these live values, and redrawing it every tick
        # rebuilt its legend and restarted its 0.9 s animation on the UI thread. Home recalculates on open,
        # after each status check (Update-Pending) and after "Free up".
        $script:Stats.Temp.Text = "$($T.Temp) °C"; $script:Stats.Temp.Visibility = $script:Stats.Temp.Tag.Visibility = $(if ($null -ne $T.Temp) { 'Visible' } else { 'Collapsed' })
        # plain numbers skip T: no entry or pattern of the language files matches them, so T only spent time looking
        $script:Stats.Proc.Text = "$($T.Proc)"
        $script:Stats.Svc.Text = "$($T.Svc)"
    }
    $timer = New-Timer 1.5 $updateStats; $timer.Add_Tick({ Sync-Look })
    # minimized: the stats timer stops, the monitor thread pauses and the panel gives its memory back to the game; restoring paints at once
    $window.Add_StateChanged({ $min = $window.WindowState -eq 'Minimized'; $script:Telemetry.Paused = $min; if ($min) { $timer.Stop(); [GC]::Collect(); [void][GP.Ws]::EmptyWorkingSet([GP.Mem]::GetCurrentProcess()) } else { $timer.Start(); & $updateStats } })

    # ---------- state and change sheet
    $script:Busy = $false
    function Get-Pending { @(foreach ($r in $script:Rows.Values) { if ($null -ne $r.Applied -and ([bool]$r.Switch.IsChecked -ne $r.Applied)) { $r } }) }
    # closed by Windows or by an installer, with nobody to ask: the switches that were moved and not applied are kept for the next time
    $script:PendingFile = Join-Path $script:Root 'pending.txt'
    function Save-Pending { try { $ids = @(Get-Pending | ForEach-Object { $_.Tweak.Id }); if ($ids) { [IO.File]::WriteAllLines($script:PendingFile, [string[]]$ids) } } catch {} }
    function Restore-Pending {
        if (-not (Test-Path -LiteralPath $script:PendingFile)) { return }
        $ids = try { [IO.File]::ReadAllLines($script:PendingFile); [IO.File]::Delete($script:PendingFile) } catch { return }
        foreach ($id in $ids) { $row = $script:Rows[$id]; if ($row -and $null -ne $row.Applied) { $row.Switch.IsChecked = -not $row.Applied } }
    }
    function Update-Pending {
        $applied = 0
        foreach ($row in $script:Rows.Values) {
            # each card's chip is repainted only when its state changes: this runs on every switch flip
            $want = [bool]$row.Switch.IsChecked
            $key = if ($null -eq $row.Applied) { 'na' } elseif ($want -ne $row.Applied) { "pending-$want" } elseif ($row.Applied) { 'applied' } elseif (Get-Backup $row.Tweak.Id) { 'outside' } else { 'off' }
            if ($row.Applied -eq $true) { $applied++ }
            if ($row.ChipKey -eq $key) { continue }
            $row.ChipKey = $key
            switch ($key) {
                'na' { Set-Chip $row.State 'No disponible' 'Subtle' 'Ink2'; if ($script:OtherAccount -and $row.Tweak.PerUser) { $row.State.ToolTip = T $OtherAccountWhy } }
                'pending-True' { Set-Chip $row.State 'Se aplicará' 'Accent' 'AccentInk' }
                'pending-False' { Set-Chip $row.State 'Se revertirá' 'Accent' 'AccentInk' }
                'applied' { Set-Chip $row.State 'Aplicado' 'GreenSoft' 'Green' }
                'outside' { Set-Chip $row.State 'Cambiado fuera' 'AmberSoft' 'Amber'; $row.State.ToolTip = T 'Lo aplicaste con el panel, pero Windows u otro programa lo ha vuelto a cambiar.' }
                default { Set-Chip $row.State $null $null $null }
            }
            $row.Mark.Visibility = if ($key -like 'pending-*') { 'Visible' } else { 'Hidden' }
        }
        $script:Stats.Tweaks.Text = T "$applied de $($script:Rows.Count)"; $script:AppliedCount = $applied
        if ($script:CurrentPage -eq 'home') { Update-HomeStats }
        $pend = Get-Pending
        $na = @($pend | Where-Object { $_.Switch.IsChecked }).Count; $nr = $pend.Count - $na
        $ui.LedgerCount.Text = "$($pend.Count)"; $ui.LedgerApply.Text = "$na"; $ui.LedgerRevert.Text = "$nr"
        $ui.LedgerReboot.Text = T $(if ($pend | Where-Object { $_.Tweak.Reboot }) { 'sí' } else { 'no' })
        $ui.QueueText.Text = "$($pend.Count)"
        $ui.QueuePill.SetResourceReference($BgProp, $(if ($pend.Count) { 'Accent' } else { 'Subtle' }))
        $ui.QueueText.SetResourceReference($FgProp, $(if ($pend.Count) { 'AccentInk' } else { 'Ink2' }))
        $ui.LedgerList.Children.Clear()
        if ($pend.Count -eq 0) {
            $ui.LedgerSub.Text = T 'Nada pendiente'
            $e = New-Text 'Mueve un interruptor o elige un preset.' 12.5 'Ink2'; $e.Margin = '0,2,0,0'
            [void]$ui.LedgerList.Children.Add($e)
        }
        else {
            $ui.LedgerSub.Text = T $(if ($pend.Count -eq 1) { '1 cambio por aplicar' } else { "$($pend.Count) cambios por aplicar" })
            foreach ($row in $pend) {
                $li = New-Cols @('22', '*'); $li.Margin = '0,0,0,4'
                $sym = New-Icon $(if ($row.Switch.IsChecked) { 'plus' } else { 'arrow-counter-clockwise' }) 13 'Ink'; $sym.VerticalAlignment = 'Top'; $sym.Margin = '0,3,0,0'
                [void](Add-At $li $sym 0)
                $nm = New-Text $row.Tweak.Name 13 'Ink'; $nm.TextTrimming = 'CharacterEllipsis'; $nm.TextWrapping = 'NoWrap'
                [void](Add-At $li $nm 1)
                [void]$ui.LedgerList.Children.Add($li)
            }
        }
        if (-not $script:IsAdmin) { $ui.LedgerSub.Text = T 'Sin permisos de administrador' }
        $ui.BtnApply.IsEnabled = $script:IsAdmin -and $pend.Count -gt 0 -and -not $script:Busy
        $ui.BtnDiscard.IsEnabled = $pend.Count -gt 0 -and -not $script:Busy
    }
    # a retired tweak that was undone leaves the lists, the counters and the search
    function Remove-UndoneRetired {
        $gone = @($script:Rows.Values | Where-Object { $_.Tweak.Retired -and $_.Applied -eq $false })
        if (-not $gone.Count) { return }
        foreach ($row in $gone) {
            $ui.TweakList.Children.Remove($row.Card); $script:Rows.Remove($row.Tweak.Id)
            if ($script:Selected -eq $row) { $script:Selected = $null }
        }
        $ids = @($gone | ForEach-Object { $_.Tweak.Id }); $script:Tweaks = @($script:Tweaks | Where-Object { $ids -notcontains $_.Id }); $script:SearchIndex = $null
        foreach ($key in $script:TabParts.Keys) {
            $n = @($script:Tweaks | Where-Object { $key -eq 'all' -or $_.Cat -eq $key }).Count; $tb = $script:TabParts[$key]
            $tb.Content.Children[1].Text = "$n"; $tb.ToolTip = (T "$n ajustes")
        }
    }
    # Checking every tweak takes seconds (registry, services, tasks, installed apps), so it runs in the background:
    # the script runs itself with -StatusData in a runspace and the window only paints the result.
    function Update-Status {
        $ui.LedgerSub.Text = T 'Comprobando el estado...'
        if ($script:StatusRunning) { $script:StatusAgain = $true; return }   # one check at a time; a request meanwhile runs right after
        $script:StatusRunning = $true
        Start-Bg -Work { param($A) & $A.Script -StatusData } -ArgList @(@{ Script = $PSCommandPath }) -Done {
            param($r)
            $script:StatusRunning = $false
            Complete-Later   # every row has to be there
            $map = @{}
            foreach ($x in @($r)) {
                if (-not $x -or -not $x.Id) { continue }
                if ($x.Id -eq '__appx') { $script:AppxNames = @($x.Names) } else { $map[[string]$x.Id] = $x.Applied }
            }
            if ($map.Count) {
                foreach ($row in @($script:Rows.Values)) {
                    $row.Applied = if ($row.Tweak.Retired -and -not $map.ContainsKey([string]$row.Tweak.Id)) { $false } else { $map[[string]$row.Tweak.Id] }   # a retired one with nothing to undo is not in the check; $null is of another account
                    if ($null -eq $row.Applied) { $row.Switch.IsEnabled = $false }
                    else { $row.Switch.IsEnabled = -not $script:Busy; $row.Switch.IsChecked = [bool]$row.Applied }
                }
                Remove-UndoneRetired
                if (-not $script:StatusReady) { Restore-Pending }
            } else { Write-Log 'No se pudo comprobar el estado de los ajustes.' 'WARN' }
            Update-Pending
            Show-Detail $script:Selected
            if (-not $script:StatusReady) {
                $script:StatusReady = $true
                if ($script:CleanPending) { $script:CleanPending = $false; Invoke-CleanScan }
            }
            # the open page may depend on the state (e.g. History and its undo buttons): it is redrawn with its "onShow"
            $cp = if ($script:CurrentPage) { $Pages[$script:CurrentPage] }
            if ($cp -and $cp.OnShow -and $script:ModuleCache.ContainsKey($script:CurrentPage)) { try { & $cp.OnShow } catch {} }
            if ($script:StatusAgain) { $script:StatusAgain = $false; Update-Status }
        }
    }
    function Set-Busy([bool]$Busy) {
        $script:Busy = $Busy
        foreach ($b in $ui.BtnRec, $ui.BtnComp) { $b.IsEnabled = -not $Busy }
        foreach ($row in $script:Rows.Values) { $row.Switch.IsEnabled = (-not $Busy) -and ($null -ne $row.Applied) }
        $ui.ModuleHost.IsEnabled = -not $Busy
        $ui.ToolGrid.IsEnabled = -not $Busy
        $window.Cursor = if ($Busy) { [Windows.Input.Cursors]::Wait } else { $null }
        if ($Busy) { $ui.LedgerSub.Text = T 'Trabajando...'; $ui.BtnApply.IsEnabled = $false; $ui.BtnDiscard.IsEnabled = $false }
        else { Update-Pending }
        Update-Ui
    }

    # ---------- pages
    $script:ModuleCache = @{}
    function Select-NavKey([string]$Key) {
        if (-not $Pages.Contains($Key)) { return }
        # the navigation opens its section and highlights the page (the section, if it has one page only); then the requested page opens
        $navKey = if ($Pages[$Key].Nav) { $Key } else { $Pages[$Key].Parent }
        if ($navKey) { Open-NavSection $navKey; if ($script:NavKids -contains $Key) { $navKey = $Key } }
        $item = $null; foreach ($it in $ui.Nav.Items) { if ($it -is [Windows.Controls.Grid] -and $it.Tag -eq $navKey) { $item = $it } }
        $script:NavTarget = $Key
        try { if ($item -and $ui.Nav.SelectedItem -ne $item) { $ui.Nav.SelectedItem = $item } else { Show-Page $Key } } finally { $script:NavTarget = $null }
        if ($item) { $ui.Nav.ScrollIntoView($item) }
    }
    # a page that something outside the window asks for. 'memory' is the button of Home: it is left ready to press
    function Open-Asked([string]$Key) {
        if ($Key -ne 'memory') { Select-NavKey $Key; return }
        Select-NavKey 'home'
        [void]$window.Dispatcher.BeginInvoke([Action] { if ($script:HomeFree) { [void]$script:HomeFree.Focus() } }, [Windows.Threading.DispatcherPriority]::ApplicationIdle)
    }
    # right click on the taskbar button. Its tasks open OptiEleven.exe, which gives the page to this window or opens it (launcher\One.cs)
    function Get-JumpTasks([string]$Exe) {
        foreach ($t in @(@('memory', 'Liberar memoria', 'Libera RAM, borra archivos temporales y vacía la caché DNS. No cambia ningún ajuste.'), 'check', 'cleanup', 'fps')) {
            $id, $name, $desc = $t; if (-not $name) { if (-not $Pages.Contains($id)) { continue }; $name = $Pages[$id].Title; $desc = $Pages[$id].Desc }
            $j = [Windows.Shell.JumpTask]::new(); $j.Title = T $name; $j.Description = T $desc
            $j.ApplicationPath = $Exe; $j.Arguments = "-Page $id"; $j.IconResourcePath = $Exe; $j.WorkingDirectory = [Environment]::SystemDirectory
            $j
        }
    }
    function Set-JumpList([string]$Exe) {
        if (-not (Test-Path -LiteralPath $Exe)) { return }
        try { [Windows.Shell.JumpList]::new([Windows.Shell.JumpItem[]]@(Get-JumpTasks $Exe), $false, $false).Apply() } catch { Write-Log "Menú de la barra de tareas: $($_.Exception.Message)" 'WARN' }
    }
    function Show-Page([string]$Key) {
        $pg = $Pages[$Key]
        # a category with only one item opens that item directly
        if ($pg.Hub) { $vis = @($pg.Hub | Where-Object { $Pages[$_] -and -not ($Pages[$_].ProOnly -and -not $script:Pro) }); if ($vis.Count -eq 1) { Show-Page $vis[0]; return } }
        $script:CurrentPage = $Key
        # an installer that closes the panel (Restart Manager) opens it again here. Not after a crash, nor when Windows starts: 1, 2 and 8
        if ($script:One) { [void][GP.Shell]::RegisterApplicationRestart("-Page $Key", 11) }
        $script:PageSearch = $null   # Ctrl+F: a page with a search box sets it when it builds (kept below for its next visits)
        $ui.PageTitle.Text = (T $pg.Title); $ui.PageDesc.Text = (T $pg.Desc)
        $parent = if ($pg.Parent) { $Pages[$pg.Parent] }
        $ui.PageIcon.Content = if ($pg.Icon) { New-IconWell $pg.Icon 40 $(if ($pg.Color) { $pg.Color } elseif ($parent) { $parent.Color }) } else { $null }
        $multi = $parent -and @($parent.Hub | Where-Object { $Pages[$_] -and -not ($Pages[$_].ProOnly -and -not $script:Pro) }).Count -gt 1
        if ($multi) { $ui.Crumb.Text = "$(T $parent.Title)  ›"; $ui.Crumb.Tag = $pg.Parent; [Windows.Automation.AutomationProperties]::SetName($ui.BtnCrumb, (T $parent.Title)); $ui.BtnCrumb.Visibility = 'Visible' } else { $ui.BtnCrumb.Visibility = 'Collapsed' }
        $ui.PageDesc.Visibility = if ($pg.Desc) { 'Visible' } else { 'Collapsed' }
        Start-FadeIn $ui.PageTitle 0 4; Start-FadeIn $ui.PageDesc 30 4
        $isModule = [bool]$pg.Module -or [bool]$pg.Hub
        $isTweaks = [bool]$pg.Tab
        $ui.TweakPage.Visibility  = if ($isTweaks) { 'Visible' } else { 'Collapsed' }
        $ui.ToolsPage.Visibility  = if ($Key -eq 'tools') { 'Visible' } else { 'Collapsed' }
        $ui.LogPage.Visibility    = if ($Key -eq 'log') { 'Visible' } else { 'Collapsed' }
        $ui.ModulePage.Visibility = if ($isModule) { 'Visible' } else { 'Collapsed' }
        $ui.PresetBar.Visibility  = if ($isTweaks) { 'Visible' } else { 'Collapsed' }
        $ui.TabScroll.Visibility  = if ($Key -eq 'all') { 'Visible' } else { 'Collapsed' }
        $ui.Rail.Visibility       = if ($isTweaks) { 'Visible' } else { 'Collapsed' }
        if ($isTweaks) {
            Update-Tabs $Key
            foreach ($cat in $script:GroupHeads.Keys) {
                $script:GroupHeads[$cat][0].Visibility = if ($Key -eq 'all') { 'Visible' } else { 'Collapsed' }
            }
            foreach ($row in $script:Rows.Values) { $row.Card.Visibility = if ($Key -eq 'all' -or $row.Tweak.Cat -eq $Key) { 'Visible' } else { 'Collapsed' } }
            $ui.TweakPage.ScrollToTop()
            Start-Stagger @($ui.TweakList.Children) 12
            # nothing is selected automatically: the right pane explains what to do until you pick a tweak
            if ($script:Selected -and $script:Selected.Card.Visibility -ne 'Visible') { Select-Row $null }
        }
        if ($pg.Hub) {
            $ui.ModuleHost.Content = New-HubView $Key
            $ui.ModulePage.ScrollToTop(); Start-Stagger @($ui.ModuleHost.Content.Children) 10
        }
        elseif ($isModule) {
            if (-not $script:ModuleCache.ContainsKey($Key)) {
                if ($window.IsVisible) { $ui.ModuleHost.Content = (New-Loader (T "Cargando $(T $pg.Title)...")); Update-Ui }
                # these two pages are only of one account
                try { Import-PageTools $pg.Tool; $script:ModuleCache[$Key] = if ($script:OtherAccount -and $Key -in 'games', 'bigfiles') { New-Text $OtherAccountWhy 14 'Ink2' } else { & $pg.Module } }
                catch {
                    Write-Log "$($pg.Title): $($_.Exception.Message) (línea $($_.InvocationInfo.ScriptLineNumber))" 'ERROR'
                    $script:ModuleCache[$Key] = New-Text "No se pudo cargar este apartado: $($_.Exception.Message)" 14 'Red'
                }
            }
            $ui.ModuleHost.Content = $script:ModuleCache[$Key]
            $ui.ModulePage.ScrollToTop()
            if ($ui.ModuleHost.Content -is [Windows.Controls.Panel]) { Start-Stagger @($ui.ModuleHost.Content.Children) 10 } else { Start-FadeIn $ui.ModuleHost }
            if ($pg.OnShow -and -not ($script:OtherAccount -and $Key -eq 'bigfiles')) { try { & $pg.OnShow } catch { Write-Log "$($pg.Title): $($_.Exception.Message)" 'ERROR' } }   # "onShow" from tool.json
            # pages are built once and cached: remember the box they registered, and give it back on later visits
            if ($script:PageSearch) { $script:PageSearches[$Key] = $script:PageSearch } elseif ($script:PageSearches.ContainsKey($Key)) { $script:PageSearch = $script:PageSearches[$Key] }
        }
    }
    $script:PageSearches = @{}
    $ui.Nav.Add_SelectionChanged({
        if (-not $ui.Nav.SelectedItem) { return }   # the items of a section that closes
        $k = [string]$ui.Nav.SelectedItem.Tag
        if ($Pages[$k].Nav) { Open-NavSection $k }
        Update-NavColors
        Show-Page $(if ($script:NavTarget) { $script:NavTarget } else { $k })
    })
    # a click (or Enter) on the section already highlighted, where there is no SelectionChanged: back to its first page or, if it is there, it opens and closes
    $navAgain = {
        param($src, $e)
        if ($e.Key -and $e.Key -ne 'Return') { return }
        $c = [Windows.Controls.ItemsControl]::ContainerFromElement($ui.Nav, $e.OriginalSource)
        if (-not $c -or -not $ui.Nav.SelectedItem -or $c.Content -ne $ui.Nav.SelectedItem) { return }
        $k = [string]$ui.Nav.SelectedItem.Tag
        # not when it is already there, nor in a section with one page only (no path above the title)
        if ($script:CurrentPage -ne $k -and ($Pages[$script:CurrentPage].Parent -ne $k -or $ui.BtnCrumb.Visibility -eq 'Visible')) { Show-Page $k }
        elseif ($Pages[$k].Nav) { Open-NavSection $(if ($script:NavOpen -ne $k) { $k }) }
    }
    $ui.Nav.Add_PreviewMouseLeftButtonDown($navAgain); $ui.Nav.Add_PreviewKeyDown($navAgain)
    $ui.BtnCrumb.Add_Click({ if ($ui.Crumb.Tag) { Select-NavKey ([string]$ui.Crumb.Tag) } })
    function Select-Preset([string]$Code, [string]$Label) {
        $n = 0
        foreach ($row in $script:Rows.Values) {
            if ($null -ne $row.Applied -and $row.Tweak.Presets -contains $Code -and -not $row.Switch.IsChecked) { $row.Switch.IsChecked = $true; $n++ }
        }
        if (-not ($script:CurrentPage -and $Pages[$script:CurrentPage].Tab)) { Select-NavKey 'all' }
        Update-Pending
        Write-Log "Preset ${Label}: $n ajuste(s) nuevos en la hoja de cambios."
    }
    $ui.BtnRec.Add_Click({ Select-Preset 'R' 'Recomendado' })
    $ui.BtnComp.Add_Click({ Select-Preset 'A' 'Avanzado' })
    $ui.BtnDiscard.Add_Click({ foreach ($row in $script:Rows.Values) { if ($null -ne $row.Applied) { $row.Switch.IsChecked = $row.Applied } }; Update-Pending })

    # applies and reverts in the background; $Change: @{ Apply = ids; Revert = ids }
    function Start-TweakChanges([hashtable]$Change) {
        if (-not (Confirm-Admin)) { return }
        Start-PanelJob 'Invoke-TweakChanges' $Change -Title 'Aplicando los cambios' -Done {
            param($r)
            Update-Status
            if (-not $r -or $r.Fails) { [void][Windows.MessageBox]::Show($window, (T 'Algunos ajustes no se pudieron cambiar. El registro de actividad explica por qué.'), 'OptiEleven', 'OK', 'Warning') }
            if ($r.Reboot) { [void][Windows.MessageBox]::Show($window, (T 'Algunos cambios necesitan reiniciar el equipo.'), 'OptiEleven', 'OK', 'Information') }
        }
    }
    $ui.BtnApply.Add_Click({
        $pend = Get-Pending
        if (-not $pend) { return }
        if (-not (Confirm-Admin)) { return }
        $toApply = @($pend | Where-Object { $_.Switch.IsChecked } | ForEach-Object { $_.Tweak })
        $toRevert = @($pend | Where-Object { -not $_.Switch.IsChecked } | ForEach-Object { $_.Tweak })
        $msg = "Se van a aplicar $($toApply.Count) ajuste(s) y revertir $($toRevert.Count)."
        $irr = @($toApply | Where-Object Irreversible)
        if ($irr) { $msg += "`n`nSin vuelta atrás desde el panel: " + (($irr | ForEach-Object { T $_.Name }) -join ', ') + '.' }
        $msg += "`n`n¿Crear antes un punto de restauración? (recomendado)"
        $ans = [Windows.MessageBox]::Show($window, (T $msg), 'OptiEleven', 'YesNoCancel', 'Question')
        if ($ans -eq 'Cancel') { return }
        $script:ToChange = @{ Apply = @($toApply | ForEach-Object { $_.Id }); Revert = @($toRevert | ForEach-Object { $_.Id }) }
        if ($ans -ne 'Yes') { Start-TweakChanges $script:ToChange; return }
        Start-PanelJob 'New-RestorePoint' -Title 'Creando el punto de restauración' -Done {
            param($ok)
            # the user asked for a safety net: if it couldn't be made, ask again instead of going on without it
            if ($ok -ne $true -and [Windows.MessageBox]::Show($window, (T 'No se pudo crear el punto de restauración. ¿Aplicar los cambios igualmente?'), 'OptiEleven', 'YesNo', 'Warning') -ne 'Yes') { return }
            Start-TweakChanges $script:ToChange
        }
    })

    # ---------- Pro view
    # Activity shows under System only with technical details on
    function Update-ProNav {
        if ($script:NavOpen) { $sel = if ($ui.Nav.SelectedItem) { [string]$ui.Nav.SelectedItem.Tag }; Open-NavSection $script:NavOpen; if ($sel -and -not $ui.Nav.SelectedItem -and $Pages[$sel] -and ($sel -ne 'log' -or $script:Pro)) { Select-NavKey $sel; return } }
        if ($script:CurrentPage -and $Pages[$script:CurrentPage].Hub) { Show-Page $script:CurrentPage }
    }
    function Set-ProView([bool]$On) {
        $script:Pro = $On; $script:SearchIndex = $null
        try { Set-Content -LiteralPath $script:ProFile -Value $(if ($On) { 'on' } else { 'off' }) } catch {}
        $vis = if ($On) { 'Visible' } else { 'Collapsed' }
        foreach ($el in $script:ProOnly) { $el.Visibility = $vis }
        $ui.LedgerStats.Visibility = $vis
        Update-ProNav
        Set-IconBrush $ui.ProIcon.Content $(if ($On) { 'Accent' } else { 'Ink2' })
        if ($ui.ProSwitch.IsChecked -ne $On) { $ui.ProSwitch.IsChecked = $On }
        # the sections are rebuilt with or without details
        $script:ModuleCache = @{}
        if (-not $On -and $script:CurrentPage -eq 'log') { Select-NavKey 'c-system'; return }
        if ($script:CurrentPage) { Show-Page $script:CurrentPage }
        Show-Detail $script:Selected
    }
    $ui.ProIcon.Content = (New-Icon 'brackets-curly' 18 'Ink2')
    $ui.ProSwitch.Add_Click({ Set-ProView ([bool]$ui.ProSwitch.IsChecked) })
    $ui.ProRow.Add_MouseLeftButtonUp({ param($src, $e) if ($e.OriginalSource -isnot [Windows.Controls.Primitives.ToggleButton] -and -not ($e.OriginalSource -is [Windows.FrameworkElement] -and $e.OriginalSource.TemplatedParent -is [Windows.Controls.Primitives.ToggleButton])) { Set-ProView (-not $script:Pro) } })
    $ui.ProSwitch.IsChecked = $script:Pro
    $vis0 = if ($script:Pro) { 'Visible' } else { 'Collapsed' }
    foreach ($el in $script:ProOnly) { $el.Visibility = $vis0 }
    $ui.LedgerStats.Visibility = $vis0
    if ($script:Pro) { Set-IconBrush $ui.ProIcon.Content 'Accent' }

    # ---------- startup
    $ui.BtnApply.IsEnabled = $false; $ui.BtnDiscard.IsEnabled = $false
    Update-Pending
    Open-Asked $Page
    if (-not $script:CurrentPage) { Select-NavKey 'home' }   # an unknown page; 'all' is a page without a place in the menu

    $window.Add_ContentRendered({
        Show-Front   # a task opens it, not the click, so Windows may leave it behind the window that was in front
        $timer.Start(); & $updateStats
        # in the background: the copy that opens without asking (Admin.ps1), the shortcut of the Start menu, once per user, and then the icon (Desktop.ps1)
        if ($script:UpdateReady) {
            Start-Bg -Work {
                param($App)
                foreach ($f in 'Update.ps1', 'Desktop.ps1', 'Admin.ps1') { . ([scriptblock]::Create(([IO.File]::ReadAllText((Join-Path $App $f), [Text.Encoding]::UTF8) -replace '(?m)^#Requires.*$', ''))) }
                $r = @{ App = $App; Error = '' }
                try { $r.App = Invoke-OEOnePermission $App } catch { $r.Error = $_.Exception.Message }
                Sync-OEInstalledVersion $r.App; $r.Menu = Set-OEStartMenu $r.App
                try { if ((Test-OEOwnDesktop) -and -not (Test-OEMutex $r.App 'tray')) { Start-OETray $r.App } } catch {}
                $r
            } -ArgList @($PSScriptRoot) -Done {
                param($r) $r = @($r)[-1]
                if ($r.Error) { Write-Log ((T 'Windows seguirá pidiendo permiso cada vez que abras OptiEleven: {0}') -f $r.Error) 'WARN' }
                elseif ($r.App -ne $PSScriptRoot) { Write-Log 'Listo: la próxima vez OptiEleven se abre sin pedir permiso de administrador.' }
                Set-JumpList (Join-Path $r.App 'OptiEleven.exe')
                if ("$($r.Menu)" -like 'error:*') { Write-Log "No se pudo crear el acceso directo del menú Inicio:$("$($r.Menu)".Substring(6))" 'WARN' }
            }
        }
        # opened again (the icon next to the clock, the Start menu), or "Exit OptiEleven" in the menu of the icon: launcher\One.cs
        if ($script:One) {
            $script:PageTimer = [Windows.Threading.DispatcherTimer]::new(); $script:PageTimer.Interval = [TimeSpan]::FromMilliseconds(250)
            $script:PageTimer.Add_Tick({
                $pg = $script:One::Asked(); if ($null -eq $pg) { return }
                Complete-Later
                if ($pg -eq 'exit') {
                    if ($script:PanelJobNow -or ($script:BoostFile -and (Test-Path $script:BoostFile))) { Show-Front }   # it has something to say before closing
                    $window.Close(); return
                }
                Show-Front
                if ($pg -and $pg -ne 'home' -and -not $script:Busy) { Open-Asked $pg }
            })
            $script:PageTimer.Start()
        }
        Update-Status   # background; StatusReady and the pending cleanup scan are set when it finishes
        Write-Log ("Panel listo. {0} ajustes. Copias de seguridad en {1}" -f $Tweaks.Count, $script:Root)
        if (-not $script:IsAdmin) { Write-Log 'Sin permisos de administrador: solo se muestra el estado.' 'WARN' }
    })
    # a new version that is ready goes in now, before the window (Update.ps1)
    if ($script:UpdateJob) {
        try {
            $new = Wait-OEUpdateJob $script:UpdateJob $PSScriptRoot { param($v) if ($script:Splash) { $script:Splash::Say((T 'Actualizando a {0}...') -f $v) } }
            if ($new) {
                if ($script:Splash) { $script:Splash::Say((T 'Actualizando a {0}...') -f $new) }
                Start-OEHelper 'swap' $PSScriptRoot $Page $PID
                $script:Telemetry.Stop = $true; Close-OEPanelMutex
                return
            }
        }
        catch { $script:UpdateError = $_.Exception.Message }
    }
    [void]$window.ShowDialog()
    $script:Telemetry.Stop = $true
    if ($script:PageTimer) { $script:PageTimer.Stop() }
    if ($script:One) { $script:One::Leave() }
    if ($script:ExitAll -and $script:UpdateReady) { [void](Stop-OETray $PSScriptRoot) }
    if ($script:OEPanelMutex) { Close-OEPanelMutex }
    # language change: reopens on the same section (if closing was cancelled, the window stays open and this is never reached)
    if ($script:Relaunch) { Start-Panel $script:Relaunch }
    elseif ($script:UpdateRestart) {
        # "Restart" on the update notice: the helper waits for this process, swaps the folders and opens the new version
        try { Start-OEHelper 'swap' $PSScriptRoot $script:UpdateRestart $PID } catch { Start-Panel $script:UpdateRestart }
    }
}
catch {
    if ($script:OEPanelMutex) { Close-OEPanelMutex }
    if ($script:Splash) { $script:Splash::Close() }
    $script:LogBox = $null
    Write-Log "Error al iniciar el panel: $($_.Exception.Message) | $($_.InvocationInfo.ScriptLineNumber): $($_.InvocationInfo.Line.Trim()) | $($_.ScriptStackTrace -replace "`r?`n", ' <- ')" 'ERROR'
    [void][System.Windows.MessageBox]::Show(((T 'OptiEleven no ha podido abrirse: {0}') -f $_.Exception.Message) + "`n`n" + ((T 'Los detalles están en {0}. Abre un reporte en github.com/bila4l4/OptiEleven/issues y pega las últimas líneas de ese archivo.') -f $script:LogFile), 'OptiEleven', 'OK', 'Error')
}

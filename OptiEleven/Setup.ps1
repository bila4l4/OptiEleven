#Requires -Version 5.1
# What OptiEleven-Setup.exe does (launcher\Setup.cs runs it from the release it carries, after Update.ps1, Desktop.ps1 and Admin.ps1; it also
# needs GP.Link of the native DLL). With the permission of the user it goes to Program Files, from files that only administrators can write; what is
# of the user (shortcuts, the entry in Settings) is done without it. If they say no, and there is nothing in Program Files, it goes to their own folder.
# Run as a script it takes OptiEleven out: OptiEleven.exe -Uninstall opens a copy of it, as administrator, and ends.
param(
    [int]$OERemove = 0,   # the process to wait for. 0 when dot-sourced
    [switch]$OEQuiet
)

$script:OEUninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\OptiEleven'

function Test-OEInUse([string]$App) { (Test-OEMutex $App 'panel') -or (Test-OEMutex $App 'helper') }

# ---------- in Program Files

# Is this version, or a newer one, already there with all its files? Then there is nothing to ask the user for
function Test-OEReady([string]$From, [string]$App = (Get-OEInstalledApp)) {
    $there = Get-OEVersionAt $App; $list = Join-Path $App 'files.txt'
    if (-not $there -or -not (Test-Path -LiteralPath $list) -or (Test-OENewer (Get-OEVersionAt $From) $there)) { return $false }
    -not @([IO.File]::ReadAllLines($list, [Text.Encoding]::UTF8) | Where-Object { $_ -and -not (Test-Path -LiteralPath (Join-Path $App $_)) })
}

# Closes the windows of OptiEleven, of any copy, as their X does: only one is open at a time, and the old one would come to the front instead of the
# new one. A window with something to say first (a change halfway, a Boost to restore) stays until the user answers. $false if one is still open
function Close-OEPanels([int]$WaitSec = 30, [string]$Name = 'OptiEleven') {
    $s = (Get-Process -Id $PID).SessionId
    $run = @(Get-Process -Name $Name -ErrorAction SilentlyContinue | Where-Object { $_.SessionId -eq $s -and $_.MainWindowHandle -ne 0 })
    foreach ($q in $run) { [void]$q.CloseMainWindow() }
    $end = (Get-Date).AddSeconds($WaitSec)
    while (($left = @($run | Where-Object { Test-OERunning $_.Id })) -and (Get-Date) -lt $end) { Start-Sleep -Milliseconds 200 }
    -not $left
}

# As administrator: the unpacked release $From, which only administrators can write, goes in, and the task that opens it without asking.
# Returns the same as Install-OEProtected
function Install-OEForAll([string]$From, [string]$App = (Get-OEInstalledApp)) {
    if (-not (Test-OENewer (Get-OEVersionAt $App) (Get-OEVersionAt $From)) -and -not (Close-OEPanels)) { return 'open' }
    $r = Install-OEProtected $From $App
    # with the password of another account the task would be of that account: Windows asks every time, as always
    if ($r -eq 'installed' -and (Test-OEOwnDesktop)) { try { Sync-OETask $App } catch { Write-OELog "no task: $($_.Exception.Message)" } }
    $r
}

# For the user at the screen, and it needs no administrator: their shortcuts, the entry in Settings, and the copy they had in their own folder goes
function Complete-OEInstall([string]$App = (Get-OEInstalledApp)) {
    Move-OELinks (Get-OEUserCopy) $App
    Remove-OEUserCopy $App
    Register-OEInstalled $App
    [void](Set-OEStartMenu $App)
}

# ---------- in the folder of the user

# Puts the unpacked release $From in $AppDir; a copy already there is replaced as an automatic update does, with the user's files kept.
# Returns 'installed', 'newer' (the copy there is newer: it stays) or 'open' (OptiEleven has to be closed first). Throws if it can't.
function Install-OECopy([string]$From, [string]$AppDir, [int]$Retries = 8) {
    $p = Get-OEPaths $AppDir
    [void][IO.Directory]::CreateDirectory($p.Parent)
    if (-not (Test-Path -LiteralPath $p.App)) {
        if (-not (Rename-OEDir $From $p.App $Retries)) { throw "can't write in $($p.Parent)" }
        $v = Join-Path $p.App 'version.txt'
        if (Test-Path -LiteralPath $v) { [IO.File]::Copy($v, (Join-Path $p.Parent 'version.txt'), $true) }   # run.ps1 reads it there
        return 'installed'
    }
    $new = Get-OEVersionAt $From
    if ((Test-Path -LiteralPath (Join-Path $p.App 'OptiEleven.exe')) -and (Test-OENewer (Get-OEVersionAt $p.App) $new)) { return 'newer' }
    if (Test-OEInUse $p.App) { return 'open' }
    $why = Get-OEFolderProblem $p.App
    if ($why) { throw "$($p.App): $why" }   # someone else could change what runs from there
    if (-not (Remove-OEOwnDir $p.Next)) { throw "can't replace $($p.Next)" }
    if (-not (Rename-OEDir $From $p.Next $Retries)) { throw "can't write in $($p.Parent)" }
    if ($new -and (Test-OEUpdatable $p.App).Ok) {
        $r = Invoke-OESwap $p.App $Retries -Any
        if ($r -eq 'swapped') { return 'installed' }
        if ($r -in 'locked', 'busy') { [void](Rename-OEDir $p.Next $From 0); return 'open' }
        throw "the new version could not go in ($r)"
    }
    # 2.3.0 and older don't say which files are theirs, and a damaged copy can't: the whole folder is replaced, as run.ps1 does
    [void](Stop-OETray $p.App)
    $old = "$($p.App).old-$((Get-Date).ToString('yyyyMMddHHmmss'))"
    if (-not (Rename-OEDir $p.App $old $Retries)) { [void](Rename-OEDir $p.Next $From 0); return 'open' }
    if (-not (Rename-OEDir $p.Next $p.App $Retries)) { [void](Rename-OEDir $old $p.App $Retries); throw "can't write in $($p.Parent)" }
    Sync-OERootVersion $p
    [void](Remove-OEOwnDir $old)
    'installed'
}

# The entry in Settings > Apps, with a copy of the setup program that takes OptiEleven out
function Register-OEUninstall([string]$AppDir, [string]$Setup, [string]$Key = $script:OEUninstallKey) {
    $p = Get-OEPaths $AppDir
    $exe = Join-Path $p.Parent 'Uninstall.exe'
    if ($Setup -ne $exe) { [IO.File]::Copy($Setup, $exe, $true); Unblock-File -LiteralPath $exe }
    Register-OEInstalled $p.App $exe $Key
}

# Takes OptiEleven out: its files, its settings, the shortcuts that open this copy and the entry in Settings. What it changed in Windows
# stays, and so does the list to undo it (ProgramData\OptiEleven.secure, only for administrators): a new install finds it.
# A file the user put in the app folder stays there. Returns 'removed' or 'open'.
function Uninstall-OECopy([string]$AppDir, [string]$Key = $script:OEUninstallKey, [string[]]$Links = @('Programs', 'Startup', 'DesktopDirectory' | ForEach-Object { [Environment]::GetFolderPath($_) })) {
    $p = Get-OEPaths $AppDir
    if ((Split-Path $p.Parent -Leaf) -ne 'OptiEleven' -or (Split-Path $p.App -Leaf) -ne 'app') { throw "not an installed copy: $($p.App)" }
    if ((Test-OEInUse $p.App) -or -not (Stop-OETray $p.App)) { return 'open' }
    foreach ($l in @($Links | Where-Object { $_ -and (Test-Path -LiteralPath $_) } | ForEach-Object { Get-ChildItem -LiteralPath $_ -Filter '*.lnk' -Recurse -File -ErrorAction SilentlyContinue })) {
        $t = try { [GP.Link]::Target($l.FullName) } catch { '' }
        if ("$t".StartsWith("$($p.App)\", [StringComparison]::OrdinalIgnoreCase)) { [IO.File]::Delete($l.FullName) }
    }
    $list = Join-Path $p.App 'files.txt'
    if (Test-Path -LiteralPath $list) {
        foreach ($rel in @([IO.File]::ReadAllLines($list, [Text.Encoding]::UTF8)) + '.update-trial', '.update-skip', '.update-helper', 'version.txt', 'files.txt') {
            if (-not $rel -or $rel -match '(^|[\\/])\.\.([\\/]|$)|:|^[\\/]') { continue }   # only inside the folder
            $f = Join-Path $p.App $rel
            if ([IO.File]::Exists($f)) { [IO.File]::SetAttributes($f, 'Normal'); [IO.File]::Delete($f) }
        }
        foreach ($d in @(Get-ChildItem -LiteralPath $p.App -Recurse -Directory -Force | Sort-Object { $_.FullName.Length } -Descending | ForEach-Object FullName) + $p.App) {
            if (-not @([IO.Directory]::EnumerateFileSystemEntries($d))) { [IO.Directory]::Delete($d) }
        }
    }
    # the rest of %LOCALAPPDATA%\OptiEleven is settings, notes and spare copies. A link is deleted as a link, not what it points to
    foreach ($i in @(Get-ChildItem -LiteralPath $p.Parent -Force | Where-Object { $_.FullName -ne $p.App })) {
        try { if ($i.PSIsContainer) { [IO.Directory]::Delete($i.FullName, -not $i.LinkType) } else { [IO.File]::Delete($i.FullName) } } catch { Write-Warning $_.Exception.Message }
    }
    if ((Test-Path -LiteralPath $p.Parent) -and -not @([IO.Directory]::EnumerateFileSystemEntries($p.Parent))) { [IO.Directory]::Delete($p.Parent) }
    foreach ($k in (Get-OEAppPathKey $Key), $Key) { if (Test-Path -LiteralPath $k) { Remove-Item -LiteralPath $k -Recurse -Force } }
    'removed'
}

# Everything: the copy in Program Files, the tasks that open it and what this user has in %LOCALAPPDATA%\OptiEleven
function Uninstall-OEAll([string]$AppDir = (Get-OEInstalledApp), [string]$Key = $script:OEUninstallKey) {
    $old = Get-OEUserCopy
    foreach ($a in $AppDir, $old) { if ((Test-OEInUse $a) -or -not (Stop-OETray $a)) { return 'open' } }
    Unregister-OETask -All
    if (Test-Path -LiteralPath (Split-Path $old)) { [void](Uninstall-OECopy $old $Key) }
    Uninstall-OECopy $AppDir $Key
}

if ($OERemove) {
    $ErrorActionPreference = 'Stop'
    Add-Type -AssemblyName System.Windows.Forms
    # the words of the app, which OptiEleven.exe leaves beside this copy
    $words = @{}
    try { Add-Type -AssemblyName System.Web.Extensions; $js = New-Object Web.Script.Serialization.JavaScriptSerializer; $js.MaxJsonLength = 16MB; $words = $js.DeserializeObject([IO.File]::ReadAllText((Join-Path $PSScriptRoot 'words.json'), [Text.Encoding]::UTF8))['strings'] } catch {}
    $say = { param($Text, $Buttons = 'OK', $Icon = 'Information', $More = '') [Windows.Forms.MessageBox]::Show($(if ($words[$Text]) { $words[$Text] } else { $Text }) + $More, 'OptiEleven', $Buttons, $Icon) }
    $code = 1
    try {
        foreach ($f in 'Update.ps1', 'Desktop.ps1', 'Admin.ps1') { . (Join-Path $PSScriptRoot $f) }
        [void][Reflection.Assembly]::Load([IO.File]::ReadAllBytes((Join-Path $PSScriptRoot 'OptiEleven.Native.dll')))
        for ($i = 0; $i -lt 100 -and (Test-OERunning $OERemove); $i++) { Start-Sleep -Milliseconds 100 }
        do { $r = Uninstall-OEAll } while ($r -eq 'open' -and -not $OEQuiet -and (& $say 'OptiEleven está abierto. Ciérralo y pulsa Reintentar.' 'RetryCancel' 'Warning') -eq 'Retry')
        if ($r -eq 'removed') { $code = 0; if (-not $OEQuiet) { [void](& $say 'OptiEleven ya no está en este PC') } }
    }
    catch { if (-not $OEQuiet) { [void](& $say 'No se pudo quitar' 'OK' 'Error' "`n`n$($_.Exception.Message)") } }
    if (Test-Path -LiteralPath $PSScriptRoot) { Remove-Item -LiteralPath $PSScriptRoot -Recurse -Force -ErrorAction SilentlyContinue }   # this copy, if it could not be done
    exit $code
}

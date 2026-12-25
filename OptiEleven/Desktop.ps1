# OptiEleven outside its window: the shortcut in the Start menu and the icon next to the clock. Only functions, and the paths they write to are parameters (the tests use others).

$script:OEDesktopData = Join-Path $env:LOCALAPPDATA 'OptiEleven'

# Opened as administrator with the password of another account, this process belongs to that account: its Start menu is not
# the one of the person at the screen, so nothing is written there.
function Test-OEOwnDesktop {
    $me = [Security.Principal.WindowsIdentity]::GetCurrent().Name; $s = (Get-Process -Id $PID).SessionId
    try { $own = @(Get-Process -Name explorer -IncludeUserName -ErrorAction Stop | Where-Object { $_.SessionId -eq $s -and $_.UserName } | ForEach-Object { $_.UserName }) }
    catch { return $true }   # without administrator rights Windows doesn't say it, and the process is the user's own
    -not $own -or $own -contains $me
}

# Puts OptiEleven in the Start menu (and so in Windows search) the first time it opens, however it got here: the PowerShell line, a
# zip or an automatic update. Once per user: a note is kept, so a shortcut the user deleted does not come back. The updates rename the
# folder and put the new one in its place, so the path stays good; if the app was moved, the shortcut follows it.
# Returns 'none' (nothing to do), 'created', 'updated', or 'error: ...'.
function Set-OEStartMenu([string]$AppDir, [string]$Programs = [Environment]::GetFolderPath('Programs'), [string]$Data = $script:OEDesktopData) {
    try {
        $exe = Join-Path $AppDir 'OptiEleven.exe'
        if (-not (Test-Path -LiteralPath $exe) -or -not $Programs) { return 'none' }   # a git checkout has no exe
        if (-not (Test-OEOwnDesktop)) { return 'none' }
        $note = Join-Path $Data 'startmenu.txt'
        $lnk = @(Get-ChildItem -LiteralPath $Programs -Filter 'OptiEleven.lnk' -Recurse -File -ErrorAction SilentlyContinue)[0]   # the user may have moved it to a folder
        if ($lnk) {
            $t = [GP.Link]::Target($lnk.FullName)
            # it works: this copy or another one of the user's. Without the identity of the window it would have a second button in the taskbar
            if ($t -and (Test-Path -LiteralPath $t) -and ($t -ne $exe -or [GP.Link]::AppId($lnk.FullName) -eq 'OptiEleven.Panel')) { return 'none' }
            $file = $lnk.FullName; $did = 'updated'
        }
        elseif (Test-Path -LiteralPath $note) { return 'none' }
        else { $file = Join-Path $Programs 'OptiEleven.lnk'; $did = 'created' }
        [void][IO.Directory]::CreateDirectory($Programs); [void][IO.Directory]::CreateDirectory($Data)
        [IO.File]::WriteAllText($note, $exe)   # first the note: if it can't be kept, the shortcut would come back every time
        [GP.Link]::Save($file, $exe, 'OptiEleven', 'OptiEleven.Panel')
        $did
    }
    catch { "error: $($_.Exception.Message)" }
}

# OptiEleven-Setup.exe leaves an entry in Settings > Apps; this keeps its version right after an automatic update
function Sync-OEInstalledVersion([string]$AppDir, [string]$Key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\OptiEleven') {
    try {
        $e = Get-ItemProperty -LiteralPath $Key -ErrorAction Stop
        $v = [IO.File]::ReadAllText((Join-Path $AppDir 'version.txt')).Trim().TrimStart('v')
        if ($e.InstallLocation -eq $AppDir -and $e.DisplayVersion -ne $v) { Set-ItemProperty -LiteralPath $Key -Name DisplayVersion -Value $v }
    }
    catch {}   # not installed with it, or a copy with no version
}

# ---------- the icon next to the clock (OptiEleven-Tray.exe). Stop-OETray is in Update.ps1: the update helper needs it too.
# Through Explorer, so it runs without the administrator rights of the panel. It always comes with the panel.
function Start-OETray([string]$AppDir) {
    $exe = Join-Path $AppDir 'OptiEleven-Tray.exe'
    if (Test-Path -LiteralPath $exe) { Start-Process -FilePath (Join-Path $env:windir 'explorer.exe') -ArgumentList "`"$exe`"" }
}

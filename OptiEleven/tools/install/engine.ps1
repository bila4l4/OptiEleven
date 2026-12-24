# "Install apps" engine: installs and updates apps with winget and reads its exit codes.
# No window code and no core functions: tool.ps1 runs this file's text in the background (Start-Bg), like uninstall\engine.ps1.
# winget exit codes: https://github.com/microsoft/winget-cli/blob/master/doc/windows/package-manager/winget/returnCodes.md
# assets\installer.cs has a copy of this table (Kind and Why): keep both the same. ('oldwinget', 'account' and 'slow' are not in installer.cs yet: that
# file changes the precompiled stub and its hash, so it waits for a test on a real Windows 10/11 VM.)

# Kind: ok | already | reboot | retry (the installer refuses an elevated winget) | fail. Reason: a key tool.ps1 shows as text, or the code in hex.
function Get-WingetResult([int]$Code) {
    if ($Code -eq 0) { return @{ Kind = 'ok' } }
    if ($Code -in -1978335135, -1978334963, -1978335189) { return @{ Kind = 'already' } }
    if ($Code -in -1978334967, -1978334965) { return @{ Kind = 'reboot' } }
    $hex = '0x{0:X8}' -f $Code
    if ($Code -in -1978335146, -1978335107) { return @{ Kind = 'retry'; Reason = $hex } }
    $why = @{ '-1978334975' = 'inuse'; '-1978334973' = 'inuse'; '-1978334959' = 'inuse'; '-1978334974' = 'busy'; '-1978334971' = 'disk'
              '-1978334969' = 'network'; '-1978335224' = 'network'; '-1978335212' = 'notfound'; '-1978335216' = 'noinstaller'
              '-1978334961' = 'policy'; '-1978335174' = 'policy'; '-1978335215' = 'hash'
              '-1978335217' = 'oldwinget'   # 0x8A15000F: a winget older than 1.4 doesn't know --disable-interactivity
              # not from winget but from the task of Invoke-WingetLimited: it never started (administrator of another account), or it was still going after 30 minutes
              '267011' = 'account'; '267009' = 'slow' }["$Code"]
    @{ Kind = 'fail'; Reason = $(if ($why) { $why } else { $hex }) }
}

# a winget package id from the catalog: letters, digits and . + - only (anything else never reaches winget)
function Test-WingetId([string]$Id) { $Id -cmatch '\A[A-Za-z0-9.+-]+\z' }

# winget's arguments go as an array, never through Invoke-Expression; a missing exit code (winget didn't run) is -1, never 0
function Invoke-Winget([string[]]$WingetArgs) { $global:LASTEXITCODE = $null; & winget @WingetArgs *> $null; if ($null -eq $LASTEXITCODE) { -1 } else { $LASTEXITCODE } }

# the install arguments for one app; the id is checked first (see Test-WingetId)
function Get-WingetInstallArgs([string]$Id) {
    @('install', '--id', $Id, '-e', '--silent', '--source', 'winget', '--accept-package-agreements', '--accept-source-agreements', '--disable-interactivity')
}

# runs winget through a task WITHOUT administrator rights (same pattern as Start-ProgramUninstaller in uninstall\engine.ps1)
function Invoke-WingetLimited([string[]]$WingetArgs) {
    $name = 'OptiEleven-Winget-' + [guid]::NewGuid().ToString('N')
    # each argument as a single-quoted PowerShell string ('' inside), then encoded: no quoting rules of the command line apply
    # EscapeSingleQuotedStringContent also doubles the curly quotes (U+2018 to U+201B), which PowerShell reads as ' too
    $line = 'winget ' + (@($WingetArgs | ForEach-Object { "'" + [Management.Automation.Language.CodeGeneration]::EscapeSingleQuotedStringContent([string]$_) + "'" }) -join ' ')
    $enc = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes("$line *> `$null; exit `$LASTEXITCODE"))
    $act = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -WindowStyle Hidden -EncodedCommand $enc"
    $pr = New-ScheduledTaskPrincipal -UserId ([Security.Principal.WindowsIdentity]::GetCurrent().Name) -LogonType Interactive -RunLevel Limited
    Register-ScheduledTask -TaskName $name -Action $act -Principal $pr -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries) -Force -ErrorAction Stop | Out-Null
    try {
        # Stop: a task that somebody deleted must not count as 0, which means installed
        Start-ScheduledTask -TaskName $name -ErrorAction Stop
        $t0 = [DateTime]::Now
        # 0x41301 = running, 0x41303 = not run yet: keep waiting, up to 30 minutes (the second one only a minute, in case the task never starts)
        do {
            Start-Sleep -Milliseconds 700
            $t = Get-ScheduledTask -TaskName $name -ErrorAction Stop
            $res = [uint32]($t | Get-ScheduledTaskInfo -ErrorAction Stop).LastTaskResult
            $run = [string]$t.State -in 'Running', 'Queued' -or $res -eq 0x41301
            $sec = ([DateTime]::Now - $t0).TotalSeconds
        } while (($run -and $sec -lt 1800) -or ($res -eq 0x41303 -and $sec -lt 60))
        if ($run) { Stop-ScheduledTask -TaskName $name -ErrorAction SilentlyContinue; $res = 0x41301 }   # too long: it counts as a failure
        [BitConverter]::ToInt32([BitConverter]::GetBytes($res), 0)   # winget's codes are negative Int32
    }
    finally { Unregister-ScheduledTask -TaskName $name -Confirm:$false -ErrorAction SilentlyContinue }
}

# one row per app: @{ Id; Kind; Reason; Code }. $P.State[id] = wait/installing/retry/ok/already/reboot, or the Reason when it fails.
function Install-WingetApps($Apps, [bool]$Elevated, $P) {
    if (-not (Get-Command winget -ErrorAction SilentlyContinue)) { return }   # no rows: tool.ps1 says winget isn't available
    foreach ($a in $Apps) { $P.State[$a.Id] = 'wait' }
    foreach ($a in $Apps) {
        $P.State[$a.Id] = 'installing'
        if (-not (Test-WingetId $a.Id)) { $P.State[$a.Id] = 'notfound'; @{ Id = $a.Id; Kind = 'fail'; Reason = 'notfound'; Code = -1 }; continue }
        # only the winget source: msstore can fail (blocked by policy, no network) and then an installed app would be installed again
        $code = Invoke-Winget @('list', '--id', $a.Id, '-e', '--source', 'winget', '--accept-source-agreements', '--disable-interactivity')
        if ($code -eq 0) { $r = @{ Kind = 'already' } }
        elseif ($code -eq -1978335217) { $r = Get-WingetResult $code }   # too old for these options: installing would fail the same way
        else {
            $cmd = Get-WingetInstallArgs $a.Id
            $code = Invoke-Winget $cmd; $r = Get-WingetResult $code
            if ($r.Kind -eq 'retry' -and $Elevated) {
                $P.State[$a.Id] = 'retry'
                try { $code = Invoke-WingetLimited $cmd; $r = Get-WingetResult $code } catch { }   # no task (blocked by policy): this app keeps its first code
            }
            if ($r.Kind -eq 'retry') { $r.Kind = 'fail' }
        }
        $P.State[$a.Id] = $(if ($r.Kind -eq 'fail') { $r.Reason } else { $r.Kind })
        @{ Id = $a.Id; Kind = $r.Kind; Reason = $r.Reason; Code = $code }
    }
}

# one winget upgrade --all; apps installed for the user fail from an elevated winget, so they get one more pass without admin,
# only for user-scope apps (machine apps would ask for UAC)
function Update-WingetAll([bool]$Elevated, $P) {
    if (-not (Get-Command winget -ErrorAction SilentlyContinue)) { return }   # no result: tool.ps1 says winget isn't available
    $cmd = @('upgrade', '--all', '--source', 'winget', '--accept-package-agreements', '--accept-source-agreements', '--disable-interactivity')
    $code = Invoke-Winget $cmd
    if ($Elevated -and $code -in -1978335188, -1978335146, -1978335107) {
        $P.State['all'] = 'retry'
        $code2 = $null; try { $code2 = Invoke-WingetLimited ($cmd + @('--scope', 'user')) } catch { }
        # -1978335188 = some upgrades failed: if the pass without admin finished them all, it is a success; otherwise the first code stays
        if ($code -eq -1978335188 -and $code2 -in 0, -1978335189) { $code = 0 }
    }
    $r = Get-WingetResult $code; if ($r.Kind -eq 'retry') { $r.Kind = 'fail' }
    @{ Kind = $r.Kind; Reason = $r.Reason; Code = $code }
}

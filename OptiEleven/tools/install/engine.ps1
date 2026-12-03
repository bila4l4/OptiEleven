# "Install apps" engine: installs and updates apps with winget and reads its exit codes.
# No window code and no core functions: tool.ps1 runs this file's text in the background (Start-Bg), like uninstall\engine.ps1.
# winget exit codes: https://github.com/microsoft/winget-cli/blob/master/doc/windows/package-manager/winget/returnCodes.md
# assets\installer.cs has a copy of this table (Kind and Why): keep both the same.

# Kind: ok | already | reboot | retry (the installer refuses an elevated winget) | fail. Reason: a key tool.ps1 shows as text, or the code in hex.
function Get-WingetResult([int]$Code) {
    if ($Code -eq 0) { return @{ Kind = 'ok' } }
    if ($Code -in -1978335135, -1978334963, -1978335189) { return @{ Kind = 'already' } }
    if ($Code -in -1978334967, -1978334965) { return @{ Kind = 'reboot' } }
    $hex = '0x{0:X8}' -f $Code
    if ($Code -in -1978335146, -1978335107) { return @{ Kind = 'retry'; Reason = $hex } }
    $why = @{ '-1978334975' = 'inuse'; '-1978334973' = 'inuse'; '-1978334959' = 'inuse'; '-1978334974' = 'busy'; '-1978334971' = 'disk'
              '-1978334969' = 'network'; '-1978335224' = 'network'; '-1978335212' = 'notfound'; '-1978335216' = 'noinstaller'
              '-1978334961' = 'policy'; '-1978335174' = 'policy'; '-1978335215' = 'hash' }["$Code"]
    @{ Kind = 'fail'; Reason = $(if ($why) { $why } else { $hex }) }
}

# $Cmd comes only from the catalog in tool.ps1 (ids and their Args), as before
function Invoke-Winget([string]$Cmd) { Invoke-Expression "winget $Cmd *> `$null"; $LASTEXITCODE }

# runs winget through a task WITHOUT administrator rights (same pattern as Start-ProgramUninstaller in uninstall\engine.ps1)
function Invoke-WingetLimited([string]$Cmd) {
    $name = 'OptiEleven-Winget-' + [guid]::NewGuid().ToString('N')
    # encoded: an app's Args (Battle.net's --location "...") need no quoting rules
    $enc = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes("winget $Cmd *> `$null; exit `$LASTEXITCODE"))
    $act = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -WindowStyle Hidden -EncodedCommand $enc"
    $pr = New-ScheduledTaskPrincipal -UserId ([Security.Principal.WindowsIdentity]::GetCurrent().Name) -LogonType Interactive -RunLevel Limited
    Register-ScheduledTask -TaskName $name -Action $act -Principal $pr -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries) -Force -ErrorAction Stop | Out-Null
    try {
        Start-ScheduledTask -TaskName $name
        $t0 = [DateTime]::Now
        # 0x41301 = running, 0x41303 = not run yet: keep waiting (the second one only for a minute, in case the task never starts)
        do {
            Start-Sleep -Milliseconds 700
            $t = Get-ScheduledTask -TaskName $name
            $res = [uint32]($t | Get-ScheduledTaskInfo).LastTaskResult
        } while ([string]$t.State -in 'Running', 'Queued' -or $res -eq 0x41301 -or ($res -eq 0x41303 -and ([DateTime]::Now - $t0).TotalSeconds -lt 60))
        [BitConverter]::ToInt32([BitConverter]::GetBytes($res), 0)   # winget's codes are negative Int32
    }
    finally { Unregister-ScheduledTask -TaskName $name -Confirm:$false -ErrorAction SilentlyContinue }
}

# one row per app: @{ Id; Kind; Reason; Code }. $P.State[id] = wait/installing/retry/ok/already/reboot, or the Reason when it fails.
function Install-WingetApps($Apps, [bool]$Elevated, $P) {
    foreach ($a in $Apps) { $P.State[$a.Id] = 'wait' }
    foreach ($a in $Apps) {
        $P.State[$a.Id] = 'installing'
        winget list --id $a.Id -e --accept-source-agreements --disable-interactivity *> $null
        if ($LASTEXITCODE -eq 0) { $code = 0; $r = @{ Kind = 'already' } }
        else {
            $cmd = "install --id '$($a.Id)' -e --silent --source winget --accept-package-agreements --accept-source-agreements --disable-interactivity $($a.Args)"
            $code = Invoke-Winget $cmd; $r = Get-WingetResult $code
            if ($r.Kind -eq 'retry' -and $Elevated) { $P.State[$a.Id] = 'retry'; $code = Invoke-WingetLimited $cmd; $r = Get-WingetResult $code }
            if ($r.Kind -eq 'retry') { $r.Kind = 'fail' }
        }
        $P.State[$a.Id] = $(if ($r.Kind -eq 'fail') { $r.Reason } else { $r.Kind })
        @{ Id = $a.Id; Kind = $r.Kind; Reason = $r.Reason; Code = $code }
    }
}

# one winget upgrade --all; apps installed for the user fail from an elevated winget, so they get one more pass without admin
function Update-WingetAll([bool]$Elevated, $P) {
    $cmd = 'upgrade --all --source winget --accept-package-agreements --accept-source-agreements --disable-interactivity'
    $code = Invoke-Winget $cmd
    if ($Elevated -and $code -in -1978335188, -1978335146, -1978335107) { $P.State['all'] = 'retry'; $code = Invoke-WingetLimited $cmd }
    $r = Get-WingetResult $code; if ($r.Kind -eq 'retry') { $r.Kind = 'fail' }
    @{ Kind = $r.Kind; Reason = $r.Reason; Code = $code }
}

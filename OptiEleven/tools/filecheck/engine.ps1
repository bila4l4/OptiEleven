# File check engine: how the answer of Windows Defender is read. No window code: Check my PC uses it too.

function Get-DefenderVerdict($Status, $ExitCode, [string]$Output) {
    # 'off': no status, antivirus disabled, or not the active antivirus (Passive Mode, EDR Block Mode, SxS Passive Mode)
    if (-not $Status -or -not $Status.AntivirusEnabled) { return 'off' }
    $mode = [string]$Status.AMRunningMode
    if ($mode -and $mode -ne 'Normal') { return 'off' }   # builds without AMRunningMode only have AntivirusEnabled
    # MpCmdRun -Scan: 0 = no threats, 2 = threats found; anything else (access denied, bad path...) is an error
    if ($null -eq $ExitCode) { return 'error' }
    switch ([int]$ExitCode) {
        0 { 'clean' }
        # 2 can also come with a failure ("CmdTool: Failed with hr = 0x..."): only a threat if a name was found or no failure is reported
        2 { if ((Get-DefenderThreatName $Output) -or "$Output" -notmatch 'CmdTool:\s*Failed with hr') { 'threat' } else { 'error' } }
        default { 'error' }
    }
}

function Get-DefenderThreatName([string]$Output) {
    # MpCmdRun lists each detection as "Threat                  : Virus:DOS/EICAR_Test_File"; $null if there is none
    $m = [regex]::Match("$Output", '(?m)^[ \t]*Threat[ \t]*:[ \t]*(\S[^\r\n]*?)[ \t]*\r?$')
    if ($m.Success) { return $m.Groups[1].Value }
    # the "Threat" label is translated on other Windows languages; the name itself (Type:Platform/Family) is not
    $m = [regex]::Match("$Output", '(?<![\w:/\\.])[A-Za-z]+:[A-Za-z0-9]+/[^\s]+')
    if ($m.Success) { $m.Value } else { $null }
}

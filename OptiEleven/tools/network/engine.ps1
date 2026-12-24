# Network engine: the change itself, without window code (it takes seconds per adapter: Start-PanelJob runs it in the background)
function Set-DnsServers($Preset, $Adapters) {
    $v4 = @($Preset.Servers | Where-Object { $_ -notlike '*:*' })
    $v6 = @($Preset.Servers | Where-Object { $_ -like '*:*' })
    $ok = @(); $bad = @(); $chg = @()
    # adapter by adapter: if one fails, the rest are still changed and the log says which one didn't
    foreach ($a in $Adapters) {
        # the servers it had (a Pi-hole, the company's DNS) go to the log and the history, so they can be put back
        $prev = if ($a.Static -and $a.Dns) { $a.Dns -join ' ' } else { 'automático' }
        Write-Log "DNS anterior en $($a.Name): $prev"
        try {
            if ($Preset.Servers.Count -eq 0) { Set-DnsClientServerAddress -InterfaceIndex $a.Index -ResetServerAddresses -ErrorAction Stop }
            else {
                $hasV6 = [bool](Get-NetAdapterBinding -Name $a.Name -ComponentID ms_tcpip6 -ErrorAction SilentlyContinue | Where-Object Enabled)
                $list = if ($hasV6) { $v4 + $v6 } else { $v4 }   # IPv6 only where IPv6 is enabled
                Set-DnsClientServerAddress -InterfaceIndex $a.Index -ServerAddresses $list -ErrorAction Stop
            }
            $ok += $a.Name
            $chg += [ordered]@{ what = "DNS $($a.Name)"; before = $prev; after = $(if ($Preset.Servers.Count -eq 0) { 'automático' } else { $list -join ' ' }) }
        }
        catch { $bad += "$($a.Name) ($($_.Exception.Message.Trim()))" }
    }
    Clear-DnsClientCache -ErrorAction SilentlyContinue
    if ($ok) { Write-Log "DNS cambiado a $($Preset.Name) en: $($ok -join ', ')." 'OK' }
    if ($ok) { Add-History 'network' 'dns' "DNS cambiado a $($Preset.Name) en: $($ok -join ', ')." -Changes $chg }
    if ($bad) { Write-Log "No se pudo cambiar el DNS en: $($bad -join '; ')" 'ERROR' }
}

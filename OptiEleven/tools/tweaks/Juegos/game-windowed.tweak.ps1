# game-windowed: what doesn't fit in the .json. Returns Backup / Test / Apply / Revert / Diff; the functions it uses are in OptiEleven.ps1.
# Source: support.microsoft.com, "Optimizations for windowed games in Windows 11". The option is one key of a list shared with other options.
@{
           PerUser = $true   # HKCU
           Backup = { @{ Prev = (Get-DxOption 'SwapEffectUpgradeEnable') } }
           Test   = { param($bk) (Get-DxOption 'SwapEffectUpgradeEnable') -eq '1' }
           Apply  = { param($bk) Set-DxOption 'SwapEffectUpgradeEnable' '1' }
           Revert = { param($bk) Set-DxOption 'SwapEffectUpgradeEnable' $(if ($bk) { $bk.Custom.Prev }) }
           Diff   = { param($bk, $rev) $n = { param($v) if ($null -eq $v) { '(no existe)' } else { "$v" } }
                      New-DiffLine 'reg' 'HKCU\Software\Microsoft\DirectX\UserGpuPreferences\DirectXUserGlobalSettings: SwapEffectUpgradeEnable' (& $n (Get-DxOption 'SwapEffectUpgradeEnable')) $(if ($rev) { & $n $(if ($bk) { $bk.Custom.Prev }) } else { '1' }) }
       }

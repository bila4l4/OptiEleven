# app-xbox: what doesn't fit in the .json. Returns Backup / Test / Apply / Revert / Diff; the functions it uses are in OptiEleven.ps1.
@{
           PerUser = $true   # app-xbox-popup, which goes with it, is HKCU
           Test   = { param($bk) -not (Get-DebloatPresent $XboxApps) }
           Apply  = { param($bk) Remove-AppList $XboxApps; Set-XboxPopupFix }
           Revert = { param($bk) Undo-XboxPopupFix; Write-Log 'Las apps de Xbox se reinstalan desde Microsoft Store (Xbox y Xbox Game Bar).' 'WARN' }
       }

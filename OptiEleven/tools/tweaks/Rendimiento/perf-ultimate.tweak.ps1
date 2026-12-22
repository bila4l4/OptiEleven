# perf-ultimate: what doesn't fit in the .json. Returns Backup / Test / Apply / Revert / Diff; the functions it uses are in OptiEleven.ps1.
@{
           Backup = { @{ Prev = (Get-ActiveSchemeGuid); Created = $null } }
           Test   = { param($bk) [bool]($bk -and $bk.Custom.Created -and ((Get-ActiveSchemeGuid) -eq $bk.Custom.Created)) }
           Apply  = { param($bk)
               # applied before and the plan changed since: activate the plan made then instead of another copy
               # (each copy would stay forever, and undo only deletes the one in the backup)
               if ($bk.Custom.Created) {
                   powercfg /query $bk.Custom.Created *> $null
                   if ($LASTEXITCODE -eq 0) {
                       powercfg /setactive $bk.Custom.Created | Out-Null
                       if ($LASTEXITCODE -ne 0) { throw "powercfg /setactive devolvió $LASTEXITCODE" }
                       Sync-PowerTweaks; return
                   }
               }
               $out = powercfg /duplicatescheme e9a42b02-d5df-448d-aa00-03f14749eb61
               if ($LASTEXITCODE -ne 0 -or -not ("$out" -match '([0-9a-f]{8}-[0-9a-f-]{27})')) { throw "No se pudo crear el plan: $out" }
               $g = $Matches[1]; $bk.Custom.Created = $g   # in the backup before anything else, so undo can always delete it
               powercfg /setactive $g | Out-Null
               if ($LASTEXITCODE -ne 0) { throw "powercfg /setactive devolvió $LASTEXITCODE" }
               Sync-PowerTweaks }   # the new plan starts with factory values: the applied power tweaks are copied to it
           Revert = { param($bk)
               $prev = '381b4222-f694-41f0-9685-ff5bb260df2e'
               if ($bk -and $bk.Custom.Prev) { $prev = $bk.Custom.Prev }
               powercfg /setactive $prev | Out-Null
               if ($LASTEXITCODE -ne 0) {   # the old plan no longer exists (a custom or OEM plan): Balanced, so Ultimate can go
                   Write-Log 'El plan de energía anterior ya no existe: se activa Equilibrado.' 'WARN'
                   powercfg /setactive 381b4222-f694-41f0-9685-ff5bb260df2e | Out-Null
                   if ($LASTEXITCODE -ne 0) { throw "powercfg /setactive devolvió $LASTEXITCODE" }
               }
               if ($bk -and $bk.Custom.Created) {
                   powercfg /query $bk.Custom.Created *> $null
                   if ($LASTEXITCODE -eq 0) {   # still there: it must go, or undo would silently leave it (and the backup is deleted)
                       powercfg /delete $bk.Custom.Created | Out-Null
                       if ($LASTEXITCODE -ne 0) { throw "No se pudo borrar el plan $($bk.Custom.Created) (código $LASTEXITCODE)" }
                   }
               } }
       }

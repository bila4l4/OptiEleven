# app-onedrive: what doesn't fit in the .json. Returns Backup / Test / Apply / Revert / Diff; the functions it uses are in OptiEleven.ps1.
@{
           PerUser = $true   # OneDrive installs in the folder of each account
           Test   = { param($bk) -not ((Test-Path "$env:LOCALAPPDATA\Microsoft\OneDrive\OneDrive.exe") -or (Test-Path "$env:ProgramFiles\Microsoft OneDrive\OneDrive.exe")) }
           Apply  = { param($bk)
               $roots = @($env:OneDrive, $env:OneDriveCommercial) + @(Get-ItemProperty 'HKCU:\Software\Microsoft\OneDrive\Accounts\*' -ErrorAction SilentlyContinue | ForEach-Object { $_.UserFolder })
               $why = Get-OneDriveBlock $roots @('Desktop', 'MyDocuments', 'MyPictures' | ForEach-Object { [Environment]::GetFolderPath($_) })
               if ($why) { throw $why }
               Stop-Process -Name OneDrive -Force -ErrorAction SilentlyContinue
               # without winget (LTSC, App Installer not registered for this account) "& winget" would throw before the plan B
               $code = 1; $out = 'winget no está disponible'
               if (Get-Command winget -ErrorAction SilentlyContinue) {
                   $out = & winget uninstall --id Microsoft.OneDrive -e --silent --accept-source-agreements --disable-interactivity 2>&1
                   $code = $LASTEXITCODE
               }
               if ($code -ne 0) {
                   $setup = @("$env:SystemRoot\System32\OneDriveSetup.exe", "$env:SystemRoot\SysWOW64\OneDriveSetup.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
                   if (-not $setup) { throw "winget no pudo desinstalarlo: $($out | Select-Object -Last 1)" }
                   $p = Start-Process $setup -ArgumentList '/uninstall' -Wait -PassThru
                   # judged by the same files Test looks at, not only by its exit code
                   if ((Test-Path "$env:LOCALAPPDATA\Microsoft\OneDrive\OneDrive.exe") -or (Test-Path "$env:ProgramFiles\Microsoft OneDrive\OneDrive.exe")) {
                       throw "OneDriveSetup /uninstall no lo quitó (código $($p.ExitCode))" }
               } }
           Revert = { param($bk) Write-Log 'OneDrive no se reinstala solo: descárgalo de onedrive.com o con "winget install Microsoft.OneDrive".' 'WARN' }
       }

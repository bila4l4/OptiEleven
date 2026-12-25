# What OptiEleven writes for Settings > Apps and Win+R, and what it reads from the settings of Windows. Everything is under a key of the test
# (HKCU\Software\OptiElevenTest-<guid>), which is deleted at the end. The rest of the integration is in Integration.Tests.ps1.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $core = [IO.File]::ReadAllText($CorePath, [Text.Encoding]::UTF8)
    if (-not ('GP.Look' -as [type])) { Add-Type -TypeDefinition ([regex]::Match($core, "(?s)\`$GpSource = @'\r?\n(.+?)\r?\n'@").Groups[1].Value) }
    foreach ($f in 'Update.ps1', 'Desktop.ps1', 'Admin.ps1') { . (Join-Path $AppDir $f) }
    $ast = [Management.Automation.Language.Parser]::ParseInput($core, [ref]$null, [ref]$null)
    . ([scriptblock]::Create($ast.Find({ param($x) $x -is [Management.Automation.Language.FunctionDefinitionAst] -and $x.Name -eq 'Read-Look' }, $true).Extent.Text))
    $script:Reg = "Software\OptiElevenTest-$([guid]::NewGuid().ToString('N'))"
}
AfterAll { if ($script:Reg -match '^Software\\OptiElevenTest-[0-9a-f]{32}$' -and (Test-Path "HKCU:\$script:Reg")) { Remove-Item "HKCU:\$script:Reg" -Recurse -Force } }

Describe 'Settings > Apps and Win+R' {
    BeforeAll {
        $script:App = Join-Path $TestDrive 'OptiEleven\app'; New-Item -ItemType Directory -Path $script:App -Force | Out-Null
        [IO.File]::WriteAllText("$script:App\OptiEleven.exe", 'x' * 4096); [IO.File]::WriteAllText("$script:App\version.txt", 'v2.9.0')
        $script:Key = "HKCU:\$script:Reg\Uninstall\OptiEleven"; $script:Run = "HKCU:\$script:Reg\App Paths\OptiEleven.exe"
    }
    It 'has all that Windows shows, and is found by its name' {
        Register-OEInstalled $script:App -Key $script:Key
        $e = Get-ItemProperty $script:Key; $exe = "$script:App\OptiEleven.exe"
        $e.DisplayName, $e.DisplayVersion, $e.DisplayIcon, $e.InstallLocation -join '|' | Should -Be "OptiEleven|2.9.0|$exe|$script:App"
        $e.NoModify, $e.NoRepair -join '|' | Should -Be '1|1'
        $e.URLInfoAbout | Should -Match '^https://'; $e.HelpLink | Should -Match '^https://'; $e.InstallDate | Should -Match '^\d{8}$'
        (Get-Item $script:Run).GetValue('') | Should -Be $exe; (Get-Item $script:Run).GetValue('Path') | Should -Be $script:App
    }
    It 'keeps the day it was installed when an update writes it again' {
        Set-ItemProperty $script:Key -Name InstallDate -Value '20250102'; [IO.File]::WriteAllText("$script:App\version.txt", 'v2.9.1')
        Register-OEInstalled $script:App -Key $script:Key
        $e = Get-ItemProperty $script:Key; "$($e.InstallDate) $($e.DisplayVersion)" | Should -Be '20250102 2.9.1'
    }
    It 'goes to the real place next to the real entry, and stays inside a test one' {
        Get-OEAppPathKey 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\OptiEleven' | Should -Be 'HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\OptiEleven.exe'
        Get-OEAppPathKey 'HKCU:\Software\x' | Should -Be 'HKCU:\Software\x\App Paths\OptiEleven.exe'
    }
}

Describe 'The settings of Windows' {
    It 'reads the theme and the text size, and takes nothing strange' {
        $k = "HKEY_CURRENT_USER\$script:Reg\ms"
        [Microsoft.Win32.Registry]::SetValue("$k\Accessibility", 'TextScaleFactor', 150); [Microsoft.Win32.Registry]::SetValue("$k\Windows\CurrentVersion\Themes\Personalize", 'AppsUseLightTheme', 0)
        $l = Read-Look $k; "$($l.Text -eq 1.5) $($l.Dark)" | Should -Be 'True True'
        [Microsoft.Win32.Registry]::SetValue("$k\Accessibility", 'TextScaleFactor', 9000); (Read-Look $k).Text | Should -Be 2.25
    }
}

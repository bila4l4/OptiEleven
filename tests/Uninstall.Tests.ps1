# Uninstaller engine: what may never be removed, and a full remove-and-restore on a fake program made for the test.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $core = [IO.File]::ReadAllText($CorePath, [Text.Encoding]::UTF8)
    if (-not ('GP.ClassScan' -as [type])) { Add-Type -TypeDefinition ([regex]::Match($core, "(?s)\$GpSource = @'\r?\n(.+?)\r?\n'@").Groups[1].Value) }
    . (Join-Path $ToolsDir 'uninstall\engine.ps1')
    $script:Id = 'Zqfake' + [guid]::NewGuid().ToString('N').Substring(0, 8)
    $script:BackupRoot = Join-Path ([IO.Path]::GetTempPath()) "OptiEleven-Test-$script:Id"
    $script:Dir = "$env:LOCALAPPDATA\Programs\$script:Id"
    $script:Data = "$env:APPDATA\$script:Id"
    $script:Key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$script:Id"
    $script:Soft = "HKCU:\Software\$script:Id"
    $script:Run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    function New-FakeProgram {
        if (-not (Test-Path -LiteralPath $script:Run)) { New-Item -Path $script:Run -Force | Out-Null }   # GitHub's runner has none
        New-Item -ItemType Directory -Path "$script:Dir\sub", $script:Data -Force | Out-Null
        Set-Content "$script:Dir\$script:Id.exe" 'not a program'; Set-Content "$script:Dir\sub\a.txt" 'aaa'; Set-Content "$script:Data\settings.ini" 'x=1'
        New-Item -Path $script:Key -Force | Out-Null
        Set-ItemProperty $script:Key DisplayName "$script:Id 1.2.3"; Set-ItemProperty $script:Key InstallLocation $script:Dir
        Set-ItemProperty $script:Key UninstallString "`"$script:Dir\$script:Id.exe`" /S"
        New-Item -Path $script:Soft -Force | Out-Null; Set-ItemProperty $script:Soft Color 'teal'
        Set-ItemProperty $script:Run $script:Id "`"$script:Dir\$script:Id.exe`" -tray"
    }
    function Remove-FakeProgram {
        foreach ($p in $script:Dir, $script:Data, $script:BackupRoot, $script:Key, $script:Soft) { if (Test-Path -LiteralPath $p) { Remove-Item -LiteralPath $p -Recurse -Force } }
        Remove-ItemProperty $script:Run $script:Id -ErrorAction SilentlyContinue
    }
}
AfterAll { Remove-FakeProgram }

Describe 'Uninstaller: what can never be removed' {

    It 'refuses system, shared and user folders, and anything that contains them' {
        $bad = foreach ($p in 'C:\', $env:SystemRoot, "$env:SystemRoot\System32", "$env:SystemRoot\System32\drivers\x.sys", $env:ProgramFiles, ${env:ProgramFiles(x86)}, $env:CommonProgramFiles, "$env:CommonProgramFiles\System", "$env:ProgramFiles\Google", $env:ProgramData,
            "$env:ProgramData\Microsoft", "$env:ProgramData\Microsoft\Windows\x", $env:USERPROFILE, (Split-Path $env:USERPROFILE), "$env:USERPROFILE\AppData", $env:APPDATA, $env:LOCALAPPDATA, "$env:LOCALAPPDATA\Programs",
            "$env:LOCALAPPDATA\Packages\Foo", "$env:ProgramFiles\WindowsApps\Foo", [Environment]::GetFolderPath('MyDocuments'), [Environment]::GetFolderPath('Desktop'), "$env:USERPROFILE\Downloads",
            "$env:ProgramData\OptiEleven\secure", "$env:ProgramFiles\Foo\..", "$env:ProgramFiles\Foo\..\..\Windows", '\\server\share\x', 'relative\x', '', "$env:ProgramFiles\*") {
            if (Test-RemovablePath $p) { $p }
        }
        $bad | Should -BeNullOrEmpty
    }
    It 'refuses a folder where another program lives, and allows a normal one' {
        Test-RemovablePath 'C:\Games' @('C:\Games\Other') | Should -BeFalse
        Test-RemovablePath 'C:\Games\Mine' @('C:\Games\Other', 'C:\Games\Mine2') | Should -BeTrue
        Test-RemovablePath "$env:ProgramFiles\Zq Some App" | Should -BeTrue
    }
    It 'refuses a path that goes through a junction' {
        $j = Join-Path ([IO.Path]::GetTempPath()) "oe-junction-$script:Id"
        New-Item -ItemType Junction -Path $j -Value $env:PUBLIC | Out-Null
        try { Test-RemovablePath "$j\App" | Should -BeFalse; Test-RemovablePath $j | Should -BeFalse } finally { [IO.Directory]::Delete($j) }
    }
    It 'refuses Windows registry keys and allows vendor ones' {
        $bad = foreach ($k in 'HKLM:\SOFTWARE', 'HKLM:\SOFTWARE\Microsoft', 'HKLM:\SOFTWARE\Microsoft\Windows', 'HKLM:\SOFTWARE\WOW6432Node', 'HKLM:\SOFTWARE\WOW6432Node\Microsoft', 'HKCU:\Software\Classes', 'HKLM:\SOFTWARE\Classes\CLSID',
            'HKLM:\SOFTWARE\Classes\exefile', 'HKLM:\SOFTWARE\Classes\.exe', 'HKLM:\SOFTWARE\Classes\http', 'HKLM:\SOFTWARE\Classes\htmlfile', 'HKLM:\SOFTWARE\Classes\InternetShortcut', 'HKLM:\SOFTWARE\Classes\Directory', 'HKLM:\SOFTWARE\Policies\X', 'HKLM:\SYSTEM\CurrentControlSet\Services', 'HKLM:\SYSTEM\X', 'HKCU:\Control Panel\X',
            'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall', 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run', 'HKLM:\SOFTWARE\Intel', 'HKCU:\Software\X\..\Microsoft') {
            if (Test-RemovableKey $k) { $k }
        }
        $bad | Should -BeNullOrEmpty
        foreach ($k in 'HKCU:\Software\Acme', 'HKLM:\SOFTWARE\WOW6432Node\Acme\App', 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Acme_is1') { Test-RemovableKey $k | Should -BeTrue -Because $k }
    }
    It 'a user entry cannot mark a folder outside the profile as safe' {
        $app = [pscustomobject]@{ Name = 'Zqthing'; KeyName = 'Zqthing'; Publisher = ''; Key = 'x'; Scope = 'user'; Dir = "$env:ProgramFiles\Zqthing" }
        Get-DirLevel $app (Get-ProgramFacts $app @()) | Should -Be 'moderate'
        $app.Scope = 'machine'
        Get-DirLevel $app (Get-ProgramFacts $app @()) | Should -Be 'safe'
    }
    It 'generic names and names of other installed programs match nothing' {
        foreach ($n in 'Google', 'Update', 'Setup 1.0', 'App') { (Get-ProgramFacts ([pscustomobject]@{ Name = $n; KeyName = '{x}'; Publisher = ''; Key = 'x'; Dir = '' }) @()).Names | Should -BeNullOrEmpty }
        $a = [pscustomobject]@{ Name = 'Zqthing 3.1.0 (x64)'; KeyName = '{x}'; Publisher = ''; Key = 'a'; Dir = '' }; $b = [pscustomobject]@{ Name = 'Zqthing 3.2.0'; KeyName = '{y}'; Publisher = ''; Key = 'b'; Dir = '' }
        (Get-ProgramFacts $a @($a, $b)).Names | Should -BeNullOrEmpty
    }
}

Describe 'Uninstaller: commands' {
    It 'splits the command of the uninstaller' {
        (Split-UninstallCommand '"C:\A b\un.exe" /S /x').File | Should -Be 'C:\A b\un.exe'
        (Split-UninstallCommand '"C:\A b\un.exe" /S /x').Args | Should -Be '/S /x'
        (Split-UninstallCommand 'C:\A b\un.exe /S').File | Should -Be 'C:\A b\un.exe'
        (Split-UninstallCommand 'MsiExec.exe /I{90120000-0011-0000-0000-0000000FF1CE}').Args | Should -Be '/x {90120000-0011-0000-0000-0000000FF1CE}'
        Split-UninstallCommand '' | Should -BeNullOrEmpty
    }
    It 'uninstalls without a window only when the installer is known' {
        function New-App($o) { $h = @{ KeyName = 'x'; Msi = $false; Uninstall = ''; Quiet = ''; Scope = 'machine'; Publisher = '' }; foreach ($k in $o.Keys) { $h[$k] = $o[$k] }; [pscustomobject]$h }
        $g = '{90120000-0011-0000-0000-0000000FF1CE}'
        (Get-QuietCommand (New-App @{ Uninstall = "MsiExec.exe /I$g" })).Args | Should -Be "/x $g /qn /norestart"
        (Get-QuietCommand (New-App @{ Msi = $true; KeyName = $g })).Args | Should -Be "/x $g /qn /norestart"
        $t = Join-Path ([IO.Path]::GetTempPath()) "oe-quiet-$script:Id"; New-Item -ItemType Directory $t | Out-Null
        try {
            Set-Content "$t\un.exe" 'plain'; Get-QuietCommand (New-App @{ Uninstall = "`"$t\un.exe`"" }) | Should -BeNullOrEmpty
            Set-Content "$t\un.exe" 'xx Nullsoft.NSIS.exehead xx'; (Get-QuietCommand (New-App @{ Uninstall = "`"$t\un.exe`" /allusers" })).Args | Should -Be '/allusers /S'
            Set-Content "$t\unins000.exe" 'Inno Setup'; (Get-QuietCommand (New-App @{ Uninstall = "`"$t\unins000.exe`"" })).Args | Should -Be '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
            (Get-QuietCommand (New-App @{ Uninstall = "`"$t\unins000.exe`""; Quiet = "`"$t\unins000.exe`" /SILENT" })).Args | Should -Be '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
        } finally { Remove-Item $t -Recurse -Force }
        $w = 'winget uninstall --product-code Foo.Bar_Microsoft.Winget.Source_8wekyb3d8bbwe'
        Get-QuietCommand (New-App @{ Uninstall = $w }) | Should -BeNullOrEmpty   # for the whole PC: winget.exe is in a folder the user can write to
        (Get-QuietCommand (New-App @{ Uninstall = $w; Scope = 'user' })).Args | Should -Match '--silent'
        Get-QuietCommand (New-App @{ Uninstall = "$w & calc"; Scope = 'user' }) | Should -BeNullOrEmpty
    }
}

Describe 'Uninstaller: remove and restore a fake program' {
    It 'finds what it left, removes it with a copy and puts everything back' {
        New-FakeProgram
        $all = @(Get-InstalledPrograms); $app = $all | Where-Object KeyName -eq $script:Id
        $app.Dir | Should -Be $script:Dir
        $f = Get-ProgramFacts $app $all
        $items = @(Find-Leftovers $app $f)
        ($items | Where-Object Path -eq $script:Dir).Level | Should -Be 'safe'
        ($items | Where-Object Path -eq $script:Data).Level | Should -Be 'moderate'
        ($items | Where-Object Path -eq $script:Soft).Level | Should -Be 'moderate'
        ($items | Where-Object { $_.Kind -eq 'RegValue' -and $_.Name -eq $script:Id }).Level | Should -Be 'safe'
        ($items | Where-Object Why -eq 'entry').Path | Should -Be $script:Key
        @($items | Where-Object { "$($_.Path)$($_.Name)" -notmatch $script:Id }) | Should -BeNullOrEmpty

        $r = Remove-Leftovers $app $items $f $script:BackupRoot
        @($r.Failed) | Should -BeNullOrEmpty
        foreach ($p in $script:Dir, $script:Data, $script:Soft, $script:Key) { Test-Path -LiteralPath $p | Should -BeFalse -Because $p }
        (Get-Item $script:Run).GetValueNames() | Should -Not -Contain $script:Id
        @(Get-LeftoverBackups $script:BackupRoot).Count | Should -Be 1

        @(Restore-Leftovers $r.Backup) | Should -BeNullOrEmpty
        Get-Content "$script:Dir\sub\a.txt" | Should -Be 'aaa'
        Get-Content "$script:Data\settings.ini" | Should -Be 'x=1'
        (Get-ItemProperty $script:Soft).Color | Should -Be 'teal'
        (Get-ItemProperty $script:Key).InstallLocation | Should -Be $script:Dir
        (Get-ItemProperty $script:Run).$script:Id | Should -Match '-tray$'
        Test-Path $r.Backup | Should -BeFalse
    }
    It 'keeps its entry in the list when something fails, and deletes a copy for good' {
        $all = @(Get-InstalledPrograms); $app = $all | Where-Object KeyName -eq $script:Id; $f = Get-ProgramFacts $app $all
        $lock = [IO.File]::Open("$script:Data\settings.ini", 'Open', 'Read', 'None')
        try { $r = Remove-Leftovers $app @(Find-Leftovers $app $f) $f $script:BackupRoot } finally { $lock.Dispose() }
        @($r.Failed).Count | Should -Be 1
        Test-Path $script:Key | Should -BeTrue
        Test-Path "$script:Data\settings.ini" | Should -BeTrue
        { Remove-LeftoverBackup $env:TEMP $script:BackupRoot } | Should -Throw
        Remove-LeftoverBackup $r.Backup $script:BackupRoot
        Test-Path $r.Backup | Should -BeFalse
    }
}

# only as administrator (GitHub's runner): real service, scheduled task, firewall rule, HKLM and Program Files, all made for the test
Describe 'Uninstaller: the whole-PC parts' -Skip:(-not ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole('Administrators')) {
    BeforeAll {
        $script:MId = 'Zqmach' + [guid]::NewGuid().ToString('N').Substring(0, 8)
        $script:MDir = "$env:ProgramFiles\$script:MId"; $script:MKey = "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\$script:MId"
        $script:MRoot = Join-Path ([IO.Path]::GetTempPath()) "OptiEleven-Test-$script:MId"
        $script:Fw = 'HKLM:\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules'
        New-Item -ItemType Directory $script:MDir | Out-Null; Set-Content "$script:MDir\$script:MId.exe" 'x'
        New-Item $script:MKey -Force | Out-Null; Set-ItemProperty $script:MKey DisplayName "$script:MId 1.0"; Set-ItemProperty $script:MKey InstallLocation $script:MDir
        New-Item "HKLM:\SOFTWARE\$script:MId" -Force | Out-Null; Set-ItemProperty "HKLM:\SOFTWARE\$script:MId" Level 7
        New-Item "HKLM:\SOFTWARE\Classes\$script:MId.Doc\shell\open\command" -Force | Out-Null; Set-Item "HKLM:\SOFTWARE\Classes\$script:MId.Doc\shell\open\command" "`"$script:MDir\$script:MId.exe`" `"%1`""
        New-Service -Name $script:MId -BinaryPathName "`"$script:MDir\$script:MId.exe`" -svc" -StartupType Manual | Out-Null
        Register-ScheduledTask -TaskName $script:MId -Action (New-ScheduledTaskAction -Execute "$script:MDir\$script:MId.exe") -Force | Out-Null
        New-NetFirewallRule -Name $script:MId -DisplayName $script:MId -Program "$script:MDir\$script:MId.exe" -Direction Inbound -Action Block | Out-Null
    }
    AfterAll {
        & sc.exe delete $script:MId | Out-Null; Unregister-ScheduledTask -TaskName $script:MId -Confirm:$false -ErrorAction SilentlyContinue; Remove-NetFirewallRule -Name $script:MId -ErrorAction SilentlyContinue
        foreach ($p in $script:MDir, $script:MRoot, $script:MKey, "HKLM:\SOFTWARE\$script:MId", "HKLM:\SOFTWARE\Classes\$script:MId.Doc") { if (Test-Path -LiteralPath $p) { Remove-Item -LiteralPath $p -Recurse -Force } }
    }
    It 'finds them as safe, removes them and puts them back' {
        $all = @(Get-InstalledPrograms); $app = $all | Where-Object KeyName -eq $script:MId; $f = Get-ProgramFacts $app $all
        $items = @(Find-Leftovers $app $f)
        foreach ($w in 'dir', 'service', 'task', 'firewall', 'filetype', 'entry') { @($items | Where-Object { $_.Why -eq $w -and $_.Level -eq 'safe' }).Count | Should -Be 1 -Because $w }
        $r = Remove-Leftovers $app $items $f $script:MRoot
        @($r.Failed | ForEach-Object { "$($_.path) $($_.error)" }) | Should -BeNullOrEmpty
        foreach ($p in $script:MDir, $script:MKey, "HKLM:\SOFTWARE\$script:MId", "HKLM:\SOFTWARE\Classes\$script:MId.Doc") { Test-Path -LiteralPath $p | Should -BeFalse -Because $p }
        Get-Service $script:MId -ErrorAction SilentlyContinue | Should -BeNullOrEmpty
        Get-ScheduledTask -TaskName $script:MId -ErrorAction SilentlyContinue | Should -BeNullOrEmpty
        (Get-Item $script:Fw).GetValueNames() | Should -Not -Contain $script:MId

        @(Restore-Leftovers $r.Backup) | Should -BeNullOrEmpty
        Test-Path "$script:MDir\$script:MId.exe" | Should -BeTrue
        (Get-ItemProperty "HKLM:\SOFTWARE\$script:MId").Level | Should -Be 7
        Test-Path "HKLM:\SOFTWARE\Classes\$script:MId.Doc\shell\open\command" | Should -BeTrue
        Test-Path "HKLM:\SYSTEM\CurrentControlSet\Services\$script:MId" | Should -BeTrue
        Get-ScheduledTask -TaskName $script:MId | Should -Not -BeNullOrEmpty
        (Get-Item $script:Fw).GetValueNames() | Should -Contain $script:MId
    }
    It 'a copy in an administrator-only folder keeps normal users out' {
        $d = Join-Path $env:ProgramData "OptiEleven-Test-$script:MId"
        . ([scriptblock]::Create((Get-EngineCode)))
        try { Protect-Folder $d; (Get-Acl $d).Access | Where-Object { $_.IdentityReference -match 'Users|Usuarios' -and "$($_.FileSystemRights)" -match 'Write|Modify|FullControl' } | Should -BeNullOrEmpty } finally { Remove-Item $d -Recurse -Force }
    }
}
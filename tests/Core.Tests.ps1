# Core safety checks that need no admin, registry or services: a few functions are taken from OptiEleven.ps1
# through the AST (nothing else of the script runs) and tried on TestDrive, plus static checks of the source.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')

    $tk = $null; $er = $null
    $script:CoreAst = [Management.Automation.Language.Parser]::ParseFile($CorePath, [ref]$tk, [ref]$er)
    $script:CoreText = [IO.File]::ReadAllText($CorePath, [Text.Encoding]::UTF8)

    # source text of the named functions, wherever they are defined in the core
    function Get-CoreFunction([string[]]$Names) {
        $defs = $script:CoreAst.FindAll({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $Names -contains $a.Name }, $true)
        foreach ($n in $Names) { if (-not @($defs | Where-Object Name -eq $n).Count) { throw "OptiEleven.ps1 has no function $n" } }
        ($defs | ForEach-Object { $_.Extent.Text }) -join "`n`n"
    }
    . ([scriptblock]::Create((Get-CoreFunction 'Test-TrustedItem', 'Read-Store', 'Write-Store', 'Get-AllowedBackup', 'Invoke-RevertTweak')))

    # quiet stand-ins that record what the core would do; none of them touches the system
    $script:Logged = New-Object System.Collections.Generic.List[string]
    $script:Calls  = New-Object System.Collections.Generic.List[string]
    function Write-Log([string]$Msg, [string]$Level = 'INFO') { $script:Logged.Add("$Level $Msg") }
    function T([string]$Text) { $Text }
    function Set-RegValue($Path, $Name, $Value, $Kind) { $script:Calls.Add("set $Path|$Name=$Value") }
    function Remove-RegValue($Path, $Name) { $script:Calls.Add("del $Path|$Name") }
    function Set-SvcStart([string]$Name, [int]$Start, [bool]$Delayed) { $script:Calls.Add("svc $Name=$Start") }
    function Set-TaskEnabled([string]$Full, [bool]$Enabled) { $script:Calls.Add("task $Full=$Enabled") }
    function Get-Backup([string]$Id) { $script:FakeBackup }
    function Remove-Backup([string]$Id) { $script:Calls.Add("remove-backup $Id") }
    function Get-StartCode([string]$s) { 3 }
}

Describe 'Test-TrustedItem' {

    It 'is false, without throwing, for a missing or empty path' {
        { Test-TrustedItem (Join-Path $TestDrive 'nope.json') } | Should -Not -Throw
        Test-TrustedItem (Join-Path $TestDrive 'nope.json') | Should -BeFalse
        Test-TrustedItem '' | Should -BeFalse
        Test-TrustedItem $null | Should -BeFalse
    }

    It 'trusts a plain file only when its owner is Administrators or SYSTEM' {
        $f = Join-Path $TestDrive 'plain.txt'; Set-Content -LiteralPath $f -Value 'x'
        $owner = (Get-Acl -LiteralPath $f).GetOwner([Security.Principal.SecurityIdentifier]).Value
        Test-TrustedItem $f | Should -Be ($owner -in 'S-1-5-32-544', 'S-1-5-18')
    }

    It 'never trusts a junction nor anything reached through one' {
        $real = Join-Path $TestDrive 'real'; New-Item -ItemType Directory -Path $real | Out-Null
        Set-Content -LiteralPath (Join-Path $real 'a.json') -Value '{}'
        $link = Join-Path $TestDrive 'link'
        New-Item -ItemType Junction -Path $link -Value $real | Out-Null
        Test-TrustedItem $link | Should -BeFalse
        Test-TrustedItem (Join-Path $link 'a.json') | Should -BeFalse
    }
}

Describe 'backup.json store' {

    BeforeEach {
        $script:BackupFile = Join-Path $TestDrive 'backup.json'
        Get-ChildItem -LiteralPath $TestDrive -Filter 'backup.json*' | Remove-Item -Force
        $script:Logged.Clear()
    }

    It 'with an untrusted secure folder, Read-Store returns empty and leaves the file alone' {
        $script:SecureOk = $false
        Set-Content -LiteralPath $script:BackupFile -Value '{"x":{"Time":"t"}}' -Encoding UTF8
        $before = [IO.File]::ReadAllText($script:BackupFile)
        @((Read-Store).PSObject.Properties).Count | Should -Be 0
        [IO.File]::ReadAllText($script:BackupFile) | Should -Be $before
        @(Get-ChildItem -LiteralPath $TestDrive -Filter 'backup.json*' | Where-Object Name -ne 'backup.json').Count | Should -Be 0
    }

    It 'with an untrusted secure folder, Write-Store refuses, logs an ERROR and writes nothing' {
        $script:SecureOk = $false
        Set-Content -LiteralPath $script:BackupFile -Value 'old' -Encoding UTF8
        $script:Store = [pscustomobject]@{ y = 1 }
        { Write-Store } | Should -Throw
        @($script:Logged | Where-Object { $_ -like 'ERROR *' }).Count | Should -BeGreaterThan 0
        (Get-Content -LiteralPath $script:BackupFile -Raw).Trim() | Should -Be 'old'
    }

    It 'writes through a .tmp file and replaces the old one, leaving no .tmp behind' {
        $script:SecureOk = $true
        $script:Store = [pscustomobject]@{ a = 1 }; Write-Store
        $script:Store = [pscustomobject]@{ b = 2 }; Write-Store
        (Get-Content -LiteralPath $script:BackupFile -Raw | ConvertFrom-Json).b | Should -Be 2
        Test-Path -LiteralPath "$script:BackupFile.tmp" | Should -BeFalse
    }

    It 'a corrupt backup.json is copied aside and logged before anything can overwrite it' {
        $script:SecureOk = $true
        Set-Content -LiteralPath $script:BackupFile -Value '{"cut in the mid' -Encoding UTF8
        @((Read-Store).PSObject.Properties).Count | Should -Be 0
        $copies = @(Get-ChildItem -LiteralPath $TestDrive -Filter 'backup.json.corrupt-*')
        $copies.Count | Should -Be 1
        (Get-Content -LiteralPath $copies[0].FullName -Raw).Trim() | Should -Be '{"cut in the mid'
        @($script:Logged | Where-Object { $_ -like 'ERROR *' }).Count | Should -BeGreaterThan 0
    }

    It 'reads a good backup.json, as written by 1.x and 2.x' {
        $script:SecureOk = $true
        Set-Content -LiteralPath $script:BackupFile -Encoding UTF8 -Value '{"game-dvr":{"Time":"2025-01-02T03:04:05","Reg":[{"Path":"HKCU:\\System\\GameConfigStore","Name":"GameDVR_Enabled","Exists":true,"Value":1,"Kind":"DWord"}],"Svc":[],"Task":[],"Custom":null}}'
        (Read-Store).'game-dvr'.Reg[0].Name | Should -Be 'GameDVR_Enabled'
    }
}

Describe 'Revert only writes what the tweak itself changes (SEC-4)' {

    BeforeEach { $script:Calls.Clear(); $script:Logged.Clear() }

    It 'drops registry values, services and tasks from a fake backup that the tweak does not declare' {
        $t = @{ Id = 't1'; Reg = @(@{ Path = 'HKCU:\Software\T'; Name = 'A' }); Svc = @(@{ Name = 'SvcA' }); Task = @('\T\TaskA') }
        $script:FakeBackup = [pscustomobject]@{
            Reg  = @([pscustomobject]@{ Path = 'HKCU:\Software\T'; Name = 'A'; Exists = $true; Value = 7; Kind = 'DWord' },
                     [pscustomobject]@{ Path = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\sethc.exe'; Name = 'Debugger'; Exists = $true; Value = 'cmd.exe'; Kind = 'String' },
                     [pscustomobject]@{ Path = 'HKCU:\Software\T'; Name = 'Other'; Exists = $false })
            Svc  = @([pscustomobject]@{ Name = 'SvcA'; Start = 3 }, [pscustomobject]@{ Name = 'EvilSvc'; Start = 2 }, [pscustomobject]@{ Name = 'SvcA'; Start = 0 })
            Task = @([pscustomobject]@{ Task = '\T\TaskA'; Enabled = $true }, [pscustomobject]@{ Task = '\Evil'; Enabled = $true })
        }
        Invoke-RevertTweak $t
        $script:Calls | Should -Contain 'set HKCU:\Software\T|A=7'
        $script:Calls | Should -Contain 'svc SvcA=3'
        $script:Calls | Should -Contain 'task \T\TaskA=True'
        $script:Calls | Should -Contain 'remove-backup t1'
        @($script:Calls | Where-Object { $_ -match 'sethc|Debugger|Other|EvilSvc|\\Evil|SvcA=0' }) | Should -BeNullOrEmpty
        @($script:Logged | Where-Object { $_ -like 'WARN *' }).Count | Should -Be 4
    }

    It 'keeps a matching backup whole, whatever the case of the path' {
        $t = @{ Id = 't2'; Reg = @(@{ Path = 'HKCU:\Software\T'; Name = 'A' }) }
        $script:FakeBackup = [pscustomobject]@{ Reg = @([pscustomobject]@{ Path = 'hkcu:\software\t'; Name = 'A'; Exists = $false }); Svc = @(); Task = @() }
        Invoke-RevertTweak $t
        $script:Calls | Should -Contain 'del hkcu:\software\t|A'
        @($script:Logged | Where-Object { $_ -like 'WARN *' }) | Should -BeNullOrEmpty
    }
}

Describe 'Core source (static)' {

    It 'no empty catch on the try that protects the secure folder' {
        $tries = $script:CoreAst.FindAll({ param($a) $a -is [Management.Automation.Language.TryStatementAst] -and $a.Body.Extent.Text -match 'Protect-Folder' }, $true)
        @($tries).Count | Should -BeGreaterThan 0
        foreach ($t in $tries) { foreach ($c in $t.CatchClauses) { $c.Body.Statements.Count | Should -BeGreaterThan 0 } }
    }

    It 'nothing is copied from the old GamingPanel\secure folder, and games.json is not migrated by the core' {
        $script:CoreText | Should -Not -Match "Join-Path \`$oldRoot 'secure'"
        $script:CoreText | Should -Not -Match 'GamingPanel\\secure'
        $script:CoreText | Should -Not -Match "'theme\.txt', 'games\.json'"
    }

    It 'the cached native DLL is only loaded after Test-TrustedItem' {
        $script:CoreText | Should -Match 'Test-TrustedItem \$dll'
    }

    It 'Write-Store writes a .tmp and then replaces' {
        $ws = (Get-CoreFunction 'Write-Store')
        $ws | Should -Match '\.tmp'
        $ws | Should -Match '\[IO\.File\]::Replace'
    }

    It 'a tweak script name is checked before it is loaded' {
        $script:CoreText | Should -Match ([regex]::Escape("'\A[\w.-]+\.ps1\z'"))
    }

    It 'background jobs log their non-terminating errors' {
        (Get-CoreFunction 'Start-Bg') | Should -Match 'Streams\.Error'
    }

    It 'every page change forgets the previous page''s search box' {
        (Get-CoreFunction 'Show-Page') | Should -Match '\$script:PageSearch = \$null'
    }
}

Describe 'Engine fixes of the bug hunt (BH-*)' {

    BeforeAll {
        . ([scriptblock]::Create((Get-CoreFunction 'New-DynRegCustom', 'Invoke-Tweaks')))
        function Get-RegState($r) { [pscustomobject]@{ Path = $r.Path; Name = $r.Name; Exists = $false; Value = $null; Kind = $null } }
        function Get-FakeKeys { $script:FakeKeys }
    }

    It 'lat-nagle / lat-msi: a key that appeared after the first apply is added to the backup before it is written (BH-14)' {
        $c = New-DynRegCustom 'Get-FakeKeys' @('TcpAckFrequency') 1
        $script:FakeKeys = @('HKLM:\Fake\Ethernet', 'HKLM:\Fake\WiFi')
        $old = [pscustomobject]@{ Path = 'HKLM:\Fake\Ethernet'; Name = 'TcpAckFrequency'; Exists = $true; Value = 2; Kind = 'DWord' }
        $bk = [pscustomobject]@{ Custom = [pscustomobject]@{ States = @($old) } }
        $script:Calls.Clear()
        & $c.Apply $bk
        @($bk.Custom.States).Count | Should -Be 2
        ($bk.Custom.States | Where-Object Path -eq 'HKLM:\Fake\Ethernet').Value | Should -Be 2   # the first state is kept as it was
        ($bk.Custom.States | Where-Object Path -eq 'HKLM:\Fake\WiFi').Exists | Should -BeFalse
        @($script:Calls | Where-Object { $_ -like 'set *' }).Count | Should -Be 2
        & $c.Apply $bk   # applying again adds nothing twice
        @($bk.Custom.States).Count | Should -Be 2
    }

    It 'reverting a tweak that can''t be undone runs its Revert, but counts nothing and writes no history (BH-16)' {
        $script:Hist = New-Object System.Collections.Generic.List[string]
        function Add-History { $script:Hist.Add("$($args[1]) $($args[3]) $($args[4])") }
        function Invoke-RevertTweak($t) { $script:Calls.Add("revert $($t.Id)") }
        function Get-ChangeList($t, $rev) { @() }
        $script:Calls.Clear(); $script:Logged.Clear()
        $t = @{ Id = 'irr'; Name = 'irr'; Irreversible = $true; Custom = @{ Revert = { param($bk) $script:Calls.Add('custom-revert') } } }
        Invoke-Tweaks @($t) 'Revert' | Out-Null
        @($script:Calls) | Should -Be @('custom-revert')
        $script:Hist.Count | Should -Be 0
        @($script:Logged | Where-Object { $_ -like 'WARN No se puede deshacer*' }).Count | Should -Be 1
        @($script:Logged | Where-Object { $_ -like '* 0 correctos, 0 con error.' }).Count | Should -Be 1
    }

    It 'the summary is not OK (green) when a tweak failed, and the Apply button learns the count (BH-17)' {
        function Add-History { }
        function Get-ChangeList($t, $rev) { @() }
        function Invoke-RevertTweak($t) { throw 'boom' }
        $script:Logged.Clear()
        Invoke-Tweaks @(@{ Id = 'x'; Name = 'x' }) 'Revert' | Out-Null
        @($script:Logged | Where-Object { $_ -like 'WARN Terminado: 0 correctos, 1 con error.' }).Count | Should -Be 1
        $script:LastTweakFail | Should -Be 1
    }

    It 'a service set back to Automatic is started again on undo (BH-8)' {
        $f = Get-CoreFunction 'Set-SvcStart'
        $f | Should -Match 'elseif \(\$Start -eq 2\) \{'
        $f | Should -Match 'Start-Service -Name \$Name'
    }

    It 'a failed restore point is never ignored when the user asked for it, nor in -NoGui (BH-4)' {
        $script:CoreText | Should -Not -Match '\[void\]\(New-RestorePoint\)\s*\r?\n\s*\$r = Invoke-Tweaks'
        $script:CoreText | Should -Not -Match "if \(\`$ans -eq 'Yes'\) \{ \[void\]\(New-RestorePoint\) \}"
        $script:CoreText | Should -Match "if \(\`$ans -eq 'Yes' -and -not \(New-RestorePoint\)\)"
        $script:CoreText | Should -Match 'if \(-not \(New-RestorePoint\)\) \{[^\r\n]*exit 2 \}'
    }

    It 'the restore point puts the 24-hour limit back in a finally, even if Checkpoint-Computer fails (BH-24)' {
        $ast = $script:CoreAst.Find({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq 'New-RestorePoint' }, $true)
        $try = $ast.Find({ param($a) $a -is [Management.Automation.Language.TryStatementAst] -and $a.Finally }, $true)
        $try | Should -Not -BeNullOrEmpty
        $try.Finally.Extent.Text | Should -Match 'SystemRestorePointCreationFrequency'
        $try.Body.Extent.Text | Should -Not -Match 'Remove-ItemProperty'
    }

    It 'no empty catch where a failure would go unseen: provisioned apps, power plan copy (BH-19, BH-25)' {
        foreach ($fn in 'Remove-AppList', 'Sync-PowerTweaks') {
            $ast = $script:CoreAst.Find({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq $fn }, $true)
            $empty = $ast.FindAll({ param($a) $a -is [Management.Automation.Language.CatchClauseAst] -and $a.Body.Statements.Count -eq 0 }, $true)
            @($empty).Count | Should -Be 0 -Because $fn
        }
    }

    It 'what a custom Apply saved in the backup is kept even if it fails halfway' {
        (Get-CoreFunction 'Invoke-ApplyTweak') | Should -Match 'try \{ & \$t\.Custom\.Apply \$bk \}\s*\r?\n\s*finally \{ if \(-not \$t\.Irreversible\) \{ Save-Backup'
    }
}

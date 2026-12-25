# Opened as administrator with another account (a standard user with the password of an administrator, or Administrator protection):
# what is only of one account is not changed nor shown as applied. Nothing here touches the registry: the functions that write only take note.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    . ([scriptblock]::Create((Get-EngineCode)))
    function Write-Log([string]$Msg, [string]$Level = 'INFO') { }
    function T([string]$Text) { $Text }
    function Add-History { }
    function Sync-Store { }
    function Set-JobStage { }
    function Get-Backup([string]$Id) { $script:FakeBackup }
    function Save-Backup([string]$Id, $Data) { $script:Calls.Add("save $Id") }
    function Remove-Backup([string]$Id) { $script:Calls.Add("forget $Id") }
    function Get-RegState($r) { [pscustomobject]@{ Path = $r.Path; Name = $r.Name; Exists = $true; Value = $script:Now; Kind = 'DWord' } }
    function Set-RegValue($Path, $Name, $Value, $Kind) { $script:Calls.Add("set $Path") }
    function Remove-RegValue($Path, $Name) { $script:Calls.Add("remove $Path") }
    $OtherAccountWhy = 'another account'; $script:LangCode = 'es'; $script:SecureOk = $true
    $script:Mine = @{ Id = 'mine'; Name = 'mine'; PerUser = $true; Reg = @(@{ Path = 'HKCU:\Software\X'; Name = 'A'; Value = 1; Kind = 'DWord' }) }
    $script:Pc = @{ Id = 'pc'; Name = 'pc'; Reg = @(@{ Path = 'HKLM:\SOFTWARE\X'; Name = 'A'; Value = 1; Kind = 'DWord' }) }
}

Describe 'The account of this desktop' {
    It 'is nobody else when it is the same one, or when nobody is signed in' {
        Get-OtherAccount 'PC\ana' 'pc\Ana' | Should -Be ''
        Get-OtherAccount '' 'NT AUTHORITY\SYSTEM' | Should -Be ''
    }
    It 'is another one when an administrator or the hidden account of Windows opened the panel' {
        Get-OtherAccount 'PC\ana' 'PC\ADMIN_ana' | Should -Be 'PC\ana'
        Get-OtherAccount 'NOPC\ana' ([Security.Principal.WindowsIdentity]::GetCurrent().Name) | Should -Be 'NOPC\ana'
    }
    It 'compares the identifier when the names are written in another way' {
        Get-OtherAccount 'SYSTEM' 'NT AUTHORITY\SYSTEM' | Should -Be ''
    }
}

Describe 'Tweaks with another account' {
    BeforeEach { $script:Calls = [Collections.Generic.List[string]]::new(); $script:FakeBackup = $null; $script:Now = 1; $script:OtherAccount = 'PC\ana' }
    AfterAll { $script:OtherAccount = '' }

    It 'does not say that one of a single account is applied, and says it of one of the whole PC' {
        Test-Tweak $script:Mine | Should -BeNullOrEmpty
        Test-Tweak $script:Pc | Should -BeTrue
        @(Get-TweakDiff $script:Mine $false).Count | Should -Be 0
    }
    It 'neither applies nor undoes it, and keeps its undo copy' {
        $script:Now = 0
        { Invoke-ApplyTweak $script:Mine } | Should -Throw 'another account'
        $script:FakeBackup = [pscustomobject]@{ Reg = @([pscustomobject]@{ Path = 'HKCU:\Software\X'; Name = 'A'; Exists = $true; Value = 0; Kind = 'DWord' }); Svc = @(); Task = @() }
        { Invoke-RevertTweak $script:Mine } | Should -Throw 'another account'
        $script:Calls.Count | Should -Be 0
    }
    It 'counts it as failed in a list, and the rest goes on' {
        $script:Now = 0
        [void](Invoke-Tweaks @($script:Mine, $script:Pc) 'Apply')
        $script:LastTweakFail | Should -Be 1
        $script:Calls | Should -Be @('save pc', 'set HKLM:\SOFTWARE\X')
    }
    It 'asks for the apps of whoever is at the desktop, and does not take an error for "no apps"' {
        function Get-AppxPackage { param($User, $ErrorAction) $script:Asked = $User; if ($User -eq 'PC\nobody') { throw 'no such account' }; [pscustomobject]@{ Name = 'Some.App' } }
        Get-AppNames | Should -Be 'Some.App'
        $script:Asked | Should -Be 'PC\ana'
        $script:OtherAccount = 'PC\nobody'; $script:AppxNames = $null
        { Get-DebloatPresent @('Some.*') } | Should -Throw 'no such account'
    }
    It 'applies all of them with the account of the desktop' {
        $script:OtherAccount = ''; $script:Now = 0
        Invoke-ApplyTweak $script:Mine
        $script:Calls | Should -Contain 'set HKCU:\Software\X'
    }
}

Describe 'What is only of one account' {
    It 'is marked in every tweak that touches HKCU' {
        foreach ($t in Import-Tweaks $TweaksDir) {
            $f = Get-ChildItem -LiteralPath $TweaksDir -Recurse -File | Where-Object { $_.Name -in "$($t.Id).tweak.json", "$($t.Id).tweak.ps1" }
            $hkcu = [bool](Select-String -LiteralPath $f.FullName -Pattern 'HKCU:' -Quiet | Where-Object { $_ })
            if ($hkcu) { [bool]$t.PerUser | Should -BeTrue -Because $t.Id }
        }
    }
    It 'is left out of startup, the uninstaller and the cleanup' {
        $script:OtherAccount = 'PC\ana'
        try {
            foreach ($n in 'startup', 'uninstall', 'cleanup') { . (Join-Path $ToolsDir "$n\engine.ps1") }
            @($StartupSources).Count | Should -Be 3
            @($StartupSources + $UninstallRoots | Where-Object { "$($_.Path)$($_.Key)$($_.Approved)" -match 'HKCU' }).Count | Should -Be 0
            @($CleanItems | Where-Object { -not $_.Admin }).Count | Should -Be 0
            @($CleanItems).Count | Should -BeGreaterThan 3
        }
        finally { $script:OtherAccount = '' }
    }
}

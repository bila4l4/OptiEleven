# The catalog of each PC: retired tweaks, what only an older version changed, and the checks of two tweaks with code. The registry, the
# services and the tasks are a table in memory: nothing of this PC is read or changed.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    . ([scriptblock]::Create((Get-EngineCode)))
    $script:LangCode = 'es'; $script:LangStrings = $null; $script:LangPatterns = @()
    $script:Logged = New-Object System.Collections.Generic.List[string]
    function Write-Log([string]$Msg, [string]$Level = 'INFO') { $script:Logged.Add("$Level $Msg") }
    function Add-History { }
    function Set-JobStage { }
    function Sync-Store { }
    function Write-Store { }
    function Get-RegState($r) { $k = "$($r.Path)|$($r.Name)"; $e = $script:Reg.ContainsKey($k); [pscustomobject]@{ Path = $r.Path; Name = $r.Name; Exists = $e; Value = $script:Reg[$k]; Kind = $(if ($e) { 'DWord' }) } }
    function Set-RegValue($Path, $Name, $Value, $Kind) { $script:Reg["$Path|$Name"] = $Value }
    function Remove-RegValue($Path, $Name) { $script:Reg.Remove("$Path|$Name") }
    function Get-SvcState([string]$Name) { [pscustomobject]@{ Name = $Name; Start = $script:Svc[$Name]; Delayed = $false } }
    function Set-SvcStart($Name, $Start, $Delayed) { $script:Svc[$Name] = $Start }
    function Get-TaskState([string]$Task) { [pscustomobject]@{ Task = $Task; Enabled = $script:Task[$Task] -ne $false } }
    function Set-TaskEnabled($Task, $On) { $script:Task[$Task] = $On }
    $script:AllTweaks = @(Import-Tweaks $TweaksDir)
    function Get-Real([string]$Id) { $script:AllTweaks | Where-Object { $_.Id -eq $Id } }
}

Describe 'Retired tweaks' {
    BeforeEach { $script:Reg = @{}; $script:Svc = @{}; $script:Task = @{}; $script:Store = [pscustomobject]@{}; $script:Logged.Clear() }

    It 'are out of the catalog, except the ones this PC has something to undo of' {
        $live = @(Select-LiveTweaks $AllTweaks); $live.Count | Should -Be 42
        @($live | Where-Object { $_.Retired }) | Should -BeNullOrEmpty
        Save-Backup 'svc-misc' ([pscustomobject]@{ Time = 'x' })
        @(Select-LiveTweaks $AllTweaks | Where-Object { $_.Retired } | ForEach-Object { $_.Id }) | Should -Be 'svc-misc'
        Test-Tweak (Get-Real 'svc-misc') | Should -BeTrue
        (Get-Real 'svc-misc').Desc | Should -Match '^Retirado: \w'
    }
    It 'stay in the list, without a state, when they are of another account' {
        $t = @($AllTweaks | Where-Object { $_.Retired -and $_.PerUser })[0]; Save-Backup $t.Id ([pscustomobject]@{ Time = 'x' })
        $script:OtherAccount = 'PC\ana'; try { Test-Tweak $t | Should -BeNullOrEmpty; (Test-Tweak $t) -eq $false | Should -BeFalse } finally { $script:OtherAccount = '' }
        @(Select-LiveTweaks $AllTweaks | Where-Object { $_.Id -eq $t.Id }).Count | Should -Be 1
        [IO.File]::ReadAllText($CorePath) | Should -Match 'Retired -and -not \$map\.ContainsKey'   # the window tells "nothing to undo" from "not known"
    }
    It 'are undone from their backup and then leave the catalog' {
        $t = Get-Real 'wu-noreboot'; $r = @($t.Reg)[0]; $script:Reg["$($r.Path)|$($r.Name)"] = $r.Value
        Save-Backup $t.Id ([pscustomobject]@{ Time = 'x'; Reg = @([pscustomobject]@{ Path = $r.Path; Name = $r.Name; Exists = $false; Value = $null; Kind = $null }); Svc = @(); Task = @(); Custom = $null })
        [void](Invoke-Tweaks @($t) 'Revert')
        $script:Reg.Count | Should -Be 0
        @(Select-LiveTweaks $AllTweaks | Where-Object { $_.Id -eq 'wu-noreboot' }) | Should -BeNullOrEmpty
    }
    It 'are never applied: not by hand, and a profile that names them goes on without them' {
        [void](Invoke-Tweaks @(Get-Real 'perf-vbs') 'Apply')
        $script:Reg.Count | Should -Be 0; $script:Logged -match 'WARN Retirado, no se aplica' | Should -Not -BeNullOrEmpty
        $script:Logged.Clear(); $Tweaks = Select-LiveTweaks $AllTweaks
        $f = Join-Path $TestDrive 'p.json'; Export-Profile $f @('perf-vbs', 'priv-ads', 'made-up')
        Import-Profile $f | Should -Be 'priv-ads'
        @($script:Logged -match 'WARN Retirado, no se aplica').Count | Should -Be 1
    }
}

Describe 'What only an older version changed (undoOnly)' {
    BeforeEach { $script:Reg = @{}; $script:Svc = @{ WerSvc = 3; DiagTrack = 2; dmwappushservice = 3; InventorySvc = 3 }; $script:Task = @{}; $script:Store = [pscustomobject]@{}; $script:Logged.Clear() }

    It 'is not touched by applying, nor by undoing without a copy' {
        $t = Get-Real 'svc-telemetry'
        Invoke-ApplyTweak $t; $script:Svc.DiagTrack | Should -Be 4; $script:Svc.WerSvc | Should -Be 3
        @((Get-Backup $t.Id).Svc | ForEach-Object { $_.Name }) | Should -Not -Contain 'WerSvc'
        $script:Svc.WerSvc = 4; Remove-Backup $t.Id; Invoke-RevertTweak $t; $script:Svc.WerSvc | Should -Be 4
    }
    It 'comes back from the copy of that version, and the panel says so first' {
        $t = Get-Real 'svc-telemetry'; $script:Svc.WerSvc = 4; $script:Svc.DiagTrack = 4
        Save-Backup $t.Id ([pscustomobject]@{ Time = 'x'; Reg = @(); Svc = @([pscustomobject]@{ Name = 'WerSvc'; Start = 3; Delayed = $false }, [pscustomobject]@{ Name = 'DiagTrack'; Start = 2; Delayed = $false }); Task = @(); Custom = $null })
        foreach ($x in 'servicio DiagTrack', 'servicio WerSvc') { @(Get-ChangeList $t $true | ForEach-Object { $_.what }) | Should -Contain $x }   # History keeps every line, not only when there is one
        (Get-TweakDiff $t $false).Target | Should -Not -Contain 'servicio WerSvc'
        Invoke-RevertTweak $t; $script:Svc.WerSvc | Should -Be 3; $script:Svc.DiagTrack | Should -Be 2
        $script:Logged -match 'se ignora' | Should -BeNullOrEmpty
    }
}

Describe 'Windowed games' {
    It 'changes only its key of the list, and undo leaves the list as it was: <Before>' -TestCases @{ Before = 'VRROptimizeEnable=0;AutoHDREnable=1;' }, @{ Before = 'SwapEffectUpgradeEnable=0;AutoHDREnable=1;' }, @{ Before = $null } {
        param($Before)
        $k = "$($DxGlobal.Path)|$($DxGlobal.Name)"; $script:Reg = @{}; if ($Before) { $script:Reg[$k] = $Before }
        $script:Store = [pscustomobject]@{}; $t = Get-Real 'game-windowed'
        Test-Tweak $t | Should -BeFalse; Invoke-ApplyTweak $t; Test-Tweak $t | Should -BeTrue
        if ($Before) { $script:Reg[$k] | Should -Match 'AutoHDREnable=1;' }
        Invoke-RevertTweak $t
        @("$($script:Reg[$k])" -split ';' | Sort-Object) | Should -Be @("$Before" -split ';' | Sort-Object); $script:Reg.ContainsKey($k) | Should -Be ([bool]$Before)
    }
}

Describe 'OneDrive is removed only when nothing is left behind' {
    BeforeEach { $script:One = Join-Path $TestDrive ([guid]::NewGuid()); New-Item -ItemType Directory -Path "$One\sub" -Force | Out-Null; Set-Content -LiteralPath "$One\sub\a.txt" -Value x }

    It 'goes on when every file is here and the known folders are outside' { Get-OneDriveBlock @($One, $null, "$One\nothing") @('C:\Users\x\Desktop', "${One}2\Desktop") | Should -Be '' }
    It 'stops when Desktop, Documents or Pictures are inside its folder' { Get-OneDriveBlock @("$One\") @("$One\Desktop") | Should -Match 'dentro de OneDrive' }
    It 'stops when a file is only in the cloud' {
        [IO.File]::SetAttributes("$One\sub\a.txt", [IO.FileAttributes]::Offline)
        Get-OneDriveBlock @($One) @() | Should -Match 'solo están en la nube'
    }
    It 'is asked before anything is closed or uninstalled' {
        $x = [IO.File]::ReadAllText((Join-Path $TweaksDir 'Apps\app-onedrive.tweak.ps1'))
        $x.IndexOf('if ($why) { throw $why }') | Should -BeGreaterThan 0
        $x.IndexOf('if ($why) { throw $why }') | Should -BeLessThan $x.IndexOf('Stop-Process')
    }
}

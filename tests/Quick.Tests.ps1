# What the window of the clock icon asks for (OptiEleven\Quick.ps1), with fake engines: nothing is measured, closed or deleted here.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    . (Join-Path $AppDir 'Quick.ps1')
    function T([string]$Text) { $Text }
    function Write-Log { }
    function Add-History { }
    function Set-JobStage([string]$Text, [double]$Fraction) { $script:Stages += $Text }
    function Format-Size($n) { "$n B" }
}

Describe 'What the window of the icon asks for' {
    It 'every mode of the panel, of the task and of here is the same list, and its engines exist' {
        $core = [IO.File]::ReadAllText($CorePath, [Text.Encoding]::UTF8); $admin = [IO.File]::ReadAllText((Join-Path (Split-Path $AppDir) 'launcher\Admin.cs'))
        $panel = @([regex]::Matches([regex]::Match($core, 'ValidateSet\(([^)]+)\)\] \[string\]\$QuickBoost').Groups[1].Value, "'(\w+)'") | ForEach-Object { $_.Groups[1].Value } | Sort-Object)
        @([regex]::Match($admin, '-QuickBoost" \? "([a-z|]+)"').Groups[1].Value -split '\|' | Sort-Object) | Should -Be $panel
        @($QuickEngines.Keys | Sort-Object) | Should -Be $panel
        foreach ($e in $QuickEngines.Values | ForEach-Object { $_ }) { Test-Path -LiteralPath (Join-Path $QuickTools "$e.ps1") | Should -BeTrue -Because $e }
    }
    It 'measures each thing on its own, and one that fails counts as nothing' {
        $CleanItems = @(@{ Id = 'a'; Icon = 'x'; Name = 'A'; Desc = 'd'; On = $true; Paths = { 'one', 'two' } }, @{ Id = 'b'; Icon = 'x'; Name = 'B'; Desc = 'd'; On = $false; Size = { 7 } }, @{ Id = 'c'; Icon = 'x'; Name = 'C'; Desc = 'd'; On = $true; Paths = { throw 'no' } })
        function Get-PathBytes([string]$Path, [switch]$Old) { 50 }
        $r = Get-QuickSizes; @($r | ForEach-Object { "$($_.Id) $($_.Bytes) $($_.On)" }) | Should -Be 'a 100 True', 'b 7 False', 'c 0 True'
    }
    It 'cleans only what is in the table' {
        $CleanItems = @(@{ Id = 'a' }, @{ Id = 'b' }); $script:Got = $null
        function Get-CleanWork([object[]]$Items) { $script:Got = @($Items | ForEach-Object { $_.Id }); @{ A = 1; P = @{ Bytes = 9; Notes = @() } } }
        $CleanJobWork = { }
        (Invoke-Quick 'clean' @() @('b', 'C:\Windows', '')).Disk | Should -Be 9; $script:Got | Should -Be 'b'
        $script:Got = $null; (Invoke-Quick 'clean' @() @('nothing')).Disk | Should -Be 0; $script:Got | Should -BeNullOrEmpty
    }
    It 'a game session takes the services the user marked in the panel, or the usual ones' {
        $BoostServices = @(@{ Name = 'one'; On = $true }, @{ Name = 'two'; On = $false }, @{ Name = 'three'; On = $true })
        function Get-BoostChoice { @{ two = $true; three = $false } }
        function Invoke-Boost([string[]]$Apps, [string[]]$Services, [bool]$Power) { $script:Got = "$Apps|$Services|$Power"; [pscustomobject]@{ Ram = 5; Apps = 1 } }
        (Invoke-Quick 'game' @('Discord') @()).Ram | Should -Be 5; $script:Got | Should -Be 'Discord|one two|True'
    }
    It 'tells the worst first, and leaves the list of startup apps to its own view' {
        function Invoke-PcScan($P) { & $P.Say 0; @{ Crashes = $null } }
        function Get-AppxPackage { }
        function Test-Tweak { throw 'no' }
        $Tweaks = @(@{ Id = 't'; Presets = @('R') }); $script:Stages = @()
        function Get-CheckFindings { foreach ($x in @('no-odd', 'ok', ''), @('junk', 'fix', ''), @('startup:App', 'fix', ''), @('space', 'info', 'warn'), @('threats', 'fix', 'bad')) { [pscustomobject]@{ Key = $x[0]; Kind = $x[1]; Level = $x[2]; Icon = 'i'; Title = $x[0]; Text = ''; Page = $null } } }
        @(Get-QuickCheck | ForEach-Object { $_.Key }) | Should -Be 'threats', 'space', 'junk', 'no-odd'
        $script:Stages | Should -Be 'Buscando virus con Defender'
    }
}

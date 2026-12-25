# Game session: how the apps are closed. The processes are made up: nothing of this PC is closed.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $tk = $null; $er = $null
    $ast = [Management.Automation.Language.Parser]::ParseFile((Join-Path $ToolsDir 'booster\engine.ps1'), [ref]$tk, [ref]$er)
    foreach ($n in 'Stop-BoostApps', 'Invoke-FreeMemory') { . ([scriptblock]::Create($ast.Find({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq $n }, $true).Extent.Text)) }
    function New-FakeApp([int]$Id, [string]$Name, [int]$Window, [bool]$Obeys) {
        [pscustomobject]@{ Id = $Id; Name = $Name; MainWindowHandle = $Window; Obeys = $Obeys } |
            Add-Member -PassThru ScriptMethod CloseMainWindow { $script:Did += "ask $($this.Name)"; if ($this.Obeys) { $script:Procs = @($script:Procs | Where-Object Id -ne $this.Id) }; $true }
    }
    function Get-Process([string[]]$Name, [int[]]$Id) { $script:Procs | Where-Object { ($Name -and $Name -contains $_.Name) -or ($Id -and $Id -contains $_.Id) } }
    function Stop-Process { param([Parameter(ValueFromPipeline)]$InputObject, [switch]$Force) process { $script:Did += "force $($InputObject.Name)" } }
}

Describe 'Closing the apps of a session' {
    BeforeEach { $script:Did = @() }

    It 'asks the ones with a window, and forces only what is still there' {
        $script:Procs = @((New-FakeApp 1 'chat' 5 $true), (New-FakeApp 2 'stuck' 6 $false), (New-FakeApp 3 'tray' 0 $false), (New-FakeApp 4 'other' 7 $true))
        Stop-BoostApps @('chat', 'stuck', 'tray') 1
        $script:Did | Should -Be 'ask chat', 'ask stuck', 'force stuck', 'force tray'
    }
    It 'does not wait when every app obeys or none has a window' {
        $script:Procs = @((New-FakeApp 1 'chat' 5 $true), (New-FakeApp 3 'tray' 0 $false))
        (Measure-Command { Stop-BoostApps @('chat', 'tray') 30 }).TotalSeconds | Should -BeLessThan 5
        $script:Did | Should -Be 'ask chat', 'force tray'
    }
}

Describe 'Freeing memory' {
    It 'trims the programs and does nothing else: no standby purge, no DNS' {
        function Get-FreeRam { $script:Free }
        function Invoke-TrimWorkingSets { $script:Free += 100; 7 }
        $script:Free = [double]1000; $r = Invoke-FreeMemory
        $r.Trimmed | Should -Be 7; $r.Ram | Should -Be 100
        (Get-Command Invoke-FreeMemory).Definition | Should -Not -Match 'ipconfig|Standby\w*\('
    }
}

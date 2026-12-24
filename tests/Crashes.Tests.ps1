# Crashes and restarts: what the report says for made-up events. The event log itself is only read in the last test.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $tk = $null; $er = $null
    $ast = [Management.Automation.Language.Parser]::ParseFile((Join-Path $ToolsDir 'crashes\tool.ps1'), [ref]$tk, [ref]$er)
    if ($er.Count) { throw "tool.ps1 does not parse: $($er[0].Message)" }
    $defs = @($ast.EndBlock.Statements | Where-Object { $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $_.Name -in 'Read-CrashEvents', 'Get-StopHint', 'Get-ModuleHint', 'Get-CrashReport', 'Get-CrashText' })
    $defs.Count | Should -Be 5
    . ([scriptblock]::Create(($defs | ForEach-Object { $_.Extent.Text }) -join "`n`n"))
    function T($s) { $s }
    $script:T0 = [datetime]'2026-12-20T21:00:00'
    function New-Event([string]$Kind, [object[]]$Values, [int]$Minutes = 0) { [pscustomobject]@{ Kind = $Kind; Time = $script:T0.AddMinutes($Minutes); Values = $Values } }
}

Describe 'Crashes: the PC' {
    It 'a blue screen and the restart after it are one thing, not two' {
        $r = @(Get-CrashReport @((New-Event 'power' @(0x116, 0, 0, 0, 0, 0, [uint64]0) 2), (New-Event 'blue' @('0x00000116 (0xffff, 0x0, 0x0, 0x0)', 'x', 'y') 3)))
        $r.Count | Should -Be 1
        $r[0].Kind | Should -Be 'blue'; $r[0].Count | Should -Be 1
        $r[0].Title | Should -Match '0x116$'; $r[0].Text | Should -Match 'gráfica'
    }
    It 'a restart that carries a code counts as a blue screen even without its own event' {
        $r = @(Get-CrashReport @((New-Event 'power' @(0x124, 0, 0, 0, 0, 0, [uint64]0))))
        $r.Count | Should -Be 1; $r[0].Title | Should -Match '0x124$'; $r[0].Text | Should -Match 'overclock'
    }
    It 'an unknown code is shown with no guess' { @(Get-CrashReport @((New-Event 'blue' @('0x000000ff (0)'))))[0].Text | Should -Match 'Busca ese código' }
    It 'tells a sudden restart from holding the button' {
        $r = @(Get-CrashReport @((New-Event 'power' @(0, 0, 0, 0, 0, 0, [uint64]0)), (New-Event 'power' @(0, 0, 0, 0, 0, 0, [uint64]133500000000000000) 60), (New-Event 'power' @(0) 90)))
        ($r | Where-Object Kind -eq 'power').Count | Should -Be 2   # also the old event with one value
        ($r | Where-Object Kind -eq 'held').Count | Should -Be 1
    }
    It 'gives the last time and how many' {
        $r = @(Get-CrashReport @((New-Event 'gpu' @() 0), (New-Event 'gpu' @() 50), (New-Event 'gpu' @() 10)))
        $r[0].Count | Should -Be 3; $r[0].Last | Should -Be $script:T0.AddMinutes(50)
    }
    It 'one single <_> event is enough to show it' -ForEach 'hardware', 'disk', 'gpu', 'memory' {
        $r = @(Get-CrashReport @((New-Event $_ @())))
        $r.Count | Should -Be 1; $r[0].Kind | Should -Be $_; $r[0].Count | Should -Be 1
    }
    It 'says nothing when there is nothing' { @(Get-CrashReport @()).Count | Should -Be 0 }
}
Describe 'Crashes: programs' {
    It 'groups by program and puts the most frequent first' {
        $r = @(Get-CrashReport @((New-Event 'app' @('a.exe', '1', 'x', 'a.exe')), (New-Event 'app' @('Game.exe', '1', 'x', 'nvwgf2umx.dll')), (New-Event 'app' @('game.exe', '1', 'x', 'nvwgf2umx.dll') 5), (New-Event 'hang' @('Slow.exe', '1'))))
        $r.Count | Should -Be 3
        $r[0].Title | Should -Be 'game'; $r[0].Count | Should -Be 2; $r[0].Text | Should -Match 'driver de la gráfica'
        ($r | Where-Object Title -eq 'Slow').Text | Should -Be 'Dejó de responder.'
        ($r | Where-Object Title -eq 'a').Text | Should -Match 'comprueba sus archivos'
    }
    It 'recognises <Module>' -ForEach @(
        @{ Module = 'atidxx64.dll'; Say = 'driver' }, @{ Module = 'igd12umd64.dll'; Say = 'driver' }, @{ Module = 'nvoglv64.dll'; Say = 'driver' }
        @{ Module = 'gameoverlayrenderer64.dll'; Say = 'superpuesta' }, @{ Module = 'DiscordHook64.dll'; Say = 'superpuesta' }
    ) { Get-ModuleHint $Module | Should -Match $Say }
    It 'does not blame a normal file' { foreach ($m in 'ntdll.dll', 'UnityPlayer.dll', 'nvapi_wrapper_of_game.dll', 'ignition.dll') { Get-ModuleHint $m | Should -Be '' } }
    It 'the report to share has no paths' {
        $rows = @(Get-CrashReport @((New-Event 'app' @('Game.exe', '1', 'x', 'UnityPlayer.dll', '1', 'x', 'c0000005', '0', '0', '0', 'C:\Users\Someone\Game.exe'))))
        $t = Get-CrashText $rows $script:T0
        $t | Should -Match 'Game x1'; $t | Should -Not -Match 'Someone|:\\'
    }
}
Describe 'Crashes: reading' {
    It 'reads the real log without administrator rights and without errors' {
        $d = Read-CrashEvents 3
        $d.Failed | Should -BeNullOrEmpty
        $d.Since | Should -BeOfType [datetime]
        { Get-CrashReport $d.Events } | Should -Not -Throw
    }
}

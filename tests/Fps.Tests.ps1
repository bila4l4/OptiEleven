# Measure FPS: the numbers on made-up recordings. PresentMon itself is not run here.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $tk = $null; $er = $null
    $ast = [Management.Automation.Language.Parser]::ParseFile((Join-Path $ToolsDir 'fps\tool.ps1'), [ref]$tk, [ref]$er)
    if ($er.Count) { throw "tool.ps1 does not parse: $($er[0].Message)" }
    $script:Pm = [IO.File]::ReadAllText((Join-Path $ToolsDir 'fps\tool.ps1'))
    $defs = @($ast.EndBlock.Statements | Where-Object { $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $_.Name -in 'Read-FrameCsv', 'Select-FrameApp', 'Get-FrameStats', 'Get-FpsChange', 'Read-FpsList', 'Save-FpsList', 'Invoke-FpsCapture' })
    $defs.Count | Should -Be 7
    . ([scriptblock]::Create(($defs | ForEach-Object { $_.Extent.Text }) -join "`n`n"))
    function New-Group([string]$Name, [int]$Id, [int]$Frames) { $t = [Collections.Generic.List[double]]::new(); for ($i = 0; $i -lt $Frames; $i++) { $t.Add(10) }; [pscustomobject]@{ Name = $Name; ProcessId = $Id; Times = $t } }
}

Describe 'Measure FPS: reading a recording' {
    It 'groups by process and swap chain, whatever the order of the columns, and skips broken rows' {
        $f = Join-Path $TestDrive 'a.csv'
        Set-Content -LiteralPath $f -Encoding ASCII -Value 'Application,ProcessID,SwapChainAddress,Runtime,msBetweenPresents',
            'game.exe,10,0x1,DXGI,16.5', 'game.exe,10,0x1,DXGI,17.5', 'game.exe,10,0x2,DXGI,100', 'dwm.exe,4,0x9,DXGI,6.9', 'game.exe,10,0x1,DXGI,0', 'game.exe,10,0x1,DXGI,NA', 'game.exe,10'
        $g = @(Read-FrameCsv $f)
        $g.Count | Should -Be 3
        $main = $g | Where-Object { $_.Times.Count -eq 2 }
        $main.Name | Should -Be 'game.exe'; $main.ProcessId | Should -Be 10
        $main.Times[0] | Should -Be 16.5   # a dot is the decimal sign, also on a Spanish Windows
    }
    It 'says which column is missing' {
        $f = Join-Path $TestDrive 'b.csv'; Set-Content -LiteralPath $f -Value 'Application,ProcessID'
        { Read-FrameCsv $f } | Should -Throw '*SwapChainAddress*'
    }
}
Describe 'Measure FPS: which process is the game' {
    It 'is the one in front, not the one that drew the most' {
        (Select-FrameApp @((New-Group 'video.exe' 1 900), (New-Group 'game.exe' 2 500)) @{ 2 = 100; 1 = 5 } 99).Name | Should -Be 'game.exe'
    }
    It 'takes the swap chain with the most frames' { (Select-FrameApp @((New-Group 'game.exe' 2 3), (New-Group 'game.exe' 2 500)) @{ 2 = 100 } 99).Times.Count | Should -Be 500 }
    It 'is nothing if the user stayed in the panel' { Select-FrameApp @((New-Group 'video.exe' 1 900)) @{ 99 = 100; 1 = 5 } 99 | Should -BeNullOrEmpty }
    It 'falls back to the one that drew the most when the window belongs to another process, never the desktop' {
        (Select-FrameApp @((New-Group 'dwm.exe' 4 9000), (New-Group 'store.exe' 3 500)) @{ 7 = 100 } 99).Name | Should -Be 'store.exe'
    }
    It 'is nothing without frames' { Select-FrameApp @() @{ 7 = 100 } 99 | Should -BeNullOrEmpty }
}
Describe 'Measure FPS: the numbers' {
    It 'averages by time, not by frame, and the 1% low is that of the slowest frames' {
        $s = Get-FrameStats (@(10.0) * 198 + @(50.0, 30.0))   # 2.06 s, 200 frames; slowest 1%: 50 and 30 ms
        $s.Fps | Should -Be 97.1
        $s.Low | Should -Be 25
        $s.Frames | Should -Be 200
    }
    It 'under 3% is the same' {
        (Get-FpsChange 102 100).Verdict | Should -Be 'same'
        (Get-FpsChange 110 100).Verdict | Should -Be 'better'
        (Get-FpsChange 90 100).Percent | Should -Be -10
        (Get-FpsChange 90 100).Verdict | Should -Be 'worse'
        Get-FpsChange 90 0 | Should -BeNullOrEmpty
    }
}
Describe 'Measure FPS: the saved list' {
    It 'keeps one, several and none' {
        $f = Join-Path $TestDrive 'fps.json'
        @(Read-FpsList $f).Count | Should -Be 0
        $m = [pscustomobject]@{ Time = '2026-12-24T01:00:00'; Game = 'game.exe'; Fps = 97.1; Low = 25; Seconds = 60; Tweaks = 12 }
        Save-FpsList $f @($m); $r = @(Read-FpsList $f); $r.Count | Should -Be 1; $r[0].Fps | Should -Be 97.1; $r[0].Tweaks | Should -Be 12
        Save-FpsList $f @($m, $m); @(Read-FpsList $f).Count | Should -Be 2
        Save-FpsList $f @(); @(Read-FpsList $f).Count | Should -Be 0
    }
}
Describe 'Measure FPS: PresentMon' {
    It 'is a fixed version from its own repository, with its hash' {
        $script:Pm | Should -Match "Url  = 'https://github\.com/GameTechDev/PresentMon/releases/download/v[\d.]+/"
        $script:Pm | Should -Match "Hash = '[0-9a-f]{64}'"
    }
    It 'a download that is not the expected file is deleted and never run' {
        Mock Invoke-WebRequest { Set-Content -LiteralPath $OutFile 'something else' }
        $exe = Join-Path $TestDrive 'pm.exe'
        $r = Invoke-FpsCapture @{ Exe = $exe; Url = 'https://example.invalid/x'; Hash = ('0' * 64); Csv = (Join-Path $TestDrive 'x.csv'); Delay = 0; Seconds = 1; Own = $PID } @{ Stage = ''; Left = 0; Cancel = $false }
        $r.Error | Should -Be 'hash'
        Test-Path $exe | Should -BeFalse; Test-Path "$exe.new" | Should -BeFalse
    }
}
Describe 'Measure FPS: permissions' {
    It 'asks for administrator rights before recording' {
        $i = $script:Pm.IndexOf('function Start-FpsCapture'); $i | Should -BeGreaterThan 0
        $body = $script:Pm.Substring($i, $script:Pm.IndexOf('function Complete-FpsCapture') - $i)
        $body.IndexOf('Confirm-Admin') | Should -BeGreaterThan 0
        $body.IndexOf('Confirm-Admin') | Should -BeLessThan $body.IndexOf('Start-Bg')
    }
}

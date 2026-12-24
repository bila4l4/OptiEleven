# Measure FPS: the numbers on made-up recordings. PresentMon itself is not run here.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $tk = $null; $er = $null
    $ast = [Management.Automation.Language.Parser]::ParseFile((Join-Path $ToolsDir 'fps\tool.ps1'), [ref]$tk, [ref]$er)
    if ($er.Count) { throw "tool.ps1 does not parse: $($er[0].Message)" }
    $script:Pm = [IO.File]::ReadAllText((Join-Path $ToolsDir 'fps\tool.ps1'))
    $defs = @($ast.EndBlock.Statements | Where-Object { $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $_.Name -in 'Read-FrameCsv', 'Select-FrameApp', 'Get-FrameStats', 'Get-FpsLimit', 'Get-FpsLimitText', 'Get-CpuTimes', 'Get-BusyApps', 'Get-BusyText', 'Get-FpsChange', 'Read-FpsList', 'Save-FpsList', 'Invoke-FpsCapture', 'Add-LoadSample', 'Get-LoadText' })
    $defs.Count | Should -Be 14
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
    It 'adds up the time of the graphics card, and has none when the recording has no such column' {
        $f = Join-Path $TestDrive 'c.csv'
        Set-Content -LiteralPath $f -Encoding ASCII -Value 'Application,ProcessID,SwapChainAddress,msBetweenPresents,msGPUActive', 'game.exe,10,0x1,10,9.5', 'game.exe,10,0x1,10,NA', 'game.exe,10,0x1,10,8.5'
        (Read-FrameCsv $f)[0].Gpu | Should -Be 18
        Set-Content -LiteralPath $f -Encoding ASCII -Value 'Application,ProcessID,SwapChainAddress,msBetweenPresents', 'game.exe,10,0x1,10'
        (Read-FrameCsv $f)[0].Gpu | Should -Be 0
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
    It 'what holds it back: <Case>' -ForEach @(
        @{ Case = 'the card is always busy'; Gpu = 97; Fps = 71; Hz = 144; Is = 'gpu' }
        @{ Case = 'busy card at the refresh rate: still the card'; Gpu = 95; Fps = 60; Hz = 60; Is = 'gpu' }
        @{ Case = 'at the refresh rate with a card to spare'; Gpu = 40; Fps = 59.9; Hz = 60; Is = 'cap' }
        @{ Case = 'a card to spare'; Gpu = 55; Fps = 110; Hz = 144; Is = 'cpu' }
        @{ Case = 'in between'; Gpu = 85; Fps = 110; Hz = 144; Is = 'even' }
        @{ Case = 'no data is not an idle card'; Gpu = 0; Fps = 110; Hz = 144; Is = '' }
    ) {
        Get-FpsLimit $Gpu $Fps @($Hz, 0) | Should -Be $Is
        function T([string]$Text) { $Text }
        $short = Get-FpsLimitText $Is $Gpu; $long = Get-FpsLimitText $Is $Gpu -Tip
        if ($Is) { $short | Should -Match "$Gpu%"; $long.Length | Should -BeGreaterThan $short.Length } else { "$short$long" | Should -Be '' }
    }
    It 'under 3% is the same' {
        (Get-FpsChange 102 100).Verdict | Should -Be 'same'
        (Get-FpsChange 110 100).Verdict | Should -Be 'better'
        (Get-FpsChange 90 100).Percent | Should -Be -10
        (Get-FpsChange 90 100).Verdict | Should -Be 'worse'
        Get-FpsChange 90 0 | Should -BeNullOrEmpty
    }
}
Describe 'Measure FPS: other programs' {
    It 'lists the three that used the most processor, without the game, the panel nor what Windows needs' {
        $before = @{ '1|chrome.exe' = 100; '2|chrome.exe' = 10; '3|game.exe' = 5; '4|dwm.exe' = 0; '5|Discord.exe' = 50; '99|OptiEleven.exe' = 0; '6|idle.exe' = 7; '8|gone.exe' = 9; '9|c.exe' = 1 }
        # 60 s on 8 cores are 480 s of processor
        $after = @{ '1|chrome.exe' = 160; '2|chrome.exe' = 22; '3|game.exe' = 305; '4|dwm.exe' = 90; '5|Discord.exe' = 64.4; '99|OptiEleven.exe' = 200; '6|idle.exe' = 7.5; '7|MsMpEng.exe' = 48; '9|c.exe' = 11.6 }
        $r = @(Get-BusyApps $before $after 60 8 'game.exe' 99)
        ($r | ForEach-Object { "$($_.Name) $($_.Percent)" }) -join ',' | Should -Be 'chrome.exe 15,MsMpEng.exe 10,Discord.exe 3'
        @(Get-BusyApps $before $before 60 8 'game.exe' 99).Count | Should -Be 0
    }
    It 'says them in one line, also after saving, and nothing when there are none' {
        function T($s) { $s }
        $f = Join-Path $TestDrive 'busy.json'
        foreach ($n in 1, 2) {
            $busy = @([pscustomobject]@{ Name = 'chrome.exe'; Percent = 15 }, [pscustomobject]@{ Name = 'MsMpEng.exe'; Percent = 10 }) | Select-Object -First $n
            Save-FpsList $f @([pscustomobject]@{ Time = '2026-12-24T01:00:00'; Game = 'game.exe'; Fps = 97.1; Low = 25; Busy = @($busy) })
            $t = Get-BusyText (Read-FpsList $f)[0].Busy
            $t | Should -Match 'chrome 15%'; $t | Should -Not -Match '\.exe'; ($t -match '10%') | Should -Be ($n -eq 2)
        }
        Get-BusyText @() | Should -Be ''; Get-BusyText $null | Should -Be ''; Get-BusyText @($null) | Should -Be ''
    }
    It 'reads the processor time of this PC, protected programs too' {
        $t = Get-CpuTimes; $t.Count | Should -BeGreaterThan 20
        @($t.Keys | Where-Object { $_ -like "$PID|*" }).Count | Should -Be 1
    }
}
Describe 'Measure FPS: memory and heat' {
    BeforeAll { function T($s) { $s } }
    It 'says nothing when all is well, nor in a measurement saved by an older version' {
        Get-LoadText ([pscustomobject]@{ Vram = 80; VramGb = 8; FreeGb = 9.5; Temp = 71 }) | Should -Be ''
        Get-LoadText ([pscustomobject]@{ Vram = $null; VramGb = $null; FreeGb = $null; Temp = $null }) | Should -Be ''
        Get-LoadText ([pscustomobject]@{ Fps = 60 }) | Should -Be ''
    }
    It 'warns of a full card, of no RAM left and of a hot card, one per line' {
        $t = Get-LoadText ([pscustomobject]@{ Vram = 98; VramGb = 8; FreeGb = 0.4; Temp = 88.2 })
        @($t -split "`n").Count | Should -Be 3; $t | Should -Match '98% de 8 GB'; $t | Should -Match '88 '
    }
    It 'keeps the worst of several samples' {
        $script:n = 0; $gb = 1GB
        function Test-OwnCard($Name) { $Name -like 'GeForce*' }
        function Get-FreeRam { @(6, 0.5, 3)[$script:n] * 1GB }
        function Get-CimInstance { [pscustomobject]@{ DedicatedUsage = @(4, 7.9, 5)[$script:n] * 1GB } }
        $src = (Get-Item function:Add-LoadSample).ScriptBlock.ToString().Replace('[GP.Gpu]::Read()', '(Get-FakeCard)')
        function Get-FakeCard { [pscustomobject]@{ Name = 'Radeon(TM) Graphics'; Luid = 'a'; Memory = 1GB; Temperature = 99 }; [pscustomobject]@{ Name = 'GeForce RTX'; Luid = 'b'; Memory = 8GB; Temperature = @(60, 80, 75)[$script:n] } }
        $l = @{}; foreach ($i in 0..2) { $script:n = $i; & ([scriptblock]::Create($src)) $l }
        $l.Vram | Should -Be 99; $l.VramGb | Should -Be 8; $l.FreeGb | Should -Be 0.5; $l.Temp | Should -Be 80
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

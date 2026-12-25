# The window must keep answering: what changes the PC runs in a job (OptiEleven.ps1 -PanelJob), never on the window thread.
# The job is run for real on a copy of the app in TestDrive whose data folders are in TestDrive too, with one test key in HKCU.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $script:Text = [IO.File]::ReadAllText($CorePath, [Text.Encoding]::UTF8)
    $script:Key = 'HKCU:\Software\OptiElevenJobTest'
    $script:App = Join-Path $TestDrive 'app'; $script:Data = Join-Path $TestDrive 'data'; $script:Sec = Join-Path $TestDrive 'secure'
    New-Item -ItemType Directory -Path $script:Data, $script:Sec -Force | Out-Null
    Copy-Item $AppDir $script:App -Recurse
    Get-ChildItem (Join-Path $script:App 'tools\tweaks') -Recurse -File | Remove-Item
    $real = "Join-Path ([Environment]::GetFolderPath('CommonApplicationData')) 'OptiEleven'"
    if (-not $script:Text.Contains($real)) { throw 'the data folder line changed: this test must not write to the real one' }
    $script:Core = Join-Path $script:App 'OptiEleven.ps1'
    [IO.File]::WriteAllText($script:Core, $script:Text.Replace($real, "'$($script:Data)'"), [Text.UTF8Encoding]::new($true))
    [IO.File]::WriteAllText((Join-Path $script:App 'tools\tweaks\t.tweak.json'), (@{ id = 'job-test'; kind = 'tweak'; category = 'Interfaz'; order = 1; name = 'Job test'; summary = 'x'; risk = 'safe'; presets = @('recommended'); reversible = $true; undo = 'x'; reboot = $true
        actions = @(@{ registry = $script:Key; name = 'v'; value = 5; type = 'DWord' }) } | ConvertTo-Json -Depth 5))
    function Invoke-Job([string]$Do, [hashtable]$Params = @{}, [string[]]$Engines = @()) {
        $P = [hashtable]::Synchronized(@{ Log = [Collections.Concurrent.ConcurrentQueue[string]]::new(); Detail = ''; Fraction = 0.0 })
        $job = @{ Do = $Do; Params = $Params; Engines = $Engines; Progress = $P; Root = $script:Data; Secure = $script:Sec; BackupFile = (Join-Path $script:Sec 'backup.json'); SecureOk = $true; OldSecureNote = '' }
        $ps = [powershell]::Create()
        try {
            [void]$ps.AddScript('param($s, $j) Set-ExecutionPolicy Bypass -Scope Process -Force; & $s -PanelJob $j').AddArgument($script:Core).AddArgument($job)
            $r = @($ps.Invoke())
            [pscustomobject]@{ Result = $r | Select-Object -Last 1; Count = $r.Count; P = $P; Log = $P.Log.ToArray() -join "`n"; Errors = $ps.Streams.Error.Count }
        }
        finally { $ps.Dispose() }
    }
}
AfterAll { Remove-Item -LiteralPath $script:Key -Recurse -Force -ErrorAction SilentlyContinue }

Describe 'Jobs of the panel' {
    It 'loads the engine, passes the parameters, returns one result and sends the log to the window' {
        $e = Join-Path $TestDrive 'engine.ps1'
        Set-Content -LiteralPath $e -Value 'function Test-It([int]$N, [string[]]$Names) { Set-JobStage "stage" 0.5; Write-Log "hello $N" "OK"; [pscustomobject]@{ Sum = $N + $Names.Count; Secure = $script:Secure } }'
        $r = Invoke-Job 'Test-It' @{ N = 3; Names = @('a', 'b') } @($e)
        $r.Count | Should -Be 1
        $r.Result.Sum | Should -Be 5
        $r.Result.Secure | Should -Be $script:Sec
        $r.Log | Should -Match 'OK    hello 3'
        $r.P.Detail | Should -Be 'hello 3'
        $r.P.Fraction | Should -Be 0.5
        Get-Content (Join-Path $script:Data 'panel.log') -Raw | Should -Match 'hello 3'
    }
    It 'applies and reverts tweaks by id, with their backup in the folder of the panel' {
        New-Item -Path $script:Key -Force | Out-Null; Set-ItemProperty -LiteralPath $script:Key -Name v -Value 1 -Type DWord
        $r = Invoke-Job 'Invoke-TweakChanges' @{ Apply = @('job-test'); Revert = @() }
        $r.Result.Fails | Should -Be 0; $r.Result.Reboot | Should -BeTrue; $r.Count | Should -Be 1
        (Get-ItemProperty $script:Key).v | Should -Be 5
        Get-Content (Join-Path $script:Sec 'backup.json') -Raw | Should -Match 'job-test'
        $r = Invoke-Job 'Invoke-TweakChanges' @{ Apply = @(); Revert = @('job-test') }
        $r.Result.Fails | Should -Be 0
        (Get-ItemProperty $script:Key).v | Should -Be 1
    }
    It 'fixes a plan of Check my PC with the engines it names, and gives each step back' {
        New-Item -Path $script:Key -Force | Out-Null; Set-ItemProperty -LiteralPath $script:Key -Name v -Value 1 -Type DWord
        $plan = @(@{ Id = 'tweaks'; Tweaks = @('job-test') }, @{ Id = 'startup'; Approved = 'HKCU:\none'; Name = 'none' }, @{ Id = 'format-c' })
        $r = Invoke-Job 'Invoke-CheckAll' @{ Plan = $plan } @('startup', 'cleanup', 'filecheck', 'check' | ForEach-Object { Join-Path $script:App "tools\$_\engine.ps1" })
        @($r.Result.Steps | ForEach-Object { "$($_.Id) $($_.Ok)" }) | Should -Be @('startup False', 'tweaks True')
        (Get-ItemProperty $script:Key).v | Should -Be 5; $r.Log | Should -Match 'format-c'
    }
}

Describe 'The window thread does no slow work' {
    It 'the window code only reaches these commands through a job' {
        $slow = 'Invoke-Tweaks', 'New-RestorePoint', 'Checkpoint-Computer', 'Restart-Explorer', 'Stop-Service', 'Start-Service', 'Set-DnsClientServerAddress', 'Invoke-TrimWorkingSets', 'Invoke-StandbyPurge',
            'Invoke-FreeMemory', 'Start-BoostSession', 'Stop-BoostSession', 'Invoke-Boost', 'Set-DnsServers', 'Invoke-TweakChanges'
        $ui = $script:Text.IndexOf('# ============================================================ UI')
        $files = @(@{ N = 'core'; T = $script:Text.Substring($ui) }) + @(Get-ChildItem $ToolsDir -Filter tool.ps1 -Recurse | ForEach-Object { @{ N = $_.Directory.Name; T = [IO.File]::ReadAllText($_.FullName, [Text.Encoding]::UTF8) } })
        $bad = foreach ($f in $files) {
            $tk = $null; $er = $null
            $ast = [Management.Automation.Language.Parser]::ParseInput($f.T, [ref]$tk, [ref]$er)
            $er.Count | Should -Be 0 -Because $f.N
            $ast.FindAll({ param($a) $a -is [Management.Automation.Language.CommandAst] -and $slow -contains $a.GetCommandName() }, $true) | ForEach-Object { "$($f.N): $_" }
        }
        $bad | Should -BeNullOrEmpty
    }
    It 'the engines have no window code, and the engine of every job exists' {
        foreach ($t in 'booster', 'cleanup', 'network') { [IO.File]::ReadAllText((Join-Path $ToolsDir "$t\engine.ps1")) | Should -Not -Match '\$window|MessageBox|Update-Ui|Set-Busy|Show-Working' }
    }
    It 'the panel can not be closed in the middle of a job' {
        $script:Text | Should -Match 'if \(\$script:PanelJobNow\) \{[^}]*\$e\.Cancel = \$true'
    }
}

Describe 'Color of the left panel' {
    It 'stays when the window is disabled while it works (the template of Windows paints a disabled list white)' {
        foreach ($m in [regex]::Matches($script:Text, '<ListBox [^>]+>')) { $m.Value | Should -Match 'Template="\{StaticResource PlainList\}"' }
        $t = [regex]::Match($script:Text, '(?s)<ControlTemplate x:Key="PlainList".+?</ControlTemplate>').Value
        $t | Should -Not -BeNullOrEmpty
        Add-Type -AssemblyName PresentationFramework
        $xaml = '<Grid xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" Background="#202020" Width="60" Height="60"><Grid.Resources>' + $t + '</Grid.Resources><ListBox Template="{StaticResource PlainList}" Background="Transparent" BorderThickness="0" IsEnabled="False"/></Grid>'
        $rs = [runspacefactory]::CreateRunspace(); $rs.ApartmentState = 'STA'; $rs.Open()   # WPF needs it
        $ps = [powershell]::Create(); $ps.Runspace = $rs
        try {
            $px = $ps.AddScript({ param($x) $g = [Windows.Markup.XamlReader]::Parse($x); $s = [Windows.Size]::new(60, 60); $g.Measure($s); $g.Arrange([Windows.Rect]::new($s)); $g.UpdateLayout()
                $b = [Windows.Media.Imaging.RenderTargetBitmap]::new(60, 60, 96, 96, [Windows.Media.PixelFormats]::Pbgra32); $b.Render($g); $p = [byte[]]::new(4); $b.CopyPixels([Windows.Int32Rect]::new(30, 30, 1, 1), $p, 4, 0); $p[2] }).AddArgument($xaml).Invoke()
            $ps.Streams.Error | Should -BeNullOrEmpty
            $px[0] | Should -Be 0x20
        }
        finally { $ps.Dispose(); $rs.Dispose() }
    }
}

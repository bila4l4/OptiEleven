# The icon next to the clock (launcher\Tray.cs, TrayWindow.cs), the boost it asks for and how an update gets it out of the way.
# The program is compiled here and run from TestDrive, with its data folder there too. Nothing is closed or cleaned: the boost runs with fakes.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    . (Join-Path $AppDir 'Update.ps1')
    . (Join-Path $AppDir 'Desktop.ps1')
    $script:OEDataDir = Join-Path $TestDrive 'data'; $script:OELogFile = Join-Path $TestDrive 'data\update.log'
    $repo = Split-Path $AppDir -Parent
    $script:Core = [IO.File]::ReadAllText($CorePath, [Text.Encoding]::UTF8)
    $script:Src = @('Tray.cs', 'TrayWindow.cs', 'TrayViews.cs', 'TrayCore.cs') | ForEach-Object { [IO.File]::ReadAllText((Join-Path $repo "launcher\$_"), [Text.Encoding]::UTF8) }
    $gp = Join-Path $TestDrive 'gp.cs'
    [IO.File]::WriteAllText($gp, [regex]::Match($script:Core, "(?s)\$GpSource = @'\r?\n(.+?)\r?\n'@").Groups[1].Value, [Text.UTF8Encoding]::new($true))
    $net = Join-Path $env:windir 'Microsoft.NET\Framework64\v4.0.30319'
    $script:Exe = Join-Path $TestDrive 'OptiEleven-Tray.exe'
    $refs = 'System.Windows.Forms.dll', 'System.Drawing.dll', 'System.Web.Extensions.dll', 'System.Xaml.dll', "$net\WPF\WindowsBase.dll", "$net\WPF\PresentationCore.dll", "$net\WPF\PresentationFramework.dll" | ForEach-Object { "/r:$_" }
    $log = & "$net\csc.exe" /nologo /target:winexe "/out:$($script:Exe)" "/win32manifest:$repo\launcher\tray.manifest" @refs "$repo\launcher\Tray.cs" "$repo\launcher\TrayWindow.cs" "$repo\launcher\TrayViews.cs" "$repo\launcher\TrayCore.cs" "$repo\launcher\One.cs" "$repo\launcher\Words.cs" "$repo\launcher\Admin.cs" $gp
    if ($LASTEXITCODE) { throw "$log" }
    $asm = [Reflection.Assembly]::Load([IO.File]::ReadAllBytes($script:Exe))
    $script:Tray = $asm.GetType('Tray'); $script:Win = $asm.GetType('BoostWindow'); $script:Words = $asm.GetType('Words')
    $script:En = [IO.File]::ReadAllText((Join-Path $AppDir 'lang\en.json'), [Text.Encoding]::UTF8)

    # an app folder like the ones of Update.Tests.ps1, with the icon in it
    function New-TrayApp([string]$Dir, [string]$Version) {
        New-Item -ItemType Directory -Path $Dir -Force | Out-Null
        Set-Content -LiteralPath "$Dir\OptiEleven.ps1" -Value "# $Version"; Set-Content -LiteralPath "$Dir\version.txt" -Value $Version
        Copy-Item -LiteralPath $script:Exe -Destination $Dir
        Set-Content -LiteralPath "$Dir\files.txt" -Value 'OptiEleven.ps1', 'OptiEleven-Tray.exe', 'files.txt', 'version.txt'
    }
    function Start-TrayApp([string]$Dir) {
        $old = $env:LOCALAPPDATA; $env:LOCALAPPDATA = Join-Path $TestDrive 'local'
        try { $p = Start-Process -FilePath "$Dir\OptiEleven-Tray.exe" -PassThru } finally { $env:LOCALAPPDATA = $old }
        for ($i = 0; $i -lt 100 -and -not (Test-Path -LiteralPath (Join-Path $TestDrive 'local\OptiEleven\tray.txt')); $i++) { Start-Sleep -Milliseconds 100 }
        $p
    }
}

Describe 'Icon next to the clock' {
    It 'uses the names of the updater, the list of the booster and the texts of the panel' {
        foreach ($k in 'tray', 'trayquit') { $script:Tray::ObjectName('C:\Some folder\app\', $k) | Should -Be (Get-OEMutexName 'C:\Some folder\app' $k) }
        $engine = [IO.File]::ReadAllText((Join-Path $ToolsDir 'booster\engine.ps1'), [Text.Encoding]::UTF8)
        . ([scriptblock]::Create([regex]::Match($engine, '(?s)\$BoostApps = @\(.+?\n\)').Value))
        $list = $script:Tray::ReadApps($engine)
        @($list | ForEach-Object { "$($_.Name)|$($_.Proc -join ',')|$($_.On)|$($_.Desc)" }) | Should -Be @($BoostApps | ForEach-Object { "$($_.Name)|$($_.Proc -join ',')|$($_.On)|$($_.Desc)" })
        $script:Words::Translate($script:En, 'Abrir OptiEleven') | Should -Be 'Open OptiEleven'
        $script:Words::Translate($script:En, 'this is not there') | Should -Be 'this is not there'
        $strings = @([regex]::Matches(($script:Src -join "`n"), '\bT\("((?:[^"\\]|\\.)+)"\)') | ForEach-Object { $_.Groups[1].Value }) + @($BoostApps | ForEach-Object { $_.Desc })
        $strings.Count | Should -BeGreaterThan 20
        Add-Type -AssemblyName System.Web.Extensions; $js = [Web.Script.Serialization.JavaScriptSerializer]::new(); $js.MaxJsonLength = 10MB
        $dic = $js.DeserializeObject($script:En)['strings']
        foreach ($s in $strings) { $dic.ContainsKey($s) | Should -BeTrue -Because "'$s' has no English in en.json" }
    }
    It 'what is marked to close is remembered, the same for the panel and the icon' {
        $tk = $null; $er = $null
        $ast = [Management.Automation.Language.Parser]::ParseFile((Join-Path $ToolsDir 'booster\tool.ps1'), [ref]$tk, [ref]$er)
        foreach ($n in 'Get-BoostChoicePath', 'Get-BoostChoice', 'Save-BoostChoice') { . ([scriptblock]::Create($ast.Find({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq $n }, $true).Extent.Text)) }
        $script:Said = @(); function Write-Log($m) { $script:Said += $m }
        $env0 = $env:LOCALAPPDATA; $data0 = $script:Tray::Data
        $env:LOCALAPPDATA = Join-Path $TestDrive 'choice'; $script:Tray::Data = Join-Path $env:LOCALAPPDATA 'OptiEleven'
        try {
            (Get-BoostChoice).Count | Should -Be 0; $script:Tray::ReadChoice().Count | Should -Be 0
            Save-BoostChoice 'Enlace móvil' $false; Save-BoostChoice 'Navegadores' $true
            $c = $script:Tray::ReadChoice(); $c.Count | Should -Be 2; $c['Enlace móvil'] | Should -BeFalse; $c['Navegadores'] | Should -BeTrue
            $script:Tray::SaveChoice('Enlace móvil', $true); $script:Tray::SaveChoice('Discord', $false)
            $h = Get-BoostChoice; $h.Count | Should -Be 3; $h['Enlace móvil'] | Should -BeTrue; $h['Navegadores'] | Should -BeTrue; $h['Discord'] | Should -BeFalse
            [IO.File]::WriteAllText((Get-BoostChoicePath), "rubbish`r`nDiscord=2`r`n=1`r`nSpotify=1`r`n")
            @((Get-BoostChoice).Keys) | Should -Be 'Spotify'; @($script:Tray::ReadChoice().Keys) | Should -Be 'Spotify'
            # a link planted in the place of the folder is not written through
            $real = Join-Path $TestDrive 'elsewhere'; New-Item -ItemType Directory $real | Out-Null
            $env:LOCALAPPDATA = Join-Path $TestDrive 'linked'; New-Item -ItemType Directory $env:LOCALAPPDATA | Out-Null
            New-Item -ItemType Junction -Path (Join-Path $env:LOCALAPPDATA 'OptiEleven') -Target $real | Out-Null
            Save-BoostChoice 'Discord' $true
            @(Get-ChildItem $real).Count | Should -Be 0; $script:Said.Count | Should -Be 1
            [IO.Directory]::Delete((Join-Path $env:LOCALAPPDATA 'OptiEleven'))
        }
        finally { $env:LOCALAPPDATA = $env0; $script:Tray::Data = $data0 }
    }
    It 'asks for no administrator rights, and never works around the question of Windows' {
        [IO.File]::ReadAllText((Join-Path (Split-Path $AppDir -Parent) 'launcher\tray.manifest')) | Should -Match 'level="asInvoker"'
        ($script:Src -join '') | Should -Not -Match 'schtasks|RunOnce|CurrentVersion\\\\Run\b|\.Kill\('
    }
    It 'starts with Windows only when the user turns it on, and can be undone' {
        $st = Join-Path $TestDrive 'startup'; New-Item -ItemType Directory -Path $st | Out-Null
        $script:Tray::SetStartup($st, $true)
        Test-Path -LiteralPath (Join-Path $st 'OptiEleven Boost.lnk') | Should -BeTrue
        $script:Tray::SetStartup($st, $false)
        @(Get-ChildItem -LiteralPath $st).Count | Should -Be 0
    }
    It 'counts what opens with Windows like Task Manager, and the temp folder without following links' {
        . ([scriptblock]::Create((Get-Content -LiteralPath (Join-Path $PSScriptRoot '..\OptiEleven\tools\startup\engine.ps1') -Raw)))
        $script:Win::Friendly('com.x.y', '"' + (Join-Path $env:windir 'explorer.exe') + '" /x') | Should -Not -Be 'com.x.y'
        $script:Win::Friendly('com.x.y', 'C:\not there\a.exe -b') | Should -Be 'com.x.y'; $script:Win::Friendly('com.x.y', '') | Should -Be 'com.x.y'
        $script:Win::CountStartup() | Should -Be @(Get-StartupEntries | Where-Object Enabled).Count
        $a = Join-Path $TestDrive 'size\a'; $b = Join-Path $TestDrive 'size\b'; New-Item -ItemType Directory -Path $a, $b -Force | Out-Null
        [IO.File]::WriteAllBytes("$a\1.bin", (New-Object byte[] 1000)); [IO.File]::WriteAllBytes("$b\2.bin", (New-Object byte[] 5000))
        New-Item -ItemType Junction -Path "$a\link" -Target $b | Out-Null
        $old = (Get-Date).AddHours(-48); foreach ($x in "$a\1.bin", "$b\2.bin") { [IO.File]::SetCreationTime($x, $old); [IO.File]::SetLastWriteTime($x, $old) }
        $l = [IO.DirectoryInfo]::new("$a\link"); $l.CreationTime = $old; $l.LastWriteTime = $old
        [IO.File]::WriteAllBytes("$a\new.bin", (New-Object byte[] 300))   # of today: Cleanup leaves it, so it does not count
        $script:Win::FolderSize($a) | Should -Be 1000
    }
    It 'frees the memory by itself only when it is low, not often, and never over a full screen' {
        $script:Tray::Due(0.9, $true, 31, 5) | Should -BeTrue
        $script:Tray::Due(0.8, $true, 31, 5) | Should -BeFalse; $script:Tray::Due(0.9, $false, 31, 5) | Should -BeFalse; $script:Tray::Due(0.9, $true, 29, 5) | Should -BeFalse
        foreach ($s in 2, 3, 4) { $script:Tray::Due(0.9, $true, 31, $s) | Should -BeFalse }
        $data0 = $script:Tray::Data; $script:Tray::Data = Join-Path $TestDrive 'auto'
        try { $script:Tray::Auto | Should -BeFalse; $script:Tray::Auto = $true; $script:Tray::Auto | Should -BeTrue; $script:Tray::Auto = $false; $script:Tray::Auto | Should -BeFalse } finally { $script:Tray::Data = $data0 }
    }
    It 'reads only the result of its own boost' {
        $f = Join-Path $TestDrive 'quickboost.json'
        $script:Win::ReadResult($f, 'abc') | Should -BeNullOrEmpty
        Set-Content -LiteralPath $f -Value '{"Token":"abc","Done":true,"Stage":"","Fraction":1.0,"Error":"","Ram":1073741824,"Disk":5242880,"Apps":2,"Left":false}'
        $script:Win::ReadResult($f, 'other') | Should -BeNullOrEmpty
        $s = $script:Win::Summary($script:Win::ReadResult($f, 'abc'), 'run'); $s[0] | Should -Match '^1[.,]0 GB'; $s[1] | Should -Match '^5 MB.+ 2 apps'
    }
}

Describe 'An update with the icon open' {
    BeforeEach { Remove-Item -LiteralPath (Join-Path $TestDrive 'local') -Recurse -Force -ErrorAction SilentlyContinue; $script:P = $null }
    AfterEach { if ($script:P -and -not $script:P.HasExited) { $script:P.Kill() } }
    It 'closes the icon, swaps the folder and can go back; the note stays so the panel starts it again' {
        $app = Join-Path $TestDrive 'inst\app'
        New-TrayApp $app 'v1.0.0'; New-TrayApp "$app.next" 'v1.1.0'
        $data = Join-Path $TestDrive 'local\OptiEleven'; New-Item -ItemType Directory -Path $data -Force | Out-Null; Set-Content -LiteralPath "$data\trayoff.txt" -Value ''
        $script:P = Start-TrayApp $app
        Test-OEMutex $app 'tray' | Should -BeTrue
        Test-Path -LiteralPath (Join-Path $TestDrive 'local\OptiEleven\trayoff.txt') | Should -BeFalse   # of versions before 2.8, which could hide the icon for good
        Test-OEMutex $app 'panel' | Should -BeFalse   # the icon does not count as an open panel: that would stop every update
        Invoke-OESwap $app | Should -Be 'swapped'
        $script:P.WaitForExit(2000) | Should -BeTrue
        $script:P.ExitCode | Should -Be 0   # it closed by itself
        Get-OEVersionAt $app | Should -Be 'v1.1.0'
        Test-Path -LiteralPath (Join-Path $TestDrive 'local\OptiEleven\tray.txt') | Should -BeTrue
        $script:P = Start-TrayApp $app; Start-Sleep -Milliseconds 700
        $script:P.HasExited | Should -BeFalse   # the event that closed the old one does not close the new one
        Invoke-OERollback $app | Should -Be 'rolledback'
        Get-OEVersionAt $app | Should -Be 'v1.0.0'
        $script:P.WaitForExit(2000) | Should -BeTrue
    }
    It 'leaves alone the icon of another folder' {
        $a = Join-Path $TestDrive 'a\app'; $b = Join-Path $TestDrive 'b\app'; New-TrayApp $a 'v1.0.0'; New-TrayApp $b 'v1.0.0'
        $script:P = Start-TrayApp $a
        Stop-OETray $b | Should -BeTrue
        $script:P.HasExited | Should -BeFalse
        Stop-OETray $a | Should -BeTrue
        $script:P.WaitForExit(2000) | Should -BeTrue
    }
    It 'both ways of updating close it first, and the boost counts as an open panel' {
        [IO.File]::ReadAllText((Join-Path (Split-Path $AppDir -Parent) 'run.ps1')) | Should -Match '(?s)function Use-Next.+Stop-OETray \$app.+Rename-Item -LiteralPath \$app'
        $script:Core | Should -Match "New-OEMutex \`$PSScriptRoot 'panel'"
        $script:Core | Should -Match '\$PanelJob -or \$QuickBoost -or \$Preset'
    }
}

Describe 'Parameters of the panel script' {
    It 'have no name that an engine, a tool or the panel uses for something else' {
        # PowerShell ignores the case, and a typed parameter would turn the table of the booster into a text
        $names = @([Management.Automation.Language.Parser]::ParseInput($script:Core, [ref]$null, [ref]$null).ParamBlock.Parameters | ForEach-Object { $_.Name.VariablePath.UserPath })
        $names | Should -Contain 'QuickBoost'
        foreach ($f in Get-ChildItem $ToolsDir -Recurse -Filter *.ps1 | Where-Object { $_.Name -in 'engine.ps1', 'tool.ps1' }) {
            $ast = [Management.Automation.Language.Parser]::ParseFile($f.FullName, [ref]$null, [ref]$null)
            foreach ($a in $ast.FindAll({ param($x) $x -is [Management.Automation.Language.AssignmentStatementAst] }, $false)) { $names | Should -Not -Contain ("$($a.Left)" -replace '^\$(script:)?') -Because $f.FullName }
        }
    }
}

Describe 'Quick Boost' {
    BeforeAll {
        $script:Secure = Join-Path $TestDrive 'sec'; New-Item -ItemType Directory -Path $script:Secure -Force | Out-Null
        function T($x) { $x }
        . ([scriptblock]::Create((Get-EngineCode)))
        function Write-Log { }
        function Add-History { $script:Hist += "$args" }
        foreach ($t in 'booster', 'cleanup') { . (Join-Path $ToolsDir "$t\engine.ps1") }
        function Invoke-FreeMemory { }
        $script:Junk = Join-Path $TestDrive 'junk'; $script:Bin = Join-Path $TestDrive 'bin'
        $script:SecureOk = $true
    }
    BeforeEach {
        New-Item -ItemType Directory -Path $script:Junk, $script:Bin -Force | Out-Null
        [IO.File]::WriteAllBytes("$($script:Junk)\a.tmp", [byte[]]::new(2048)); [IO.File]::WriteAllBytes("$($script:Bin)\b.txt", [byte[]]::new(10))
        $CleanItems = @(@{ Id = 'j'; On = $true; Name = 'j'; Paths = { $script:Junk } }, @{ Id = 'recycle'; On = $false; Name = 'r'; Paths = { $script:Bin } })
        $BoostApps = @(@{ Name = 'One'; Proc = @('oe-fake-one') }, @{ Name = 'Two'; Proc = @('oe-fake-two') }, @{ Name = 'Three'; Proc = @('oe-fake-three') })
        $script:Killed = @(); $script:Hist = @(); $script:Services = 0
        Mock Get-Process { if ($Name -match 'one|two') { [pscustomobject]@{ Name = "$Name"; Path = "C:\x\$Name.exe" } } }
        Mock Stop-Process { $script:Killed += "$($InputObject.Name)" } -RemoveParameterType InputObject
        Mock Stop-Service { $script:Services++ }
        Remove-Item -LiteralPath $script:BoostFile -ErrorAction SilentlyContinue
    }
    It 'closes only the open apps that were chosen, keeps how to reopen them, and touches no service' {
        $r = Invoke-QuickBoost @('One', 'Three')
        $script:Killed | Should -Be @('oe-fake-one')
        $r.Apps | Should -Be 1
        $r.Disk | Should -Be 2048
        Test-Path "$($script:Junk)\a.tmp" | Should -BeFalse
        Test-Path "$($script:Bin)\b.txt" | Should -BeTrue   # not marked by default in Cleanup
        $st = Get-Content $script:BoostFile -Raw | ConvertFrom-Json
        $st.Apps[0].Paths | Should -Be 'C:\x\oe-fake-one.exe'
        $st.Overlay | Should -BeNullOrEmpty
        $script:Services | Should -Be 0
    }
    It 'a result file that is being read does not stop the boost, and the window never locks it' {
        $BoostToken = 'abc'; $QuickBoost = 'run'; $f = Join-Path $script:Secure 'quickboost.json'
        Write-QuickBoost @{ Stage = 'one' }
        $h = [IO.File]::Open($f, 'Open', 'Read', 'Read')
        try { { Set-JobStage 'two' 0.5 } | Should -Not -Throw } finally { $h.Dispose() }
        $script:Win::ReadResult($f, 'abc')['Stage'] | Should -Be 'one'
        Write-QuickBoost @{ Done = $true }
        $script:Win::ReadResult($f, 'abc')['Done'] | Should -BeTrue
        ($script:Src -join '') | Should -Match 'FileShare\.ReadWrite'
    }
    It 'with nothing to close it leaves no session open, and during one it closes nothing else' {
        (Invoke-QuickBoost @('Three')).Apps | Should -Be 0
        Test-Path $script:BoostFile | Should -BeFalse
        [void](Invoke-QuickBoost @('One')); $before = Get-Content $script:BoostFile -Raw; $script:Killed = @()
        (Invoke-QuickBoost @('Two')).Apps | Should -Be 0
        $script:Killed.Count | Should -Be 0
        Get-Content $script:BoostFile -Raw | Should -Be $before
    }
}

# Gaming check of "My PC": the verdicts on made-up data (no WMI, no display, no window) and that reading the screens only reads.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $script:HwPath = Join-Path $ToolsDir 'hardware\tool.ps1'
    $tk = $null; $er = $null
    $script:HwAst = [Management.Automation.Language.Parser]::ParseFile($script:HwPath, [ref]$tk, [ref]$er)
    if ($er.Count) { throw "tool.ps1 does not parse: $($er[0].Message)" }
    $pure = 'Test-RealAdapter', 'Test-OwnCard', 'Get-RatedSpeed', 'Get-DriverSite', 'Get-GameCheck'
    $defs = @($script:HwAst.EndBlock.Statements | Where-Object { $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $pure -contains $_.Name })
    $missing = @($pure | Where-Object { $defs.Name -notcontains $_ })
    if ($missing.Count) { throw "tool.ps1 is missing: $($missing -join ', ')" }
    . ([scriptblock]::Create(($defs | ForEach-Object { $_.Extent.Text }) -join "`n`n"))
    function T([string]$Text) { $Text }

    $script:Now = [datetime]'2026-12-23'
    function New-Mon($Hz, $Max, $Adapter = 'PCI\VEN_10DE&DEV_2684', $Primary = $true) { [pscustomobject]@{ Adapter = $Adapter; Primary = $Primary; Width = 2560; Height = 1440; Hz = $Hz; MaxHz = $Max } }
    function New-Gpu($Date, $Pnp = 'PCI\VEN_10DE&DEV_2684', $Inf = 'oem1.inf', $Name = 'GeForce') { [pscustomobject]@{ Name = $Name; PNPDeviceID = $Pnp; InfFilename = $Inf; DriverDate = $Date } }
    function New-Ram([int]$Count) { @(for ($i = 0; $i -lt $Count; $i++) { [pscustomobject]@{ Capacity = [uint64]8GB } }) }
    # rows of one kind ('screen', 'memory', 'driver'); whatever is not given is fine
    function Get-Rows([string]$Kind, $Monitors = @(New-Mon 144 144), $Memory = (New-Ram 2), $Gpus = @(New-Gpu ([datetime]'2026-11-01'))) {
        @(Get-GameCheck ([pscustomobject]@{ Monitors = $Monitors; Memory = $Memory; Gpus = $Gpus }) $script:Now | Where-Object Kind -eq $Kind)
    }
}

Describe 'Gaming check: the cable of the screen' {
    BeforeAll {
        $script:Nv = New-Gpu ([datetime]'2026-11-01') 'PCI\VEN_10DE&DEV_2684&SUBSYS_1&REV_A1\4&1' 'oem1.inf' 'NVIDIA GeForce RTX 4090'
        $script:Ig = New-Gpu ([datetime]'2026-11-01') 'PCI\VEN_8086&DEV_A780&SUBSYS_2&REV_04\3&1' 'oem2.inf' 'Intel(R) UHD Graphics 770'
        function Get-Cable($Mons, $Gpus, $Tower = $true) { @(Get-GameCheck ([pscustomobject]@{ Monitors = $Mons; Memory = $null; Gpus = $Gpus; Tower = $Tower }) $script:Now | Where-Object Kind -eq 'cable') }
        $script:OnBoard = New-Mon 60 60 'PCI\VEN_8086&DEV_A780&SUBSYS_2&REV_04'; $script:OnCard = New-Mon 144 144 'PCI\VEN_10DE&DEV_2684&SUBSYS_1&REV_A1'
    }
    It 'warns when the main screen of a tower hangs from the graphics of the processor' {
        $r = @(Get-Cable @($script:OnBoard) @($script:Ig, $script:Nv)); $r.Count | Should -Be 1; $r[0].State | Should -Be 'warn'
        $r[0].Text | Should -Match 'RTX 4090.*UHD Graphics 770'
    }
    It 'says nothing when it is well plugged, in a laptop, with one card, or when only the second screen is there' {
        (Get-Cable @($script:OnCard) @($script:Ig, $script:Nv)).Count | Should -Be 0
        (Get-Cable @($script:OnBoard) @($script:Ig, $script:Nv) $false).Count | Should -Be 0
        (Get-Cable @($script:OnBoard) @($script:Ig)).Count | Should -Be 0
        $second = New-Mon 60 60 'PCI\VEN_8086&DEV_A780&SUBSYS_2&REV_04' $false
        (Get-Cable @($script:OnCard, $second) @($script:Ig, $script:Nv)).Count | Should -Be 0
    }
    It '<Name> is a card of its own: <Own>' -ForEach @(
        @{ Name = 'NVIDIA GeForce GTX 1060 6GB'; Own = $true }, @{ Name = 'AMD Radeon RX 7800 XT'; Own = $true }, @{ Name = 'Radeon RX Vega 64'; Own = $true }, @{ Name = 'Radeon (TM) RX 480 Graphics'; Own = $true }
        @{ Name = 'Intel(R) Arc(TM) A770 Graphics'; Own = $true }, @{ Name = 'Intel(R) Arc(TM) B580 Graphics'; Own = $true }, @{ Name = 'Intel(R) Arc(TM) Graphics'; Own = $false }, @{ Name = 'Intel(R) Arc(TM) 140V GPU (16GB)'; Own = $false }
        @{ Name = 'AMD Radeon(TM) Graphics'; Own = $false }, @{ Name = 'AMD Radeon(TM) RX Vega 11 Graphics'; Own = $false }, @{ Name = 'AMD Radeon(TM) Vega 8 Graphics'; Own = $false }, @{ Name = 'Intel(R) UHD Graphics 630'; Own = $false }
    ) { Test-OwnCard $Name | Should -Be $Own }
}

Describe 'Gaming check: screens' {
    It 'warns when a screen is below the highest rate it offers, and opens the Windows page' {
        $r = @(Get-Rows 'screen' -Monitors @(New-Mon 60 144))
        $r.Count | Should -Be 1
        $r[0].State | Should -Be 'warn'
        $r[0].Title | Should -Match '60 Hz.*144 Hz'
        $r[0].Uri | Should -Be 'ms-settings:display-advanced'
    }
    It 'is fine at the highest rate' { (Get-Rows 'screen')[0].State | Should -Be 'ok' }
    It 'takes 59 and 60 Hz, or 143 and 144, as the same rate (59.94 and 143.98 are cut)' {
        (Get-Rows 'screen' -Monitors @(New-Mon 59 60))[0].State | Should -Be 'ok'
        (Get-Rows 'screen' -Monitors @(New-Mon 143 144))[0].State | Should -Be 'ok'
    }
    It 'checks every screen on its own' {
        (Get-Rows 'screen' -Monitors @((New-Mon 144 144), (New-Mon 60 75 -Primary $false))).State -join ',' | Should -Be 'ok,warn'
    }
    It 'says so when the rate cannot be read (0 and 1 mean "hardware default")' {
        foreach ($hz in 0, 1) { (Get-Rows 'screen' -Monitors @(New-Mon $hz 144))[0].State | Should -Be 'unknown' }
        (Get-Rows 'screen' -Monitors @(New-Mon 60 0))[0].State | Should -Be 'unknown'
    }
    It 'says so when no screen can be read' {
        foreach ($none in $null, @()) { $r = @(Get-Rows 'screen' -Monitors $none); $r.Count | Should -Be 1; $r[0].State | Should -Be 'unknown' }
    }
    It 'leaves out the screens of virtual adapters' {
        $r = @(Get-Rows 'screen' -Monitors @((New-Mon 144 144), (New-Mon 30 240 -Adapter 'Root\MttVDD' -Primary $false)))
        $r.State -join ',' | Should -Be 'ok'
    }
}

Describe 'Gaming check: memory' {
    It 'one module is a likely limit, not a certainty' {
        $r = @(Get-Rows 'memory' -Memory (New-Ram 1))
        $r[0].State | Should -Be 'warn'
        $r[0].Text | Should -Match 'probable'
        $r[0].Text | Should -Match 'soldada'
    }
    It 'two or more are fine' { (Get-Rows 'memory' -Memory (New-Ram 2))[0].State | Should -Be 'ok'; (Get-Rows 'memory' -Memory (New-Ram 4))[0].State | Should -Be 'ok' }
    It 'says so when the modules cannot be read' {
        foreach ($none in $null, @(), @([pscustomobject]@{ Capacity = $null })) { (Get-Rows 'memory' -Memory $none)[0].State | Should -Be 'unknown' }
    }
}

Describe 'Gaming check: memory speed' {
    BeforeAll { function New-Dimm($Speed, $Part, $Form = 8) { @(1, 2 | ForEach-Object { [pscustomobject]@{ Capacity = [uint64]8GB; ConfiguredClockSpeed = $Speed; PartNumber = $Part; FormFactor = $Form } }) } }
    It 'knows <Part>' -ForEach @(
        @{ Part = 'F4-3200C16D-16GVK'; Rated = 3200 }, @{ Part = 'F5-6000J3038F16G   '; Rated = 6000 }, @{ Part = 'CMK16GX4M2B3200C16'; Rated = 3200 }
        @{ Part = 'CMK32GX5M2B5600Z36'; Rated = 5600 }, @{ Part = 'KF560C36BBEK2-32'; Rated = 6000 }, @{ Part = 'KHX3200C16D4/8GX'; Rated = 3200 }
        @{ Part = 'BL8G32C16U4B.8FB'; Rated = 3200 }, @{ Part = 'TEAMGROUP-UD4-3600'; Rated = 3600 }
        @{ Part = 'CT16G56C46S5.M8G1'; Rated = 0 }, @{ Part = 'M378A1K43EB2-CWE'; Rated = 0 }, @{ Part = 'CMSX16GX4M2A3200C22'; Rated = 0 }, @{ Part = ''; Rated = 0 }
    ) { Get-RatedSpeed $Part | Should -Be $Rated }
    It 'warns when a kit runs below the speed on its box' {
        $r = @(Get-Rows 'speed' -Memory (New-Dimm 2133 'F4-3200C16D-16GVK'))
        $r.Count | Should -Be 1; $r[0].State | Should -Be 'warn'; $r[0].Title | Should -Match '2133.*3200'; $r[0].Text | Should -Match 'XMP o EXPO'
    }
    It 'is fine at its speed, also when the board gives half of it' {
        foreach ($s in 3200, 1600) { $r = (Get-Rows 'speed' -Memory (New-Dimm $s 'F4-3200C16D-16GVK'))[0]; $r.State | Should -Be 'ok'; $r.Title | Should -Match '3200' }
        (Get-Rows 'speed' -Memory (New-Dimm 2933 'KF429C15BB'))[0].State | Should -Be 'ok'
    }
    It 'never says ok for a kit it does not know, and skips laptops' {
        (Get-Rows 'speed' -Memory (New-Dimm 2666 'M378A1K43EB2-CWE'))[0].State | Should -Be 'unknown'
        @(Get-Rows 'speed' -Memory (New-Dimm 4800 'F5-6000J3038F16G' 12)).Count | Should -Be 0
    }
    It 'warns about a laptop on battery, only then' {
        $d = { param($p) @(Get-GameCheck ([pscustomobject]@{ Monitors = $null; Memory = $null; Gpus = $null; Power = $p }) $script:Now | Where-Object Kind -eq 'power').Count }
        & $d 'Offline' | Should -Be 1; & $d 'Online' | Should -Be 0; & $d $null | Should -Be 0
    }
}

Describe 'Gaming check: graphics driver' {
    It 'warns past 12 months, and says the threshold' {
        $r = @(Get-Rows 'driver' -Gpus @(New-Gpu ([datetime]'2025-12-22')))
        $r[0].State | Should -Be 'warn'
        $r[0].Text | Should -Match '12 meses'
        (Get-Rows 'driver' -Gpus @(New-Gpu ([datetime]'2025-12-23')))[0].State | Should -Be 'ok'
    }
    It 'does not trust a missing, impossible or future date' {
        foreach ($d in $null, [datetime]'1968-07-18', [datetime]'2006-06-21', [datetime]'2027-06-01') { (Get-Rows 'driver' -Gpus @(New-Gpu $d))[0].State | Should -Be 'unknown' }
    }
    It 'ignores virtual and basic display adapters' {
        $old = [datetime]'2024-01-01'
        $fake = @((New-Gpu $old 'ROOT\DISPLAY\0000'), (New-Gpu $old 'SWD\X\1'), (New-Gpu $old 'VMBUS\{X}'), (New-Gpu $old 'PCI\VEN_1414&DEV_1'), (New-Gpu $old 'PCI\VEN_15AD&DEV_1'), (New-Gpu $old 'PCI\VEN_10DE&DEV_1' 'display.inf'))
        $r = @(Get-Rows 'driver' -Gpus (@($fake) + @(New-Gpu ([datetime]'2026-11-01'))))
        $r.State -join ',' | Should -Be 'ok'
        (Get-Rows 'driver' -Gpus $fake).State -join ',' | Should -Be 'unknown'
    }
    It 'the button opens the drivers page of who made the card' {
        foreach ($c in @('10DE', 'nvidia.com', 'NVIDIA'), @('1002', 'amd.com', 'AMD'), @('8086', 'intel.com', 'Intel')) {
            foreach ($d in $null, [datetime]'2024-01-01') {
                $r = @(Get-Rows 'driver' -Gpus @(New-Gpu $d "PCI\VEN_$($c[0])&DEV_2684"))[0]
                $r.Uri | Should -Match "^https://www\.$([regex]::Escape($c[1]))/"; $r.Button | Should -Match $c[2]
            }
        }
        @(Get-Rows 'driver' -Gpus @(New-Gpu $null 'PCI\VEN_5143&DEV_0001'))[0].Uri | Should -Be 'ms-settings:windowsupdate-optionalupdates'
    }
    It 'says so when the cards cannot be read' { (Get-Rows 'driver' -Gpus $null)[0].State | Should -Be 'unknown' }
}

Describe 'Gaming check: disks' {
    BeforeAll {
        function New-Disk([int]$Health, $Name = 'Disk') { [pscustomobject]@{ FriendlyName = $Name; HealthStatus = $Health } }
        function Get-DiskRows($Disks, $Free = 400GB, $Size = 1000GB, $Kind = 'disk') {
            @(Get-GameCheck ([pscustomobject]@{ Monitors = @(); Memory = @(); Gpus = @(); Disks = $Disks; Free = $Free; Size = $Size }) $script:Now | Where-Object Kind -eq $Kind)
        }
    }
    It 'health <H> is urgent, and the healthy one next to it adds no row' -ForEach @(@{ H = 1 }, @{ H = 2 }) {
        $r = @(Get-DiskRows @((New-Disk 0), (New-Disk $H 'Old one ')))
        $r.Count | Should -Be 1; $r[0].State | Should -Be 'bad'; $r[0].Title | Should -Match 'Old one avisa'
    }
    It 'healthy disks are one row, also with a USB stick that says nothing' {
        $r = @(Get-DiskRows @((New-Disk 0), (New-Disk 0), (New-Disk 5))); $r.Count | Should -Be 1; $r[0].State | Should -Be 'ok'
    }
    It 'not read, or none says anything: unknown, never fine' {
        (Get-DiskRows $null)[0].State | Should -Be 'unknown'; (Get-DiskRows @(New-Disk 5))[0].State | Should -Be 'unknown'
    }
    It 'space: <Free> of <Size> GB, warns <Warn>' -ForEach @(
        @{ Free = 31; Size = 476; Warn = $true }, @{ Free = 60; Size = 476; Warn = $false }, @{ Free = 90; Size = 2000; Warn = $false }, @{ Free = 20; Size = 119; Warn = $false }, @{ Free = 0; Size = 119; Warn = $true }
    ) { @(Get-DiskRows @(New-Disk 0) ($Free * 1GB) ($Size * 1GB) 'space').Count | Should -Be ([int]$Warn) }
    It 'the full disk row leads to a page that exists' {
        $u = @(Get-DiskRows @(New-Disk 0) 5GB 500GB 'space')[0].Uri
        $u | Should -Match '^page:'; Join-Path $ToolsDir "$($u.Substring(5))\tool.json" | Should -Exist
    }
    It 'space that could not be read says nothing' { @(Get-DiskRows @(New-Disk 0) $null $null 'space').Count | Should -Be 0 }
}

Describe 'Gaming check: reading' {
    It 'reads the screens of this PC, never above their maximum' {
        # the whole block, like Uninstall.Tests.ps1: a part of it would clash with that file's types in the same process
        if (-not ('GP.ClassScan' -as [type])) { Add-Type -TypeDefinition ([regex]::Match([IO.File]::ReadAllText($CorePath, [Text.Encoding]::UTF8), "(?s)\$GpSource = @'\r?\n(.+?)\r?\n'@").Groups[1].Value) }
        foreach ($m in [GP.Display]::Read()) {
            $m.Hz | Should -BeGreaterOrEqual 0
            if ($m.Hz -gt 1) { $m.MaxHz | Should -BeGreaterOrEqual $m.Hz }
        }
    }
    It 'only reads: no command of the check writes anything, and the screen mode is never set' {
        [IO.File]::ReadAllText($CorePath) | Should -Not -Match 'ChangeDisplaySettings|SetDisplayConfig'
        $cmds = $script:HwAst.FindAll({ param($a) $a -is [Management.Automation.Language.CommandAst] }, $true) | ForEach-Object { $_.GetCommandName() }
        @($cmds | Where-Object { $_ -match '^(Set|Remove|New-Item|Stop|Invoke-WebRequest|Invoke-RestMethod|Restart|Enable|Disable)' }) | Should -BeNullOrEmpty
    }
}

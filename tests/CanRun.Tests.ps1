# "Can my PC run it?" tool: the pure helpers (requirement parser, verdicts, Steam URLs and JSON readers) and a static safety check.
# Only reads tools/canrun/tool.ps1 and tool.json: the helpers are extracted from the AST and dot-sourced, so no page, WPF,
# WMI, registry read or network request ever runs. Every fixture is short text written for this test, not copied from a store.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $script:CrPath = Join-Path $ToolsDir 'canrun\tool.ps1'
    $script:CrJson = Join-Path $ToolsDir 'canrun\tool.json'
    $tk = $null; $er = $null
    $script:CrAst = [Management.Automation.Language.Parser]::ParseFile($script:CrPath, [ref]$tk, [ref]$er)
    if ($er.Count) { throw "tool.ps1 does not parse: $($er[0].Message)" }
    $script:CrTokens = $tk
    $pure = 'ConvertFrom-ReqHtml', 'Split-ReqText', 'Read-ReqText', 'Select-CanRunGpu', 'Compare-ReqBytes', 'Compare-ReqOs', 'Compare-Req64',
        'Get-CanRunRows', 'Get-RowState', 'Test-SteamUrl', 'Get-SteamSearchUrl', 'Get-SteamDetailsUrl', 'Get-SteamStoreUrl', 'Read-SteamSearch', 'Read-SteamDetails',
        'Get-SteamReqBlocks', 'Get-CanRunVerdict'
    $defs = @($script:CrAst.EndBlock.Statements | Where-Object { $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $pure -contains $_.Name })
    $missing = @($pure | Where-Object { $defs.Name -notcontains $_ })
    if ($missing.Count) { throw "tool.ps1 is missing pure helpers: $($missing -join ', ')" }
    . ([scriptblock]::Create(($defs | ForEach-Object { $_.Extent.Text }) -join "`n`n"))

    $script:GB = [long]1GB; $script:MB = [long]1MB
    $script:Api = 'https://store.steampowered.com/api/'

    # English store-style block, written by hand
    $script:EnText = @'
Minimum:
Requires a 64-bit processor and operating system
OS: Windows 10 64-bit
Processor: Intel Core i5-4460 3.2 GHz
Memory: 8 GB RAM
Graphics: NVIDIA GeForce GTX 1060 6GB
DirectX: Version 12
Storage: 50 GB available space
Recommended:
Requires a 64-bit processor and operating system
OS: Windows 10/11 (64 bits)
Processor: Intel Core i7-8700
Memory: 16 GB RAM
Graphics: AMD Radeon RX 6600, 6 GB VRAM
DirectX: Version 12
Storage: 50 GB available space
'@
    # Spanish block, written by hand
    $script:EsText = @'
Requisitos mínimos:
Sistema operativo: Windows 10 64 bits
Procesador: AMD Ryzen 5 1600
Memoria: 16 GB de memoria
Tarjeta gráfica: Radeon RX 580
Almacenamiento: 50 GB de espacio disponible
Requisitos recomendados:
Sistema operativo: Windows 11
Memoria: 32 GB de memoria
'@
    function New-Spec([long]$Ram = 16GB, [int]$Build = 22631, $Vram = [long]8GB) {
        @{ RamBytes = $Ram; Build = $Build; Is64 = $true; IsArm = $false; Cpu = 'Test CPU'; Gpu = 'Test GPU'; GpuVramBytes = $Vram; GpuCount = 1
           Drives = @(@{ Name = 'C:'; FreeBytes = [long]100GB; Steam = $false }); Err = $null }
    }
}

Describe 'ConvertFrom-ReqHtml' {
    It 'turns br and closing li into lines and strips the tags' {   # no <..> in the name: Pester expands it
        $t = ConvertFrom-ReqHtml '<strong>Minimum:</strong><br><ul><li><strong>Memory:</strong> 8 GB RAM</li><li><strong>OS:</strong> Windows 10</li></ul>'
        $t | Should -Match '(?m)^Memory: 8 GB RAM$'
        $t | Should -Match '(?m)^OS: Windows 10$'
        $t | Should -Not -Match '[<>]'
    }
    It 'decodes &amp; and &nbsp;' {
        ConvertFrom-ReqHtml 'Tom&amp;Jerry' | Should -Be 'Tom&Jerry'
        ConvertFrom-ReqHtml '8&nbsp;GB RAM' | Should -Match '^8\s+GB RAM$'
    }
    It 'strips <script> tags' {
        $t = ConvertFrom-ReqHtml '<script type="text/javascript">x</script><p>Memory: 4 GB</p>'
        $t | Should -Not -Match '<script|</script'
        $t | Should -Match 'Memory: 4 GB'
    }
    It 'drops control characters but keeps line breaks' {
        $t = ConvertFrom-ReqHtml ("A" + [char]7 + "B<br>C" + [char]0)
        $t | Should -Not -Match '[\x00-\x09\x0B-\x1F]'
        $t | Should -Match "A ?B\r?\nC"
    }
    It 'cuts to 4000 characters' {
        (ConvertFrom-ReqHtml ('a' * 5000)).Length | Should -BeLessOrEqual 4000
    }
    It 'returns an empty string for <Name>' -TestCases @(@{ Name = 'null'; Value = $null }, @{ Name = 'empty'; Value = '' }) {
        ConvertFrom-ReqHtml $Value | Should -Be ''
    }
}

Describe 'Split-ReqText' {
    It 'splits the English block' {
        $s = Split-ReqText $EnText
        $s.Min | Should -Match '8 GB RAM'
        $s.Min | Should -Not -Match '16 GB RAM'
        $s.Rec | Should -Match '16 GB RAM'
    }
    It 'splits the Spanish block' {
        $s = Split-ReqText $EsText
        $s.Min | Should -Match '16 GB de memoria'
        $s.Rec | Should -Match '32 GB de memoria'
        $s.Rec | Should -Not -Match '16 GB'
    }
    It 'accepts Mínimo / Recomendado without colon' {
        $s = Split-ReqText "Mínimo`nMemoria: 4 GB`nRecomendado`nMemoria: 8 GB"
        $s.Min | Should -Match '4 GB'
        $s.Rec | Should -Match '8 GB'
    }
    It 'leaves Rec empty when there is no recommended block' {
        $s = Split-ReqText "Minimum:`nMemory: 8 GB RAM"
        $s.Min | Should -Match '8 GB RAM'
        $s.Rec | Should -Be ''
    }
    It 'puts everything in Min when there are no titles' {
        $s = Split-ReqText "Memory: 8 GB RAM`nOS: Windows 10"
        $s.Min | Should -Match 'Memory: 8 GB RAM'
        $s.Rec | Should -Be ''
    }
}

Describe 'Read-ReqText' {
    It 'reads RAM from "<Line>"' -TestCases @(
        @{ Line = 'Memory: 8 GB RAM';                  Bytes = 8GB }
        @{ Line = 'Memory: 8GB RAM';                   Bytes = 8GB }
        @{ Line = 'Memoria: 16 GB de memoria';         Bytes = 16GB }
        @{ Line = 'Memory: 4096 MB RAM';               Bytes = 4GB }
        @{ Line = 'Memoria: 1,5 GB';                   Bytes = 1610612736 }
        @{ Line = 'Memory: 1.5 GB RAM';                Bytes = 1610612736 }
        @{ Line = 'Memory: 12 GB RAM (16 GB for 4K)';  Bytes = 12GB }
        @{ Line = 'RAM: 6 GB';                         Bytes = 6GB }
    ) {
        (Read-ReqText $Line).RamBytes | Should -Be ([long]$Bytes)
    }
    It 'reads disk from "<Line>"' -TestCases @(
        @{ Line = 'Storage: 50 GB available space';                 Bytes = 50GB }
        @{ Line = 'Almacenamiento: 50 GB de espacio disponible';    Bytes = 50GB }
        @{ Line = 'Hard Drive: 1 TB available space';               Bytes = 1TB }
        @{ Line = 'Espacio en disco: 500 MB';                       Bytes = 500MB }
    ) {
        (Read-ReqText $Line).DiskBytes | Should -Be ([long]$Bytes)
    }
    It 'reads the lowest Windows from "<Line>"' -TestCases @(
        @{ Line = 'OS: Windows 10 64-bit';               Win = 10 }
        @{ Line = 'OS: Windows 10/11 (64 bits)';         Win = 10 }
        @{ Line = 'OS *: Windows® 7/8/10';               Win = 7 }
        @{ Line = 'OS: Windows 11';                      Win = 11 }
        @{ Line = 'Sistema operativo: Windows 8.1';      Win = 8 }
        @{ Line = 'SO: Windows Vista';                   Win = 6 }
        @{ Line = 'OS: Windows XP';                      Win = 5 }
    ) {
        (Read-ReqText $Line).WinMin | Should -Be $Win
    }
    It 'reads 64-bit from "<Line>"' -TestCases @(
        @{ Line = 'OS: Windows 10 64-bit' }
        @{ Line = 'OS: Windows 10/11 (64 bits)' }
        @{ Line = 'OS: Windows 10 x64' }
        @{ Line = "Requires a 64-bit processor and operating system`nOS: Windows 10" }
        @{ Line = "Requiere un procesador y un sistema operativo de 64 bits`nSO: Windows 10" }
    ) {
        (Read-ReqText $Line).Needs64 | Should -BeTrue
    }
    It 'reads VRAM from "<Line>"' -TestCases @(
        @{ Line = 'Graphics: AMD Radeon RX 6600, 6 GB VRAM';  Bytes = 6GB }
        @{ Line = 'VRAM: 2048 MB';                            Bytes = 2GB }
        @{ Line = 'Graphics: 4 GB VRAM';                      Bytes = 4GB }
    ) {
        (Read-ReqText $Line).VramBytes | Should -Be ([long]$Bytes)
    }
    It 'does not take the model number of a card as VRAM' {
        $r = Read-ReqText 'Graphics: NVIDIA GeForce GTX 1060 6GB'
        $r.VramBytes | Should -BeNullOrEmpty
        $r.Gpu | Should -Match 'GTX 1060'
    }
    # patterns seen in real store texts (fixtures written by hand)
    It 'reads VRAM with a plus or the word first: "<Line>"' -TestCases @(
        @{ Line = 'Graphics: Card A / Card B (3GB+ of VRAM)'; Bytes = 3GB }
        @{ Line = "Graphics: Card A`nAdditional Notes: VRAM 5 GB"; Bytes = 5GB }
        @{ Line = "Gráficos: Card A`nNotas adicionales: VRAM 5 GB"; Bytes = 5GB }
    ) {
        (Read-ReqText $Line).VramBytes | Should -Be ([long]$Bytes)
    }
    It 'reads a disk size with the drive type between number and unit: "<Line>"' -TestCases @(
        @{ Line = 'Storage: 40 SSD GB available space' }
        @{ Line = 'Almacenamiento: 40 SSD GB de espacio disponible' }
    ) {
        (Read-ReqText $Line).DiskBytes | Should -Be (40 * $GB)
    }
    It 'takes no size from a note that only names the drive type' {
        $r = Read-ReqText "Additional Notes: SSD required`nGraphics: Card A 4GB"
        $r.DiskBytes | Should -BeNullOrEmpty
        $r.VramBytes | Should -BeNullOrEmpty
    }
    It 'reads the whole English minimum block' {
        $r = Read-ReqText (Split-ReqText $EnText).Min
        $r.RamBytes  | Should -Be (8 * $GB)
        $r.DiskBytes | Should -Be (50 * $GB)
        $r.WinMin    | Should -Be 10
        $r.Needs64   | Should -BeTrue
        $r.VramBytes | Should -BeNullOrEmpty
        $r.DirectX   | Should -Match '12'
        $r.Cpu       | Should -Match 'i5-4460'
        $r.Found     | Should -BeGreaterThan 0
    }
    It 'reads the whole Spanish minimum block' {
        $r = Read-ReqText (Split-ReqText $EsText).Min
        $r.RamBytes  | Should -Be (16 * $GB)
        $r.DiskBytes | Should -Be (50 * $GB)
        $r.WinMin    | Should -Be 10
        $r.Needs64   | Should -BeTrue
        $r.Cpu       | Should -Match 'Ryzen 5 1600'
    }
    It 'reads RAM and disk from a paragraph without labels' {
        $r = Read-ReqText 'Necesitas 8 GB de RAM y 30 GB de espacio disponible.'
        $r.RamBytes  | Should -Be (8 * $GB)
        $r.DiskBytes | Should -Be (30 * $GB)
        $r.WinMin    | Should -BeNullOrEmpty
    }
    It 'reads nothing from <Name>' -TestCases @(@{ Name = 'an empty string'; Value = '' }, @{ Name = 'null'; Value = $null }, @{ Name = 'unrelated text'; Value = 'Hola mundo' }) {
        $r = Read-ReqText $Value
        $r.Found | Should -Be 0
        foreach ($k in 'RamBytes', 'DiskBytes', 'VramBytes', 'WinMin', 'Needs64', 'DirectX', 'Cpu', 'Gpu') { $r.$k | Should -BeNullOrEmpty -Because $k }
    }
    It 'cuts CPU, GPU and DirectX to 200 characters' {
        $r = Read-ReqText ("Processor: " + 'x' * 500 + "`nGraphics: " + 'y' * 500 + "`nDirectX: " + 'z' * 500)
        $r.Cpu.Length | Should -BeLessOrEqual 200
        $r.Gpu.Length | Should -BeLessOrEqual 200
        $r.DirectX.Length | Should -BeLessOrEqual 200
    }
}

Describe 'Select-CanRunGpu' {
    It 'skips the Microsoft Basic Display Adapter (VEN_1414)' {
        $g = Select-CanRunGpu @(
            @{ Name = 'Microsoft Basic Display Adapter'; PnpId = 'PCI\VEN_1414&DEV_008C'; VramBytes = [long]16GB }
            @{ Name = 'Real'; PnpId = 'PCI\VEN_10DE&DEV_1C03'; VramBytes = [long]6GB })
        $g.Name | Should -Be 'Real'
    }
    It 'picks the card with the most VRAM (iGPU + dGPU)' {
        $g = Select-CanRunGpu @(
            @{ Name = 'iGPU'; PnpId = 'PCI\VEN_8086&DEV_9BC4'; VramBytes = [long]128MB }
            @{ Name = 'dGPU'; PnpId = 'PCI\VEN_10DE&DEV_1F95'; VramBytes = [long]4GB })
        $g.Name | Should -Be 'dGPU'
    }
    It 'takes the first when all VRAM is null' {
        $g = Select-CanRunGpu @(
            @{ Name = 'A'; PnpId = 'PCI\VEN_8086&DEV_1'; VramBytes = $null }
            @{ Name = 'B'; PnpId = 'PCI\VEN_1002&DEV_2'; VramBytes = $null })
        $g.Name | Should -Be 'A'
    }
    It 'returns null when only VEN_1414 is left or the list is empty' {
        Select-CanRunGpu @(@{ Name = 'Basic'; PnpId = 'ROOT\BasicDisplay\VEN_1414'; VramBytes = $null }) | Should -BeNullOrEmpty
        Select-CanRunGpu @() | Should -BeNullOrEmpty
    }
}

Describe 'Compare-ReqBytes' {
    It '<Name>' -TestCases @(
        @{ Name = 'exactly equal meets';                      Need = 8GB;  Have = 8GB;                   Slack = 0.05; Want = 'yes' }
        @{ Name = '16 GB needed, 15.9 GB visible meets';      Need = 16GB; Have = [long](15.9 * 1GB);    Slack = 0.05; Want = 'yes' }
        @{ Name = 'exactly 5 % less meets';                   Need = 20GB; Have = 19GB;                  Slack = 0.05; Want = 'yes' }
        @{ Name = 'more than 5 % less fails';                 Need = 16GB; Have = 15GB;                  Slack = 0.05; Want = 'no' }
        @{ Name = 'disk without slack: equal meets';          Need = 50GB; Have = 50GB;                  Slack = 0;    Want = 'yes' }
        @{ Name = 'disk without slack: 1 byte short fails';   Need = 50GB; Have = 50GB - 1;              Slack = 0;    Want = 'no' }
        @{ Name = 'need null is unknown';                     Need = $null; Have = 8GB;                  Slack = 0.05; Want = 'unknown' }
        @{ Name = 'have null is unknown';                     Need = 8GB;  Have = $null;                 Slack = 0.05; Want = 'unknown' }
    ) {
        Compare-ReqBytes $Need $Have $Slack | Should -Be $Want
    }
}

Describe 'Compare-ReqOs' {
    It 'Windows <Win> on build <Build> is <Want>' -TestCases @(
        @{ Win = 10;    Build = 22000; Want = 'yes' }
        @{ Win = 10;    Build = 10240; Want = 'yes' }
        @{ Win = 7;     Build = 19045; Want = 'yes' }
        @{ Win = 11;    Build = 22000; Want = 'yes' }
        @{ Win = 11;    Build = 21999; Want = 'no' }
        @{ Win = 11;    Build = 19045; Want = 'no' }
        @{ Win = $null; Build = 22631; Want = 'unknown' }
        @{ Win = 10;    Build = 0;     Want = 'unknown' }
    ) {
        Compare-ReqOs $Win $Build | Should -Be $Want
    }
}

Describe 'Compare-Req64' {
    It 'needs <Needs>, is64 <Is64>, arm <Arm> -> <Want>' -TestCases @(
        @{ Needs = $true;  Is64 = $true;  Arm = $false; Want = 'yes' }
        @{ Needs = $true;  Is64 = $false; Arm = $false; Want = 'no' }
        @{ Needs = $false; Is64 = $false; Arm = $false; Want = 'yes' }
        @{ Needs = $null;  Is64 = $false; Arm = $false; Want = 'yes' }
        @{ Needs = $true;  Is64 = $true;  Arm = $true;  Want = 'unknown' }
    ) {
        Compare-Req64 $Needs $Is64 $Arm | Should -Be $Want
    }
}

Describe 'Get-RowState' {
    It 'min <MinV>, rec <RecV> -> <Want>' -TestCases @(
        @{ MinV = 'yes';     RecV = 'yes';     Want = 'rec' }
        @{ MinV = 'unknown'; RecV = 'yes';     Want = 'rec' }
        @{ MinV = 'yes';     RecV = 'no';      Want = 'min' }
        @{ MinV = 'yes';     RecV = 'unknown'; Want = 'min' }
        @{ MinV = 'yes';     RecV = $null;     Want = 'min' }
        @{ MinV = 'no';      RecV = 'no';      Want = 'no' }
        @{ MinV = 'no';      RecV = $null;     Want = 'no' }
        @{ MinV = 'unknown'; RecV = 'no';      Want = 'unknown' }
        @{ MinV = 'unknown'; RecV = $null;     Want = 'unknown' }
        @{ MinV = $null;     RecV = $null;     Want = 'unknown' }
    ) {
        Get-RowState $MinV $RecV | Should -Be $Want
    }
}

Describe 'Get-CanRunRows' {
    BeforeAll {
        $s = Split-ReqText $EnText
        $script:Min = Read-ReqText $s.Min
        $script:Rec = Read-ReqText $s.Rec
        $script:Drive = @{ Name = 'C:'; FreeBytes = [long]100GB; Steam = $false }
    }
    It 'keeps the plan order' {
        @(Get-CanRunRows $Min $Rec (New-Spec) $Drive | ForEach-Object { $_.Key }) |
            Should -Be @('os', 'x64', 'ram', 'disk', 'vram', 'dx', 'cpu', 'gpu')
    }
    It 'always leaves DirectX, CPU and GPU to the user' {
        $rows = @(Get-CanRunRows $Min $Rec (New-Spec) $Drive)
        foreach ($k in 'dx', 'cpu', 'gpu') { ($rows | Where-Object Key -eq $k).State | Should -Be 'check' -Because $k }
    }
    It 'meets the recommended RAM with 16 GB and only the minimum with 8 GB' {
        (@(Get-CanRunRows $Min $Rec (New-Spec -Ram 16GB) $Drive) | Where-Object Key -eq 'ram').State | Should -Be 'rec'
        (@(Get-CanRunRows $Min $Rec (New-Spec -Ram 8GB) $Drive) | Where-Object Key -eq 'ram').State | Should -Be 'min'
        (@(Get-CanRunRows $Min $Rec (New-Spec -Ram 4GB) $Drive) | Where-Object Key -eq 'ram').State | Should -Be 'no'
    }
    It 'counts Windows 11 (build 22000+) as meeting "Windows 10"' {
        $r = @(Get-CanRunRows $Min $Rec (New-Spec -Build 22000) $Drive) | Where-Object Key -eq 'os'
        $r.MinV | Should -Be 'yes'
    }
    It 'fails the disk on a nearly full drive' {
        $d = @{ Name = 'D:'; FreeBytes = [long]10GB; Steam = $true }
        (@(Get-CanRunRows $Min $Rec (New-Spec) $d) | Where-Object Key -eq 'disk').State | Should -Be 'no'
    }
    It 'leaves VRAM unknown when the PC VRAM is not known' {
        $r = @(Get-CanRunRows $Min $Rec (New-Spec -Vram $null) $Drive) | Where-Object Key -eq 'vram'
        $r.MinV | Should -Be 'unknown'
        $r.State | Should -Be 'unknown'
    }
    It 'gives RecV null when there is no recommended block' {
        $rows = @(Get-CanRunRows $Min $null (New-Spec) $Drive)
        ($rows | Where-Object Key -eq 'ram').RecV | Should -BeNullOrEmpty
        ($rows | Where-Object Key -eq 'ram').State | Should -Be 'min'
    }
}

Describe 'Get-CanRunVerdict' {
    BeforeAll {
        function New-Row([string]$Key, [string]$State) { [pscustomobject]@{ Key = $Key; State = $State } }
        # CPU, GPU and DirectX are always 'check' and never count
        $script:Check = @((New-Row 'dx' 'check'), (New-Row 'cpu' 'check'), (New-Row 'gpu' 'check'))
    }
    It 'any measurable row below the minimum: no, naming those rows in order' {
        $v = Get-CanRunVerdict (@((New-Row 'os' 'rec'), (New-Row 'ram' 'no'), (New-Row 'disk' 'min'), (New-Row 'vram' 'no')) + $Check)
        $v.Kind | Should -Be 'no'
        @($v.Keys) | Should -Be @('ram', 'vram')
    }
    It 'every measurable row meets the recommended: rec (unknown rows ignored)' {
        (Get-CanRunVerdict (@((New-Row 'os' 'rec'), (New-Row 'x64' 'rec'), (New-Row 'ram' 'rec'), (New-Row 'vram' 'unknown')) + $Check)).Kind | Should -Be 'rec'
    }
    It 'some rows only meet the minimum: min' {
        (Get-CanRunVerdict (@((New-Row 'os' 'rec'), (New-Row 'ram' 'min'), (New-Row 'disk' 'rec')) + $Check)).Kind | Should -Be 'min'
    }
    It 'nothing measurable: none' {
        (Get-CanRunVerdict (@((New-Row 'os' 'unknown'), (New-Row 'ram' 'unknown')) + $Check)).Kind | Should -Be 'none'
        (Get-CanRunVerdict @()).Kind | Should -Be 'none'
    }
    It 'works on real rows: 4 GB RAM is below the minimum' {
        $s = Split-ReqText $EnText
        $rows = @(Get-CanRunRows (Read-ReqText $s.Min) (Read-ReqText $s.Rec) (New-Spec -Ram 4GB) @{ Name = 'C:'; FreeBytes = [long]100GB; Steam = $false })
        $v = Get-CanRunVerdict $rows
        $v.Kind | Should -Be 'no'
        @($v.Keys) | Should -Contain 'ram'
    }
}

Describe 'Steam URLs' {
    It 'Get-SteamSearchUrl trims and escapes the search text' {
        Get-SteamSearchUrl '  Half Life & más ' |
            Should -BeExactly 'https://store.steampowered.com/api/storesearch/?term=Half%20Life%20%26%20m%C3%A1s&l=english&cc=US'
    }
    It 'Get-SteamSearchUrl escapes # ? / and = so they stay in the term' {
        $u = Get-SteamSearchUrl 'a#b?c=d/e'
        $u | Should -BeExactly 'https://store.steampowered.com/api/storesearch/?term=a%23b%3Fc%3Dd%2Fe&l=english&cc=US'
    }
    It 'Get-SteamSearchUrl accepts 100 characters' {
        Get-SteamSearchUrl ('a' * 100) | Should -Match ('term=' + 'a' * 100 + '&')
    }
    It 'Get-SteamSearchUrl rejects <Name>' -TestCases @(
        @{ Name = 'an empty string';  Value = '' }
        @{ Name = 'only whitespace';  Value = "  `t`n " }
        @{ Name = 'null';             Value = $null }
        @{ Name = '101 characters';   Value = ('a' * 101) }
    ) {
        { Get-SteamSearchUrl $Value } | Should -Throw
    }
    It 'Get-SteamDetailsUrl and Get-SteamStoreUrl build the fixed URLs' {
        Get-SteamDetailsUrl '440' | Should -BeExactly 'https://store.steampowered.com/api/appdetails?appids=440&l=english&cc=US&filters=basic'
        Get-SteamStoreUrl 440 | Should -BeExactly 'https://store.steampowered.com/app/440/'
    }
    It 'appid <Name> is rejected' -TestCases @(
        @{ Name = '12a';               Value = '12a' }
        @{ Name = '1e3';               Value = '1e3' }
        @{ Name = 'with a newline';    Value = "440`n" }
        @{ Name = 'negative';          Value = '-1' }
        @{ Name = '11 digits';         Value = '12345678901' }
        @{ Name = 'with a slash';      Value = '440/../1' }
        @{ Name = 'empty';             Value = '' }
        @{ Name = 'null';              Value = $null }
    ) {
        { Get-SteamDetailsUrl $Value } | Should -Throw
        { Get-SteamStoreUrl $Value } | Should -Throw
    }
    It 'Test-SteamUrl accepts the URLs this tool builds' {
        Test-SteamUrl (Get-SteamSearchUrl 'portal') | Should -BeTrue
        Test-SteamUrl (Get-SteamDetailsUrl 440) | Should -BeTrue
    }
    It 'Test-SteamUrl rejects <Name>' -TestCases @(
        @{ Name = 'http';                Value = 'http://store.steampowered.com/api/appdetails?appids=1' }
        @{ Name = 'another host';        Value = 'https://evil.example/api/appdetails?appids=1' }
        @{ Name = 'a look-alike host';   Value = 'https://store.steampowered.com.evil.example/api/x' }
        @{ Name = 'userinfo before @';   Value = 'https://store.steampowered.com@evil.example/api/x' }
        @{ Name = 'an @ later on';       Value = 'https://store.steampowered.com/api/x@evil.example' }
        @{ Name = 'the host in a query'; Value = 'https://evil.example/?u=https://store.steampowered.com/api/' }
        @{ Name = 'uppercase scheme';    Value = 'HTTPS://store.steampowered.com/api/x' }
        @{ Name = 'a space';             Value = 'https://store.steampowered.com/api/x y' }
        @{ Name = 'a quote';             Value = 'https://store.steampowered.com/api/x"y' }
        @{ Name = 'outside /api/';       Value = 'https://store.steampowered.com/app/440/' }
        @{ Name = 'empty';               Value = '' }
        @{ Name = 'null';                Value = $null }
    ) {
        Test-SteamUrl $Value | Should -BeFalse
    }
}

Describe 'Read-SteamSearch' {
    It 'returns nothing for an empty search' {
        # Read-SteamSearch returns the list as one object (", $out"), as the page assigns it; @() around it would nest it
        $r = Read-SteamSearch ('{"total":0,"items":[]}' | ConvertFrom-Json)
        $r.Count | Should -Be 0
    }
    It 'keeps at most 8 of 10 items, with Id as int' {
        $items = (1..10 | ForEach-Object { '{"type":"app","name":"Juego ' + $_ + '","id":' + (100 + $_) + '}' }) -join ','
        $r = Read-SteamSearch ('{"total":10,"items":[' + $items + ']}' | ConvertFrom-Json)
        $r.Count | Should -Be 8
        $r[0].Id | Should -BeOfType [int]
        $r[0].Id | Should -Be 101
        $r[0].Name | Should -Be 'Juego 1'
    }
    It 'drops a non-numeric id and an empty name, and cuts long names to 120' {
        $long = 'n' * 300
        $j = '{"total":3,"items":[{"name":"Malo","id":"12a"},{"name":"","id":5},{"name":"' + $long + '","id":7}]}'
        $r = Read-SteamSearch ($j | ConvertFrom-Json)
        $r.Count | Should -Be 1
        $r[0].Id | Should -Be 7
        $r[0].Name.Length | Should -BeLessOrEqual 120
    }
}

Describe 'Read-SteamDetails' {
    It 'is not Ok when success is false' {
        (Read-SteamDetails ('{"440":{"success":false}}' | ConvertFrom-Json) '440').Ok | Should -BeFalse
    }
    It 'is not Ok when the appid is not in the answer' {
        (Read-SteamDetails ('{"10":{"success":true,"data":{"name":"Otro"}}}' | ConvertFrom-Json) '440').Ok | Should -BeFalse
    }
    It 'gives empty texts when pc_requirements is []' {
        $d = Read-SteamDetails ('{"440":{"success":true,"data":{"name":"Juego","pc_requirements":[]}}}' | ConvertFrom-Json) '440'
        $d.Ok | Should -BeTrue
        $d.Name | Should -Be 'Juego'
        $d.MinText | Should -Be ''
        $d.RecText | Should -Be ''
    }
    It 'cleans the minimum HTML and leaves RecText empty when only minimum is there' {
        $j = '{"440":{"success":true,"data":{"name":"Juego","pc_requirements":{"minimum":"<strong>Minimum:</strong><br><ul><li><strong>Memory:</strong> 8 GB RAM</li></ul>"}}}}'
        $d = Read-SteamDetails ($j | ConvertFrom-Json) '440'
        $d.Ok | Should -BeTrue
        $d.MinText | Should -Match '(?m)^Memory: 8 GB RAM$'
        $d.MinText | Should -Not -Match '[<>]'
        $d.RecText | Should -Be ''
    }
    It 'reads both blocks' {
        $j = '{"440":{"success":true,"data":{"name":"Juego","pc_requirements":{"minimum":"<p>Memory: 8 GB RAM</p>","recommended":"<p>Memory: 16 GB RAM</p>"}}}}'
        $d = Read-SteamDetails ($j | ConvertFrom-Json) '440'
        $d.MinText | Should -Match '8 GB RAM'
        $d.RecText | Should -Match '16 GB RAM'
    }
}

Describe 'Review fixes: parser and verdicts' {
    It 'keeps the recommended block when Steam titles it' {
        $j = '{"440":{"success":true,"data":{"name":"Juego","pc_requirements":{"minimum":"<strong>Minimum:</strong><br><ul><li>Memory: 8 GB RAM</li></ul>","recommended":"<strong>Recommended:</strong><br><ul><li>Memory: 16 GB RAM</li></ul>"}}}}'
        $b = Get-SteamReqBlocks (Read-SteamDetails ($j | ConvertFrom-Json) '440')
        $b.Min | Should -Be 'Memory: 8 GB RAM'
        $b.Rec | Should -Be 'Memory: 16 GB RAM'
    }
    It 'takes the recommended part of a minimum block that holds both' {
        $b = Get-SteamReqBlocks @{ MinText = "Minimum:`nMemory: 8 GB`nRecommended:`nMemory: 16 GB"; RecText = '' }
        $b.Min | Should -Be 'Memory: 8 GB'
        $b.Rec | Should -Be 'Memory: 16 GB'
    }
    It 'reads <Text> as <Mib> MB' -TestCases @(
        @{ Text = 'Memory: 2,048 MB RAM'; Mib = 2048 }
        @{ Text = 'Memoria: 1.024 MB'; Mib = 1024 }
        @{ Text = 'Memory: 1,5 GB'; Mib = 1536 }
    ) {
        (Read-ReqText $Text).RamBytes | Should -Be ([long]$Mib * 1MB)
    }
    It 'does not let a stray 32 cancel 64-bit' {
        (Read-ReqText 'OS: Windows 10 64-bit (build 19032 or later)').Needs64 | Should -BeTrue
    }
    It 'does not ask for 64-bit with <Text>' -TestCases @(@{ Text = 'OS: Windows 7 32/64-bit' }, @{ Text = 'OS: Windows 10 32-bit or 64-bit' }, @{ Text = 'OS: Windows 10 x86 / x64' }) {
        (Read-ReqText $Text).Needs64 | Should -BeNullOrEmpty
    }
    It 'returns unknown when the PC value is <Have>' -TestCases @(@{ Have = 0 }, @{ Have = -5 }) {
        Compare-ReqBytes 100 $Have 0 | Should -Be 'unknown'
    }
    It 'reads video memory as VRAM, not RAM: <Text>' -TestCases @(
        @{ Text = '2 GB de memoria de vídeo' }
        @{ Text = 'Video Memory: 2 GB' }
        @{ Text = 'Memoria de vídeo: 2048 MB' }
    ) {
        $r = Read-ReqText $Text
        $r.VramBytes | Should -Be (2 * $GB)
        $r.RamBytes | Should -BeNullOrEmpty
    }
    It 'reads "8 GB of RAM"' {
        (Read-ReqText 'You need 8 GB of RAM.').RamBytes | Should -Be (8 * $GB)
    }
    It 'prefers a discrete card over an integrated one with more VRAM' {
        $g = Select-CanRunGpu @(@{ Name = 'APU'; PnpId = 'PCI\VEN_1002'; VramBytes = 8GB; Integrated = $true }, @{ Name = 'RTX'; PnpId = 'PCI\VEN_10DE'; VramBytes = 6GB })
        $g.Name | Should -Be 'RTX'
    }
    It 'gives VRAM unknown on an integrated GPU' {
        $spec = [pscustomobject]@{ RamBytes = 16GB; Build = 22631; Is64 = $true; IsArm = $false; Cpu = 'c'; Gpu = 'UHD'; GpuVramBytes = 128MB; GpuIntegrated = $true }
        $row = @(Get-CanRunRows (Read-ReqText 'VRAM: 2 GB') $null $spec $null) | Where-Object { $_.Key -eq 'vram' }
        $row.MinV | Should -Be 'unknown'
    }
    It 'does not take VRAM from the line before ("RAM 4 GB" then "VRAM 6 GB")' {
        (Read-ReqText "RAM 4 GB`nVRAM 6 GB").VramBytes | Should -Be (6 * $GB)
        (Read-ReqText "Needs 4 GB`nVRAM").VramBytes | Should -BeNullOrEmpty
    }
    It 'reads "8 GB+ RAM" without a label' {
        (Read-ReqText '8 GB+ RAM').RamBytes | Should -Be (8 * $GB)
    }
}

Describe 'Review fixes: remote text' {
    It 'cleans <Name> in under 2 s' -TestCases @(
        @{ Name = '2 MB of <';        Text = ('<' * 2MB) }
        @{ Name = 'unclosed scripts'; Text = ('<script>' * 250000) }
        @{ Name = 'unclosed styles';  Text = ('<style>a' * 200000) }
    ) {
        $sw = [Diagnostics.Stopwatch]::StartNew()
        $null = ConvertFrom-ReqHtml $Text
        $sw.Elapsed.TotalSeconds | Should -BeLessThan 2
    }
    It 'still drops closed script and style blocks' {
        ConvertFrom-ReqHtml 'a<script>x()</script>b<STYLE>p{}</style >c' | Should -Be 'a b c'
    }
    It 'removes invisible and direction characters from names and texts' {
        $rlo = [string][char]0x202E; $zw = [string][char]0x200B
        $j = '{"items":[{"id":7,"name":"Ga' + $rlo + 'me' + $zw + '"}]}'
        (Read-SteamSearch ($j | ConvertFrom-Json))[0].Name | Should -Be 'Game'
        ConvertFrom-ReqHtml ('RAM' + $rlo + ': 8 GB') | Should -Be 'RAM: 8 GB'
    }
    It 'rejects non-ASCII digits in an app id' {
        { Get-SteamDetailsUrl ([string][char]0x0661 + '23') } | Should -Throw
        { Get-SteamStoreUrl ([string][char]0x0661 + '23') } | Should -Throw
    }
}

Describe 'tool.ps1 and tool.json static safety' {
    BeforeAll {
        $script:Raw = [IO.File]::ReadAllText($CrPath)
        # code without comments, so a comment that names a forbidden API does not fail the test
        $script:Code = ($CrTokens | Where-Object { $_.Kind -ne 'Comment' } | ForEach-Object { $_.Text }) -join ' '
        $script:Cmds = @($CrAst.FindAll({ param($a) $a -is [Management.Automation.Language.CommandAst] }, $true) | ForEach-Object { $_.GetCommandName() })
    }
    It 'does not need administrator rights' {
        $j = Read-JsonFile $CrJson
        $j.id | Should -Be 'canrun'
        $j.requiresAdmin | Should -BeFalse
        $j.requiresAdmin | Should -BeOfType [bool]
    }
    It 'calls no Confirm-Admin, Invoke-Expression or iex' {
        $Cmds | Where-Object { $_ -in 'Confirm-Admin', 'Invoke-Expression', 'iex' } | Should -BeNullOrEmpty
    }
    It 'uses no <Api>' -TestCases @(@{ Api = 'XamlReader' }, @{ Api = 'WebBrowser' }, @{ Api = 'CookieContainer' }, @{ Api = 'ServerCertificateValidationCallback' }) {
        $Code | Should -Not -Match ([regex]::Escape($Api))
    }
    It 'a game name sent from My games only fills the box: no search, no Steam call' {
        $fn = @($CrAst.FindAll({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq 'Use-CanRunPrefill' }, $true))
        $fn.Count | Should -Be 1
        $called = @($fn[0].FindAll({ param($a) $a -is [Management.Automation.Language.CommandAst] }, $true) | ForEach-Object { $_.GetCommandName() })
        $called | Where-Object { $_ -in 'Start-CanRunSearch', 'Invoke-CanRunSearch', 'Start-CanRunDetails', 'Invoke-SteamGet', 'Start-Bg', 'Set-CanRunChoice' } | Should -BeNullOrEmpty
        $fn[0].Extent.Text | Should -Match '\$script:CrPrefill\s*=\s*\$null'
        # read each time the cached page is shown, not only when it is built
        $page = @($CrAst.FindAll({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq 'New-CanRunPage' }, $true))[0].Extent.Text
        $page | Should -Match 'Add_IsVisibleChanged\(\{[^}]*Use-CanRunPrefill'
    }
    It 'creates one HttpWebRequest and turns redirects off' {
        ([regex]::Matches($Raw, 'HttpWebRequest\]::Create')).Count | Should -Be 1
        $Raw | Should -Match 'AllowAutoRedirect\s*=\s*\$false'
    }
}

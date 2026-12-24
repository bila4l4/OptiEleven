# The search box (Ctrl+K): the words people use, with the real tools, tweaks, repairs and apps, find the right entry. Without a window.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $tk = $null; $er = $null
    $core = [Management.Automation.Language.Parser]::ParseFile($CorePath, [ref]$tk, [ref]$er)
    foreach ($n in 'Get-PlainText', 'Get-SearchIndex', 'Find-SearchHits') {
        $f = $core.Find({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq $n }, $true)
        . ([scriptblock]::Create($f.Extent.Text))
    }
    # the tables, as they are in the files
    $table = { param($Ast, $Name) $Ast.Find({ param($a) $a -is [Management.Automation.Language.AssignmentStatementAst] -and $a.Left.Extent.Text -eq $Name }, $true).Extent.Text }
    . ([scriptblock]::Create((& $table $core '$ToolDefs')))
    foreach ($t in @('install', '$AppCatalog'), @('repair', '$RepairDefs')) { $x = [Management.Automation.Language.Parser]::ParseFile((Join-Path $ToolsDir "$($t[0])\tool.ps1"), [ref]$tk, [ref]$er); . ([scriptblock]::Create((& $table $x $t[1]))) }
    $dict = (Read-CaseSensitiveJson $LangPath)['strings']
    function New-Index([string]$Lang) {
        $script:Lang = $Lang
        function T($s) { $e = if ($script:Lang -eq 'en' -and $dict.ContainsKey([string]$s)) { $dict[[string]$s] }; if ($e) { $e } else { $s } }
        $Pages = [ordered]@{ 'c-x' = @{ Label = 'X'; Title = 'X'; Desc = 'X'; Hub = @('home') }; tools = @{ Label = 'Copias y perfiles'; Desc = 'Punto de restauración, perfiles para otros equipos y copias de seguridad.'; Icon = 'archive' } }
        foreach ($f in Get-ChildItem $ToolsDir -Filter tool.json -Recurse) { $j = Read-JsonFile $f.FullName; $Pages[$j.id] = @{ Label = $j.name.$Lang; Title = $j.title.$Lang; Desc = $j.summary.$Lang; Icon = $j.icon; Tool = $j } }
        $TweakIcons = @{}; $script:Rows = @{}
        foreach ($f in Get-ChildItem $TweaksDir -Filter *.tweak.json -Recurse) {
            $j = Read-JsonFile $f.FullName; if (-not $Pages.Contains($j.category)) { $Pages[$j.category] = @{ Label = $j.category; Title = $j.category; Desc = ''; Icon = 'x' } }
            $script:Rows[$j.id] = @{ Tweak = @{ Id = $j.id; Cat = $j.category; Name = $j.name.$Lang; Desc = $j.summary.$Lang; Also = "$($j.name.es) $($j.name.en) $($j.keywords)" } }
        }
        Get-SearchIndex
    }
    $script:Index = @{ es = @(New-Index 'es'); en = @(New-Index 'en') }
    function Find-Name([string]$Lang, [string]$Query) { @(Find-SearchHits $script:Index[$Lang] $Query | ForEach-Object { if ($_.Tweak) { $_.Tweak } elseif ($_.App) { "app:$($_.App)" } elseif ($_.Rank) { "$($_.Key):$($_.Name)" } else { $_.Key } }) }
}

Describe 'Search' {
    It 'has the pages, the tweaks, the repairs and the apps' {
        foreach ($l in 'es', 'en') {
            $i = $script:Index[$l]
            @($i | Where-Object Tweak).Count | Should -Be @(Get-ChildItem $TweaksDir -Filter *.tweak.json -Recurse).Count
            @($i | Where-Object App).Count | Should -BeGreaterThan 90
            @($i | Where-Object { $_.Key -eq 'repair' }).Count | Should -Be ($RepairDefs.Count + 1)
            @($i | Where-Object { -not $_.Name -or -not $_.Icon }).Count | Should -Be 0
        }
    }
    It 'ignores accents and capitals' {
        Get-PlainText 'ÁÉÍÓÚ Ñ ü' | Should -Be 'aeiou n u'
        (Find-Name es 'raton')[0] | Should -Be 'game-mouse'
        (Find-Name es 'RATÓN')[0] | Should -Be 'game-mouse'
    }
    It '<Lang>: "<Query>" finds <Is> among the first three' -ForEach @(
        @{ Lang = 'es'; Query = 'lag'; Is = 'network' }, @{ Lang = 'es'; Query = 'internet'; Is = 'network' }, @{ Lang = 'es'; Query = 'ping'; Is = 'network' }
        @{ Lang = 'es'; Query = 'pantalla azul'; Is = 'crashes' }, @{ Lang = 'es'; Query = 'se reinicia solo'; Is = 'crashes' }, @{ Lang = 'es'; Query = 'tirones'; Is = 'fps' }
        @{ Lang = 'es'; Query = 'fps'; Is = 'fps' }, @{ Lang = 'es'; Query = 'por qué va lento mi juego'; Is = 'booster' }, @{ Lang = 'es'; Query = 'virus'; Is = 'filecheck' }
        @{ Lang = 'es'; Query = 'disco lleno'; Is = 'cleanup' }, @{ Lang = 'es'; Query = 'xmp'; Is = 'hardware' }, @{ Lang = 'es'; Query = 'iconos'; Is = 'repair:Reconstruir la caché de iconos' }
        @{ Lang = 'es'; Query = 'bateria'; Is = 'repair:Informe de la batería' }, @{ Lang = 'es'; Query = 'punto de restauracion'; Is = 'tools:Punto de restauración' }
        @{ Lang = 'es'; Query = 'discord'; Is = 'app:Discord' }, @{ Lang = 'es'; Query = 'copilot'; Is = 'priv-ai' }, @{ Lang = 'es'; Query = 'bloatware'; Is = 'app-debloat' }
        @{ Lang = 'es'; Query = 'clic derecho'; Is = 'ui-context' }, @{ Lang = 'es'; Query = 'mouse'; Is = 'game-mouse' }, @{ Lang = 'es'; Query = 'deshacer'; Is = 'history' }
        @{ Lang = 'en'; Query = 'blue screen'; Is = 'crashes' }, @{ Lang = 'en'; Query = 'stutter'; Is = 'fps' }, @{ Lang = 'en'; Query = 'my pc is slow'; Is = 'booster' }
        @{ Lang = 'en'; Query = 'disk full'; Is = 'cleanup' }, @{ Lang = 'en'; Query = 'mouse'; Is = 'game-mouse' }, @{ Lang = 'en'; Query = 'restore point'; Is = 'tools:Restore point' }
        @{ Lang = 'en'; Query = 'steam'; Is = 'app:Steam' }, @{ Lang = 'en'; Query = 'startup'; Is = 'startup' }, @{ Lang = 'en'; Query = 'reset network'; Is = 'repair:Reset the network' }
    ) {
        $r = @(Find-Name $Lang $Query); $r | Select-Object -First 3 | Should -Contain $Is -Because ($r -join ', ')
    }
    It 'shows twelve at most, and nothing for nothing' {
        @(Find-Name es 'a').Count | Should -Be 12
        @(Find-Name es '  ').Count | Should -Be 0; @(Find-Name es 'zzzqqq').Count | Should -Be 0; @(Find-Name es 'zzz qqq').Count | Should -Be 0
    }
    It 'is quick enough to run on every key' {
        $ms = (Measure-Command { 1..10 | ForEach-Object { [void](Find-Name es 'por que va lento') } }).TotalMilliseconds / 10
        $ms | Should -BeLessThan 150
    }
}

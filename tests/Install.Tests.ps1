# "Install apps" tool: the pure helpers of engine.ps1 and tool.ps1 and static checks of how winget is called.
# Only reads tools/install/engine.ps1 and tool.ps1: the helpers are extracted from the AST and dot-sourced, so winget, the page,
# WPF, scheduled tasks or the network never run.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $script:InstDir = Join-Path $ToolsDir 'install'
    function Read-Ast([string]$Path) {
        $tk = $null; $er = $null
        $ast = [Management.Automation.Language.Parser]::ParseFile($Path, [ref]$tk, [ref]$er)
        if ($er.Count) { throw "$Path does not parse: $($er[0].Message)" }
        $ast
    }
    $script:EngAst = Read-Ast (Join-Path $script:InstDir 'engine.ps1')
    $script:ToolAst = Read-Ast (Join-Path $script:InstDir 'tool.ps1')

    function Import-Functions($Ast, [string[]]$Names) {
        $defs = @($Ast.EndBlock.Statements | Where-Object { $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $Names -contains $_.Name })
        $missing = @($Names | Where-Object { $defs.Name -notcontains $_ })
        if ($missing.Count) { throw "missing functions: $($missing -join ', ')" }
        ($defs | ForEach-Object { $_.Extent.Text }) -join "`n`n"
    }
    . ([scriptblock]::Create((Import-Functions $script:EngAst 'Get-WingetResult', 'Test-WingetId', 'Get-WingetInstallArgs')))
    . ([scriptblock]::Create((Import-Functions $script:ToolAst 'Test-AppMatch', 'Test-AppShown', 'Get-InstalledApps')))

    # the catalog is a literal: only hashtables, arrays and strings, so evaluating its text runs nothing else
    $cat = @($script:ToolAst.EndBlock.Statements | Where-Object {
        $_ -is [Management.Automation.Language.AssignmentStatementAst] -and $_.Left.Extent.Text -eq '$AppCatalog' }) | Select-Object -First 1
    if (-not $cat) { throw 'tool.ps1 has no $AppCatalog' }
    $script:Catalog = & ([scriptblock]::Create($cat.Right.Extent.Text))
    $script:Apps = @($script:Catalog.Values | ForEach-Object { $_ })

    function Get-CommandNames($Ast) {
        @($Ast.FindAll({ param($a) $a -is [Management.Automation.Language.CommandAst] }, $true) | ForEach-Object { $_.GetCommandName() } | Where-Object { $_ })
    }
    $script:ToolText = [IO.File]::ReadAllText((Join-Path $script:InstDir 'tool.ps1'))
    $script:EngText = [IO.File]::ReadAllText((Join-Path $script:InstDir 'engine.ps1'))
}

Describe 'Get-WingetResult' {
    It 'reads <Code> as <Kind> <Reason>' -TestCases @(
        @{ Code = 0; Kind = 'ok'; Reason = $null }
        @{ Code = -1978335135; Kind = 'already'; Reason = $null }
        @{ Code = -1978335189; Kind = 'already'; Reason = $null }
        @{ Code = -1978334967; Kind = 'reboot'; Reason = $null }
        @{ Code = -1978335217; Kind = 'fail'; Reason = 'oldwinget' }
        @{ Code = 0x41303; Kind = 'fail'; Reason = 'account' }
        @{ Code = 0x41301; Kind = 'fail'; Reason = 'slow' }
        @{ Code = -1978335212; Kind = 'fail'; Reason = 'notfound' }
        @{ Code = -1978335146; Kind = 'retry'; Reason = '0x8A150056' }
        @{ Code = -1978335232; Kind = 'fail'; Reason = '0x8A150000' }
        @{ Code = 1; Kind = 'fail'; Reason = '0x00000001' }
    ) {
        param($Code, $Kind, $Reason)
        $r = Get-WingetResult $Code
        $r.Kind | Should -Be $Kind
        $r.Reason | Should -Be $Reason
    }
}

Describe 'winget ids and arguments' {
    It 'finds the catalog' { $script:Apps.Count | Should -BeGreaterThan 50 }

    It 'every catalog id is letters, digits, dot, plus or dash' {
        $bad = @($script:Apps | Where-Object { [string]$_.Id -cnotmatch '\A[A-Za-z0-9.+-]+\z' } | ForEach-Object Id)
        $bad | Should -BeNullOrEmpty
    }

    It 'no catalog entry carries extra winget arguments' {
        @($script:Apps | Where-Object { $_.ContainsKey('Args') }) | Should -BeNullOrEmpty
    }

    It 'Test-WingetId rejects <Id>' -TestCases @(
        @{ Id = 'a b' }, @{ Id = 'x;calc' }, @{ Id = "x'y" }, @{ Id = 'x$(y)' }, @{ Id = '' }, @{ Id = "Valve.Steam`n" }
    ) {
        param($Id)
        Test-WingetId $Id | Should -BeFalse
    }

    It 'Test-WingetId accepts the catalog ids' {
        @($script:Apps | Where-Object { -not (Test-WingetId $_.Id) }) | Should -BeNullOrEmpty
    }

    It 'the install arguments are an array with the id as one element' {
        $a = Get-WingetInstallArgs 'Notepad++.Notepad++'
        $a[0] | Should -Be 'install'
        $a[$a.IndexOf('--id') + 1] | Should -BeExactly 'Notepad++.Notepad++'
        $a | Should -Contain '--source'
        $a | Should -Not -Contain '--location'
    }

    It 'no Invoke-Expression or iex in engine.ps1 and tool.ps1' {
        @(Get-CommandNames $script:EngAst) + @(Get-CommandNames $script:ToolAst) | Where-Object { $_ -in 'Invoke-Expression', 'iex' } | Should -BeNullOrEmpty
    }

    It 'no --location anywhere' {
        $script:ToolText | Should -Not -Match '--location'
        $script:EngText | Should -Not -Match '--location'
    }

    It 'winget list asks only the winget source' {
        $script:EngText | Should -Match "'list', '--id', \`$a\.Id, '-e', '--source', 'winget'"
    }
}

Describe 'search' {
    It 'does not throw with <Q>' -TestCases @(@{ Q = '[' }, @{ Q = 'C++ [' }, @{ Q = '*' }, @{ Q = '?]' }) {
        param($Q)
        { foreach ($a in $script:Apps) { [void](Test-AppMatch $a $Q $a.Name) } } | Should -Not -Throw
    }

    It 'finds by name, by winget id and by the translated name, without case' {
        $npp = $script:Apps | Where-Object Id -eq 'Notepad++.Notepad++'
        Test-AppMatch $npp 'notepad++' $npp.Name | Should -BeTrue
        $steam = $script:Apps | Where-Object Id -eq 'Valve.Steam'
        Test-AppMatch $steam 'valve.' $steam.Name | Should -BeTrue
        Test-AppMatch $steam 'Juego' 'Juego de prueba' | Should -BeTrue
        Test-AppMatch $steam 'photoshop' $steam.Name | Should -BeFalse
        Test-AppMatch $steam '' $steam.Name | Should -BeTrue
    }
    It 'the tabs show all, the chosen ones or the ones this PC has, together with what is typed' {
        function T($s) { $s }
        $steam = $script:Apps | Where-Object Id -eq 'Valve.Steam'; $npp = $script:Apps | Where-Object Id -eq 'Notepad++.Notepad++'
        $script:AppSearch = [pscustomobject]@{ Text = '' }; $script:AppInstalled = @('Valve.Steam')
        $script:AppSel = New-Object 'System.Collections.Generic.HashSet[string]'; [void]$script:AppSel.Add('Notepad++.Notepad++')
        $see = { param($View, $Text = '') $script:AppView = $View; $script:AppSearch.Text = $Text; "$(Test-AppShown $steam) $(Test-AppShown $npp)" }
        & $see 'all' | Should -Be 'True True'; & $see 'picked' | Should -Be 'False True'; & $see 'mine' | Should -Be 'True False'
        & $see 'all' 'steam' | Should -Be 'True False'; & $see 'picked' 'steam' | Should -Be 'False False'
        $script:AppInstalled = $null; & $see 'mine' | Should -Be 'False False'
    }

    It 'the page uses no wildcard match on the search text' {
        $script:ToolText | Should -Not -Match '-(not)?like "\*\$q\*"'
    }
}

Describe 'page safety' {
    It 'Instalar ahora and Actualizar todo ask for administrator first' {
        foreach ($b in 'AppBtnInstall', 'AppBtnUpgrade') {
            $m = [regex]::Match($script:ToolText, "\`$script:$b\.Add_Click\(\{(?s)(.{0,400})")
            $m.Success | Should -BeTrue
            $m.Groups[1].Value | Should -Match 'Confirm-Admin'
        }
    }

    It 'Actualizar todo asks before starting' {
        $m = [regex]::Match($script:ToolText, "\`$script:AppBtnUpgrade\.Add_Click\(\{(?s)(.{0,600})")
        $m.Groups[1].Value | Should -Match 'MessageBox\]::Show'
    }

    It 'the scan uses its own temp file each time and -LiteralPath' {
        $script:ToolText | Should -Not -Match "optieleven-winget\.json"
        $script:ToolText | Should -Match "'optieleven-winget-' \+ \[guid\]::NewGuid\(\)"
        $script:ToolText | Should -Not -Match 'Remove-Item \$A\.File'
    }

    It 'building the page again does not forget an install that is running' {
        $m = [regex]::Match($script:ToolText, '(?s)function New-AppsPage \{(.+?)AppBtnInstall\.Add_Click')
        $m.Success | Should -BeTrue
        $m.Groups[1].Value | Should -Not -Match 'App(Running|Packing) = \$false'
    }

    It 'the apps this PC has: only the ones of the list, and none while it is not known' {
        $AppCatalog = $script:Catalog
        $script:AppInstalled = @('Valve.Steam', 'Someone.NotInTheList', 'Git.Git')
        @(Get-InstalledApps).Id | Sort-Object | Should -Be @('Git.Git', 'Valve.Steam')
        $script:AppInstalled = $null
        @(Get-InstalledApps).Count | Should -Be 0
    }

    It 'a scheduled task that vanished is an error, not an installed app' {
        foreach ($c in 'Start-ScheduledTask', 'Get-ScheduledTask', 'Get-ScheduledTaskInfo') { $script:EngText | Should -Match "$c\b[^|\r\n)]*-ErrorAction Stop" }
    }

    It 'each group grid of app cards is added to the page' {
        # the cards go into $wrap: if the grid is never added, the page shows only the headings
        $script:ToolText | Should -Match '\$script:AppRoot\.Children\.Add\(\$wrap\)'
    }

    It 'the .exe is built in the background' {
        $m = [regex]::Match($script:ToolText, "\`$script:AppBtnPack\.Add_Click\(\{(?s)(.+?)\n    \}\)")
        $m.Groups[1].Value | Should -Match 'Start-Bg'
    }
}

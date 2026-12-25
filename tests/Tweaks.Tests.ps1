# Static checks of the tweak scripts (tools\tweaks\**\*.tweak.ps1) and of the app lists in the core: nothing runs,
# the files are only parsed. Covers the bug hunt findings BH-3, BH-9, BH-10, BH-11, BH-15 and BH-20.

BeforeDiscovery {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $script:Scripts = @(Get-ChildItem -LiteralPath $TweaksDir -Filter '*.tweak.ps1' -Recurse | ForEach-Object { @{ Name = $_.Name; Path = $_.FullName } })
}

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    function Get-ScriptAst([string]$Path) {
        $tk = $null; $er = $null
        $ast = [Management.Automation.Language.Parser]::ParseFile($Path, [ref]$tk, [ref]$er)
        if ($er.Count) { throw "$Path does not parse" }
        $ast
    }
    # the statement that holds $Node, directly inside a block, and the statement after it in that block
    function Get-NextStatement($Node) {
        $s = $Node
        while ($s.Parent -and -not ($s.Parent -is [Management.Automation.Language.StatementBlockAst] -or $s.Parent -is [Management.Automation.Language.NamedBlockAst])) { $s = $s.Parent }
        $list = @($s.Parent.Statements)
        for ($i = 0; $i -lt $list.Count - 1; $i++) { if ([object]::ReferenceEquals($list[$i], $s)) { return $list[$i + 1] } }
        $null
    }
}

Describe 'Tweak scripts check native commands (<Name>)' -ForEach $script:Scripts {

    It 'every powercfg or winget call is followed by a $LASTEXITCODE check, so a failure is not counted as done' {
        $ast = Get-ScriptAst $Path
        $bad = foreach ($c in $ast.FindAll({ param($a) $a -is [Management.Automation.Language.CommandAst] -and @('powercfg', 'winget') -contains $a.GetCommandName() }, $true)) {
            $next = Get-NextStatement $c
            if (-not $next -or $next.Extent.Text -notmatch '\$LASTEXITCODE') { "line $($c.Extent.StartLineNumber): $($c.Extent.Text)" }
        }
        $bad | Should -BeNullOrEmpty
    }

    It 'winget is only called after checking that it exists' {
        $ast = Get-ScriptAst $Path
        foreach ($c in $ast.FindAll({ param($a) $a -is [Management.Automation.Language.CommandAst] -and $a.GetCommandName() -eq 'winget' }, $true)) {
            $if = $c; while ($if -and $if -isnot [Management.Automation.Language.IfStatementAst]) { $if = $if.Parent }
            $if | Should -Not -BeNullOrEmpty
            $if.Clauses[0].Item1.Extent.Text | Should -Match 'Get-Command winget'
        }
    }
}

Describe 'Single tweaks' {

    It 'app-capabilities: the "done" marker is written only when nothing failed (BH-11)' {
        $text = [IO.File]::ReadAllText((Join-Path $TweaksDir 'Apps\app-capabilities.tweak.ps1'))
        $text | Should -Match 'catch \{ \$fail\+\+'
        $i = $text.IndexOf('if ($fail) { throw'); $j = $text.IndexOf("'capabilities.done') -Value")
        $i | Should -BeGreaterThan 0
        $j | Should -BeGreaterThan $i
    }

    It 'perf-ultimate: re-applying reuses the plan it made, and undo checks that the plan was deleted (BH-9, BH-15)' {
        $text = [IO.File]::ReadAllText((Join-Path $TweaksDir 'Rendimiento\perf-ultimate.tweak.ps1'))
        $text | Should -Match 'if \(\$bk\.Custom\.Created\) \{\s*\r?\n\s*powercfg /query \$bk\.Custom\.Created'
        $text | Should -Match 'powercfg /delete \$bk\.Custom\.Created \| Out-Null\s*\r?\n\s*if \(\$LASTEXITCODE -ne 0\) \{ throw'
    }
}

Describe 'App removal (BH-3)' {

    It 'the list removed by app-debloat (for every account, no undo) has no wildcards, apps used daily nor help tools' {
        $tk = $null; $er = $null
        $ast = [Management.Automation.Language.Parser]::ParseFile($CorePath, [ref]$tk, [ref]$er)
        $asg = $ast.EndBlock.Statements | Where-Object { $_ -is [Management.Automation.Language.AssignmentStatementAst] -and $_.Left.VariablePath.UserPath -eq 'DebloatApps' }
        $asg | Should -Not -BeNullOrEmpty
        $names = @($asg.Right.FindAll({ param($a) $a -is [Management.Automation.Language.StringConstantExpressionAst] }, $true) | ForEach-Object Value)
        $names.Count | Should -BeGreaterThan 20
        @($names | Where-Object { $_ -match '[*?]' }) | Should -BeNullOrEmpty
        foreach ($daily in 'MSTeams', 'Microsoft.OutlookForWindows', 'Microsoft.Todos', 'Microsoft.GetHelp', 'MicrosoftCorporationII.QuickAssist', 'MicrosoftCorporationII.MicrosoftFamily') { $names | Should -Not -Contain $daily }
    }
}

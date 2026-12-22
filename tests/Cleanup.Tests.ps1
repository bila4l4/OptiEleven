# "Cleanup" tool: the folder walker is extracted from the AST and tried on TestDrive (it only lists, it deletes nothing),
# plus static checks of the delete job. Nothing of the tool runs: no window, no services, no real folders.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $script:ClPath = Join-Path $ToolsDir 'cleanup\tool.ps1'
    $tk = $null; $er = $null
    $script:ClAst = [Management.Automation.Language.Parser]::ParseFile($script:ClPath, [ref]$tk, [ref]$er)
    if ($er.Count) { throw 'cleanup\tool.ps1 does not parse' }
    $def = $script:ClAst.EndBlock.Statements | Where-Object { $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $_.Name -eq 'Get-CleanTree' }
    if (-not $def) { throw 'cleanup\tool.ps1 has no Get-CleanTree' }
    . ([scriptblock]::Create($def.Extent.Text))
    function Get-FunctionAst([string]$Name) {
        $script:ClAst.Find({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq $Name }, $true)
    }
}

Describe 'Get-CleanTree' {

    BeforeAll {
        # TestDrive\clean\{a.tmp, sub\b.tmp, link -> TestDrive\outside}; outside\keep.txt must never be listed
        $script:Clean = Join-Path $TestDrive 'clean'
        $script:Outside = Join-Path $TestDrive 'outside'
        New-Item -ItemType Directory -Path (Join-Path $script:Clean 'sub'), $script:Outside -Force | Out-Null
        Set-Content -LiteralPath (Join-Path $script:Clean 'a.tmp') -Value 'a'
        Set-Content -LiteralPath (Join-Path $script:Clean 'sub\b.tmp') -Value 'b'
        Set-Content -LiteralPath (Join-Path $script:Outside 'keep.txt') -Value 'keep'
        New-Item -ItemType Junction -Path (Join-Path $script:Clean 'link') -Value $script:Outside | Out-Null
    }

    It 'lists the files of the folder and its subfolders' {
        $names = @(Get-CleanTree $script:Clean | ForEach-Object Name | Sort-Object)
        $names | Should -Be @('a.tmp', 'b.tmp')
    }

    It 'never enters a junction, neither for files nor for folders' {
        @(Get-CleanTree $script:Clean | Where-Object { $_.FullName -like '*keep.txt' }).Count | Should -Be 0
        $dirs = @(Get-CleanTree $script:Clean -Dirs | ForEach-Object FullName)
        $dirs | Should -Be @((Join-Path $script:Clean 'sub'))
    }

    It 'lists nothing when the folder itself is a junction or does not exist' {
        @(Get-CleanTree (Join-Path $script:Clean 'link')).Count | Should -Be 0
        @(Get-CleanTree (Join-Path $TestDrive 'missing')).Count | Should -Be 0
    }

    It 'gives the folders deepest first, so the empty ones can be removed one by one' {
        New-Item -ItemType Directory -Path (Join-Path $script:Clean 'sub\deep\deeper') -Force | Out-Null
        $dirs = @(Get-CleanTree $script:Clean -Dirs | ForEach-Object FullName)
        $dirs[0] | Should -Be (Join-Path $script:Clean 'sub\deep\deeper')
        $dirs[-1] | Should -Be (Join-Path $script:Clean 'sub')
    }
}

Describe 'Start-CleanJob (static)' {

    It 'walks folders only with Get-CleanTree, never with Get-ChildItem -Recurse' {
        foreach ($fn in 'Start-CleanJob', 'Invoke-CleanScan', 'Get-PathBytes') {
            $text = (Get-FunctionAst $fn).Extent.Text
            $text | Should -Not -Match 'Get-ChildItem[^\r\n|]*-Recurse'
            $text | Should -Match 'Get-CleanTree'
        }
    }

    It 'starts again only the services it stopped itself' {
        $text = (Get-FunctionAst 'Start-CleanJob').Extent.Text
        $text | Should -Match "Status -eq 'Running'"
        $text | Should -Match 'foreach \(\$svc in \$stopped\) \{ Start-Service'
        $text | Should -Not -Match 'foreach \(\$svc in \$j\.Services\) \{ Start-Service'
    }
}

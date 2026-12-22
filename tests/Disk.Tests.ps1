# "Disk space" tool: "delete for good" (Remove-DiskItem) is extracted from the AST and tried only on TestDrive,
# plus a static check of the delete job. Nothing else of the tool runs: no window, no scan, no real folders.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $script:DkPath = Join-Path $ToolsDir 'disk\tool.ps1'
    $tk = $null; $er = $null
    $script:DkAst = [Management.Automation.Language.Parser]::ParseFile($script:DkPath, [ref]$tk, [ref]$er)
    if ($er.Count) { throw 'disk\tool.ps1 does not parse' }
    $def = $script:DkAst.EndBlock.Statements | Where-Object { $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $_.Name -eq 'Remove-DiskItem' }
    if (-not $def) { throw 'disk\tool.ps1 has no Remove-DiskItem' }
    . ([scriptblock]::Create($def.Extent.Text))
}

Describe 'Remove-DiskItem' {

    BeforeEach {
        # TestDrive\<n>\game\{save.dat (read-only), sub\x.bin, link -> TestDrive\<n>\saves}; saves\slot1.sav must survive
        $script:Base = Join-Path $TestDrive ([guid]::NewGuid().ToString('N'))
        $script:Game = Join-Path $script:Base 'game'
        $script:Saves = Join-Path $script:Base 'saves'
        New-Item -ItemType Directory -Path (Join-Path $script:Game 'sub'), $script:Saves -Force | Out-Null
        Set-Content -LiteralPath (Join-Path $script:Game 'save.dat') -Value 'x'
        Set-ItemProperty -LiteralPath (Join-Path $script:Game 'save.dat') -Name IsReadOnly -Value $true
        Set-Content -LiteralPath (Join-Path $script:Game 'sub\x.bin') -Value 'x'
        Set-Content -LiteralPath (Join-Path $script:Saves 'slot1.sav') -Value 'keep'
        New-Item -ItemType Junction -Path (Join-Path $script:Game 'link') -Value $script:Saves | Out-Null
    }

    It 'deletes the folder, read-only files included, but not what a junction inside points to' {
        Remove-DiskItem $script:Game $false
        Test-Path -LiteralPath $script:Game | Should -BeFalse
        Test-Path -LiteralPath (Join-Path $script:Saves 'slot1.sav') | Should -BeTrue
    }

    It 'removes a selected junction itself without touching its target' {
        Remove-DiskItem (Join-Path $script:Game 'link') $false
        Test-Path -LiteralPath (Join-Path $script:Game 'link') | Should -BeFalse
        Test-Path -LiteralPath (Join-Path $script:Saves 'slot1.sav') | Should -BeTrue
    }

    It 'deletes a folder with a directory symlink inside without touching its target' {
        $sym = Join-Path $script:Game 'sym'
        try { New-Item -ItemType SymbolicLink -Path $sym -Value $script:Saves -ErrorAction Stop | Out-Null } catch { Set-ItResult -Skipped -Because 'creating symlinks needs developer mode or admin'; return }
        Remove-DiskItem $script:Game $false
        Test-Path -LiteralPath $script:Game | Should -BeFalse
        Test-Path -LiteralPath (Join-Path $script:Saves 'slot1.sav') | Should -BeTrue
    }

    It 'deletes a single read-only file' {
        Remove-DiskItem (Join-Path $script:Game 'save.dat') $true
        Test-Path -LiteralPath (Join-Path $script:Game 'save.dat') | Should -BeFalse
    }
}

Describe 'Start-DiskJob (static)' {

    It 'has no Remove-Item -Recurse: deleting goes through Remove-DiskItem' {
        $rec = $script:DkAst.FindAll({ param($a) $a -is [Management.Automation.Language.CommandAst] -and $a.GetCommandName() -eq 'Remove-Item' -and
                ($a.CommandElements | Where-Object { $_ -is [Management.Automation.Language.CommandParameterAst] -and $_.ParameterName -like 'r*' }) }, $true)
        @($rec).Count | Should -Be 0
        $job = $script:DkAst.Find({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq 'Start-DiskJob' }, $true)
        $job.Extent.Text | Should -Match 'Remove-DiskItem \$it\.Path'
    }
}

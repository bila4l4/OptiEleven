# "Cleanup" tool: the folder walker is extracted from the AST and tried on TestDrive (it only lists, it deletes nothing),
# plus static checks of the delete job. Nothing of the tool runs: no window, no services, no real folders.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $tk = $null; $er = $null
    # the engine (measures and deletes) and the page, read as one text
    $script:ClText = (@('engine.ps1', 'tool.ps1') | ForEach-Object { [IO.File]::ReadAllText((Join-Path $ToolsDir "cleanup\$_"), [Text.Encoding]::UTF8) }) -join "`n"
    $script:ClAst = [Management.Automation.Language.Parser]::ParseInput($script:ClText, [ref]$tk, [ref]$er)
    if ($er.Count) { throw 'cleanup does not parse' }
    foreach ($fn in 'Get-CleanTree', 'Test-CleanPath') {
        $def = $script:ClAst.EndBlock.Statements | Where-Object { $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $_.Name -eq $fn }
        if (-not $def) { throw "cleanup has no $fn" }
        . ([scriptblock]::Create($def.Extent.Text))
    }
    function Get-CleanWorkText { $script:ClAst.Find({ param($a) $a -is [Management.Automation.Language.AssignmentStatementAst] -and "$($a.Left)" -eq '$CleanJobWork' }, $true).Extent.Text }
    function Get-FunctionAst([string]$Name) {
        $script:ClAst.Find({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq $Name }, $true)
    }
}

Describe 'The delete itself, on test folders' {
    It 'deletes the files, never through a link, and an item with its own command runs in the same job' {
        function T($x) { $x }
        foreach ($fn in 'Get-PathBytes', 'Get-CleanWork') { . ([scriptblock]::Create((Get-FunctionAst $fn).Extent.Text)) }
        . ([scriptblock]::Create((Get-CleanWorkText)))
        $dir = Join-Path $TestDrive 'job'; $out = Join-Path $TestDrive 'job-out'; $own = Join-Path $TestDrive 'job-own'
        New-Item -ItemType Directory -Path "$dir\sub", $out, $own -Force | Out-Null
        [IO.File]::WriteAllBytes("$dir\a.tmp", [byte[]]::new(1000)); [IO.File]::WriteAllBytes("$dir\sub\b.tmp", [byte[]]::new(500)); [IO.File]::WriteAllBytes("$out\keep.txt", [byte[]]::new(9)); [IO.File]::WriteAllBytes("$own\c.bin", [byte[]]::new(300))
        New-Item -ItemType Junction -Path "$dir\link" -Value $out | Out-Null
        $clean = [scriptblock]::Create("Write-Log 'note' 'WARN'; [IO.File]::Delete('$own\c.bin')")
        $w = Get-CleanWork @(@{ Id = 'own'; Name = 'Own'; Paths = { $own }; Clean = $clean }, @{ Id = 'dir'; Name = 'Dir'; Paths = { $dir } })
        $ps = [powershell]::Create()   # another runspace, like the panel does: nothing of this one is visible there
        try { [void]$ps.AddScript($CleanJobWork.ToString()).AddArgument($w.A).AddParameter('P', $w.P); [void]$ps.Invoke(); $ps.Streams.Error.Count | Should -Be 0 } finally { $ps.Dispose() }
        $w.P.Bytes | Should -Be 1800
        $w.P.Index | Should -Be 2
        $w.P.Notes[0][0] | Should -Be 'note'
        Test-Path "$dir\a.tmp", "$dir\sub", "$own\c.bin" | Should -Be @($false, $false, $false)
        Test-Path "$out\keep.txt" | Should -BeTrue
        [IO.Directory]::Delete("$dir\link")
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
        foreach ($text in (Get-CleanWorkText), (Get-FunctionAst 'Invoke-CleanScan').Extent.Text, (Get-FunctionAst 'Get-PathBytes').Extent.Text) {
            $text | Should -Not -Match 'Get-ChildItem[^\r\n|]*-Recurse'
            $text | Should -Match 'Get-CleanTree'
        }
    }

    It 'starts again only the services it stopped itself' {
        $text = Get-CleanWorkText
        $text | Should -Match "Status -eq 'Running'"
        $text | Should -Match 'foreach \(\$svc in \$stopped\) \{ Start-Service'
        $text | Should -Not -Match 'foreach \(\$svc in \$j\.Services\) \{ Start-Service'
    }
}

Describe 'Test-CleanPath (checked right before each delete)' {

    BeforeAll {
        # TestDrive\wt\{own\f.tmp}; later "own" is swapped for a junction to TestDrive\sys (as a user could in C:\Windows\Temp)
        $script:Wt = Join-Path $TestDrive 'wt'
        $script:Sys = Join-Path $TestDrive 'sys'
        New-Item -ItemType Directory -Path (Join-Path $script:Wt 'own'), $script:Sys -Force | Out-Null
        Set-Content -LiteralPath (Join-Path $script:Wt 'own\f.tmp') -Value 'f'
        Set-Content -LiteralPath (Join-Path $script:Sys 'f.tmp') -Value 'system file'
    }

    It 'allows a file whose folders up to the cleaned folder are real folders' {
        Test-CleanPath (Join-Path $script:Wt 'own\f.tmp') $script:Wt | Should -BeTrue
        Test-CleanPath (Join-Path $script:Wt 'own\f.tmp') ($script:Wt + '\') | Should -BeTrue
    }

    It 'refuses a path outside the cleaned folder' {
        Test-CleanPath (Join-Path $script:Sys 'f.tmp') $script:Wt | Should -BeFalse
        Test-CleanPath ($script:Wt + 'x\f.tmp') $script:Wt | Should -BeFalse
    }

    It 'refuses once a folder on the way became a junction after the walk' {
        $listed = @(Get-CleanTree $script:Wt | ForEach-Object FullName)
        $listed | Should -Contain (Join-Path $script:Wt 'own\f.tmp')
        Remove-Item -LiteralPath (Join-Path $script:Wt 'own') -Recurse -Force
        New-Item -ItemType Junction -Path (Join-Path $script:Wt 'own') -Value $script:Sys | Out-Null
        foreach ($f in $listed) { Test-CleanPath $f $script:Wt | Should -BeFalse }
        Get-Content -LiteralPath (Join-Path $script:Sys 'f.tmp') | Should -Be 'system file'
    }

    It 'static: the delete job checks every file and folder with it, and gets it as text' {
        $text = Get-CleanWorkText
        $text | Should -Match 'if \(\$item\.PSIsContainer -and -not \(Test-CleanPath \$file\.FullName \$path\)\) \{ continue \}'
        $text | Should -Match 'if \(Test-CleanPath \$_\.FullName \$path\) \{ try \{ \[IO\.Directory\]::Delete'
        (Get-FunctionAst 'Get-CleanWork').Extent.Text | Should -Match 'Check = \$\{function:Test-CleanPath\}'
    }
}

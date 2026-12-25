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

Describe 'Temporary folders: the last 24 hours stay (-Old)' {
    BeforeAll {
        function T($x) { $x }
        . (Join-Path $ToolsDir 'cleanup\engine.ps1')   # only defines: functions, the items and the text of the job
        function Set-Age([string]$Path, [int]$Hours) {   # the file or folder and all that is in it, folders last
            $at = [DateTime]::UtcNow.AddHours(-$Hours)
            foreach ($x in @(Get-ChildItem -LiteralPath $Path -Recurse -Force -ErrorAction SilentlyContinue | Sort-Object { $_.FullName.Length } -Descending) + (Get-Item -LiteralPath $Path)) { $x.CreationTimeUtc = $at; $x.LastWriteTimeUtc = $at }
        }
        function New-Junk([string]$Path) { New-Item -ItemType Directory -Path (Split-Path $Path) -Force | Out-Null; [IO.File]::WriteAllBytes($Path, [byte[]]::new(100)) }
        function New-Temp([string]$Root) {
            foreach ($f in 'old.tmp', 'new.tmp', 'extracted.tmp', 'oldapp\a.dll', 'oldapp\data\b.bin', 'setup\setup.exe', 'setup\files\c.cab', 'running\lib.dll', 'running\data.json') { New-Junk "$Root\$f" }
            foreach ($f in 'old.tmp', 'extracted.tmp', 'oldapp', 'setup', 'running') { Set-Age "$Root\$f" 48 }
            [IO.File]::SetCreationTimeUtc("$Root\extracted.tmp", [DateTime]::UtcNow)          # extracted now, written years ago
            [IO.File]::SetLastWriteTimeUtc("$Root\setup\files\c.cab", [DateTime]::UtcNow)   # one file, deep in the folder of a setup
        }
    }
    It 'lists an old file and an old folder whole, and nothing of a folder with something recent or running in it' {
        $t = Join-Path $TestDrive 'age'; New-Temp $t
        $h = [IO.File]::Open("$t\running\lib.dll", 'Open', 'Read', 'Read')   # refuses writers, as Windows does with a loaded library
        try {
            @(Get-CleanTree $t -Old | ForEach-Object Name | Sort-Object) | Should -Be @('a.dll', 'b.bin', 'old.tmp')
            @(Get-CleanTree $t -Old -Dirs | ForEach-Object Name) | Should -Be @('data', 'oldapp')
            Get-PathBytes $t -Old | Should -Be 300
        } finally { $h.Dispose() }
        @(Get-CleanTree $t -Old | ForEach-Object Name | Sort-Object) | Should -Be @('a.dll', 'b.bin', 'data.json', 'lib.dll', 'old.tmp')
        @(Get-CleanTree $t).Count | Should -Be 9   # without -Old, all of it
    }
    It 'the job deletes exactly what was measured, with the folders left empty, and the rest stays' {
        $t = Join-Path $TestDrive 'agejob'; New-Temp $t
        $w = Get-CleanWork @(@{ Id = 't'; Name = 't'; Paths = { $t }; Old = $true })
        $size = Get-PathBytes $t -Old
        $ps = [powershell]::Create()
        try { [void]$ps.AddScript($CleanJobWork.ToString()).AddArgument($w.A).AddParameter('P', $w.P); [void]$ps.Invoke(); $ps.Streams.Error.Count | Should -Be 0 } finally { $ps.Dispose() }
        $size | Should -Be 500; $w.P.Bytes | Should -Be $size
        @(Get-ChildItem -LiteralPath $t | ForEach-Object Name | Sort-Object) | Should -Be @('extracted.tmp', 'new.tmp', 'setup')
        Test-Path "$t\setup\setup.exe", "$t\setup\files\c.cab" | Should -Be @($true, $true)
    }
    It 'never lists a whole drive, which is what a TEMP that points to one would clean' {
        Get-CleanTree "$env:SystemDrive\" | Select-Object -First 1 | Should -BeNullOrEmpty
    }
    It 'goes for the temporary folders, the crash reports and the downloads of Windows Update, and the page measures with it' {
        @($CleanItems | Where-Object { $_.Old } | ForEach-Object Id) | Should -Be @('temp-user', 'temp-win', 'wu', 'dumps')
        (Get-FunctionAst 'Invoke-CleanScan').Extent.Text | Should -Match 'Get-CleanTree \$path -Old:\$j\[3\]'
    }
}

Describe 'What is in use is left alone' {
    BeforeAll {
        function T($x) { $x }
        . (Join-Path $ToolsDir 'cleanup\engine.ps1')
        $script:Item = @{}; foreach ($i in $CleanItems) { $script:Item[$i.Id] = $i }
    }
    It 'with an update being installed or waiting for a restart there is nothing to delete and no service is stopped' {
        Mock Test-UpdateBusy { $true }
        Mock Stop-Service { }
        Mock Start-Service { }
        $w = Get-CleanWork @($script:Item['wu'])
        $w.A.Jobs[0].Paths.Count | Should -Be 0
        & $CleanJobWork $w.A $w.P
        Should -Invoke Stop-Service -Times 0 -Exactly
        Mock Test-UpdateBusy { $false }
        @(& $script:Item['wu'].Paths) | Should -Be @("$env:SystemRoot\SoftwareDistribution\Download")
    }
    It 'an open browser, Discord or Steam keeps its cache; the closed ones do not' {
        $keep = $env:LOCALAPPDATA, $env:APPDATA
        try {
            $env:LOCALAPPDATA = Join-Path $TestDrive 'local'; $env:APPDATA = Join-Path $TestDrive 'roaming'
            foreach ($d in 'Google\Chrome\User Data\Default\GPUCache', 'Microsoft\Edge\User Data\Default\GPUCache', 'Mozilla\Firefox\Profiles\x\cache2') { New-Item -ItemType Directory -Path "$env:LOCALAPPDATA\$d" -Force | Out-Null }
            Mock Get-Process { }
            $all = @(& $script:Item['browsers'].Paths)
            foreach ($n in 'Chrome', 'Edge', 'Firefox', 'Opera Stable', 'Opera GX') { @($all -match $n).Count | Should -BeGreaterThan 0 }
            @(& $script:Item['appcache'].Paths).Count | Should -Be 5
            Mock Get-Process { foreach ($n in 'chrome', 'opera', 'firefox', 'Discord') { [pscustomobject]@{ Name = $n } } }
            $left = @(& $script:Item['browsers'].Paths); $left.Count | Should -Be 1; $left[0] | Should -Match 'Edge'
            $left = @(& $script:Item['appcache'].Paths); $left.Count | Should -Be 2; @($left -match 'discord').Count | Should -Be 0
        } finally { $env:LOCALAPPDATA, $env:APPDATA = $keep }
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

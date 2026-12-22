# Uninstaller: the logic of engine.ps1 and tool.ps1 that can be checked without touching the PC.
# The functions are extracted from the AST and dot-sourced; files live in TestDrive; robocopy, the registry, processes,
# services and tasks are replaced by stubs. Uninstall.Tests.ps1 (real programs, administrator) is a separate file.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $script:UnDir = Join-Path $ToolsDir 'uninstall'
    function Read-Ast([string]$Path) {
        $tk = $null; $er = $null
        $ast = [Management.Automation.Language.Parser]::ParseFile($Path, [ref]$tk, [ref]$er)
        if ($er.Count) { throw "$Path does not parse: $($er[0].Message)" }
        $ast
    }
    function Import-Functions($Ast, [string[]]$Names) {
        $defs = @($Ast.EndBlock.Statements | Where-Object { $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $Names -contains $_.Name })
        $missing = @($Names | Where-Object { $defs.Name -notcontains $_ })
        if ($missing.Count) { throw "missing functions: $($missing -join ', ')" }
        ($defs | ForEach-Object { $_.Extent.Text }) -join "`n`n"
    }
    $script:EngPath = Join-Path $script:UnDir 'engine.ps1'
    $script:EngAst = Read-Ast $script:EngPath
    $script:EngText = [IO.File]::ReadAllText($script:EngPath, [Text.Encoding]::UTF8)
    . ([scriptblock]::Create((Import-Functions $script:EngAst 'Get-NormPath', 'Test-Inside', 'Copy-ThenDelete', 'Merge-Back', 'New-BackupName', 'Test-BackupName',
        'Test-FolderHasContent', 'Remove-Leftovers', 'Restore-Leftovers')))

    # a folder of a fake program, in TestDrive
    function New-FakeFolder([string]$Path) {
        New-Item -ItemType Directory -Path (Join-Path $Path 'sub') -Force | Out-Null
        Set-Content -LiteralPath (Join-Path $Path 'a.txt') 'a'; Set-Content -LiteralPath (Join-Path $Path 'sub\b.txt') 'b'; Set-Content -LiteralPath (Join-Path $Path 'z.txt') 'z'
    }
    function Read-Manifest([string]$Backup) { [IO.File]::ReadAllText((Join-Path $Backup 'backup.json'), [Text.Encoding]::UTF8) | ConvertFrom-Json }
    $script:FakeApp = [pscustomobject]@{ Name = 'Fake' }
    $script:NoOthers = [pscustomobject]@{ Others = @() }
}

Describe 'Uninstaller: a locked file while removing never loses the copy (RC-1)' {
    BeforeEach {
        # nothing real is stopped or listed; every item counts as removable here (that check has its own tests)
        function Get-Process { }
        function Stop-Process { }
        function Test-RemovableItem { $true }
        function Test-RemovablePath { $true }
    }
    AfterEach { if ($script:Lock) { $script:Lock.Dispose(); $script:Lock = $null } }

    It 'copy to another drive: when deleting the original fails half way, the copy stays whole and the error says partial' {
        $from = Join-Path $TestDrive 'game1'; $to = Join-Path $TestDrive 'bk1\files\1'
        New-FakeFolder $from; New-Item -ItemType Directory -Path (Split-Path $to) -Force | Out-Null
        # robocopy copies everything, then something (an antivirus, an overlay) opens one file before the delete
        function Invoke-Quiet { param($Exe) Copy-Item -LiteralPath $args[0] -Destination $args[1] -Recurse -Force; $script:Lock = [IO.File]::Open((Join-Path $args[0] 'z.txt'), 'Open', 'Read', 'None'); $global:LASTEXITCODE = 1 }
        $err = $null
        try { Copy-ThenDelete $from $to } catch { $err = $_ }
        $err | Should -Not -BeNullOrEmpty
        $err.Exception.Message | Should -BeLike 'partial:*'
        foreach ($f in 'a.txt', 'sub\b.txt', 'z.txt') { Test-Path -LiteralPath (Join-Path $to $f) | Should -BeTrue -Because $f }
        Test-Path -LiteralPath (Join-Path $from 'z.txt') | Should -BeTrue
    }
    It 'copy to another drive: when robocopy fails, the original is untouched and the half copy goes' {
        $from = Join-Path $TestDrive 'game2'; $to = Join-Path $TestDrive 'bk2\files\1'
        New-FakeFolder $from; New-Item -ItemType Directory -Path (Split-Path $to) -Force | Out-Null
        function Invoke-Quiet { param($Exe) New-Item -ItemType Directory -Path $args[1] -Force | Out-Null; Copy-Item -LiteralPath (Join-Path $args[0] 'a.txt') -Destination $args[1]; $global:LASTEXITCODE = 8 }
        { Copy-ThenDelete $from $to } | Should -Throw -ExpectedMessage 'robocopy 8'
        Test-Path -LiteralPath $to | Should -BeFalse
        foreach ($f in 'a.txt', 'sub\b.txt', 'z.txt') { Test-Path -LiteralPath (Join-Path $from $f) | Should -BeTrue -Because $f }
    }
    It 'with a partial: failure the item stays in backup.json marked partial and the copy folder is kept' {
        $src = Join-Path $TestDrive 'game3'; $root = Join-Path $TestDrive 'root3'
        New-FakeFolder $src
        function Move-Any([string]$From, [string]$To) { Copy-Item -LiteralPath $From -Destination $To -Recurse; Remove-Item -LiteralPath (Join-Path $From 'a.txt'); throw [IO.IOException]::new('partial: z.txt is in use') }
        $items = @([pscustomobject]@{ Kind = 'Folder'; Path = $src; Name = $null; Level = 'safe'; Why = 'dir'; Size = [double]10 })
        $r = Remove-Leftovers $script:FakeApp $items $script:NoOthers $root
        $r.Backup | Should -Not -BeNullOrEmpty
        Test-Path -LiteralPath $r.Backup | Should -BeTrue
        Test-Path -LiteralPath (Join-Path $r.Backup 'files\1\a.txt') | Should -BeTrue
        $j = Read-Manifest $r.Backup
        @($j.items).Count | Should -Be 1
        @($j.items)[0].path | Should -Be $src
        @($j.items)[0].partial | Should -BeTrue
        @($r.Failed).Count | Should -Be 1
        $r.Done | Should -Be 0
        @($r.PartialPaths) | Should -Be @($src)
        @($r.DonePaths) | Should -BeNullOrEmpty
    }
    It 'a failure before anything is moved drops the item and the empty copy folder' {
        $src = Join-Path $TestDrive 'game4'; $root = Join-Path $TestDrive 'root4'
        New-FakeFolder $src
        function Move-Any([string]$From, [string]$To) { throw [IO.IOException]::new('in use') }
        $r = Remove-Leftovers $script:FakeApp @([pscustomobject]@{ Kind = 'Folder'; Path = $src; Name = $null; Level = 'safe'; Why = 'dir'; Size = [double]1 }) $script:NoOthers $root
        $r.Backup | Should -Be ''
        @(Get-ChildItem -LiteralPath $root -Force) | Should -BeNullOrEmpty
        Test-Path -LiteralPath (Join-Path $src 'a.txt') | Should -BeTrue
    }
    It 'the copy folder is only deleted when its files\ is really empty' {
        $src = Join-Path $TestDrive 'game5'; $root = Join-Path $TestDrive 'root5'
        New-FakeFolder $src
        # a failure that is not "partial" but still left something inside files\
        function Move-Any([string]$From, [string]$To) { New-Item -ItemType Directory -Path $To -Force | Out-Null; Set-Content -LiteralPath (Join-Path $To 'half.txt') 'x'; throw [IO.IOException]::new('disk full') }
        $r = Remove-Leftovers $script:FakeApp @([pscustomobject]@{ Kind = 'Folder'; Path = $src; Name = $null; Level = 'safe'; Why = 'dir'; Size = [double]1 }) $script:NoOthers $root
        $r.Backup | Should -Not -BeNullOrEmpty
        Test-Path -LiteralPath (Join-Path $r.Backup 'files\1\half.txt') | Should -BeTrue
    }
    It 'restoring a partial folder puts back only what is missing and overwrites nothing' {
        $src = Join-Path $TestDrive 'game6'; $root = Join-Path $TestDrive 'root6'
        New-FakeFolder $src
        function Move-Any([string]$From, [string]$To) { Copy-Item -LiteralPath $From -Destination $To -Recurse; Remove-Item -LiteralPath (Join-Path $From 'a.txt'), (Join-Path $From 'sub') -Recurse; throw [IO.IOException]::new('partial: z.txt is in use') }
        $r = Remove-Leftovers $script:FakeApp @([pscustomobject]@{ Kind = 'Folder'; Path = $src; Name = $null; Level = 'safe'; Why = 'dir'; Size = [double]1 }) $script:NoOthers $root
        Set-Content -LiteralPath (Join-Path $src 'z.txt') 'changed since'
        # robocopy /XC /XN /XO: copies only the files that are not there
        function Invoke-Quiet { param($Exe) $s = $args[0]; $d = $args[1]
            foreach ($f in Get-ChildItem -LiteralPath $s -Recurse -File) { $t = Join-Path $d $f.FullName.Substring($s.Length + 1); if (-not (Test-Path -LiteralPath $t)) { New-Item -ItemType Directory -Path (Split-Path $t) -Force | Out-Null; Copy-Item -LiteralPath $f.FullName -Destination $t } }
            $global:LASTEXITCODE = 1 }
        @(Restore-Leftovers $r.Backup) | Should -BeNullOrEmpty
        Get-Content -LiteralPath (Join-Path $src 'a.txt') | Should -Be 'a'
        Get-Content -LiteralPath (Join-Path $src 'sub\b.txt') | Should -Be 'b'
        Get-Content -LiteralPath (Join-Path $src 'z.txt') | Should -Be 'changed since'
        Test-Path -LiteralPath $r.Backup | Should -BeFalse
    }
    It 'static: the delete after the copy is wrapped as partial, and the manifest entry is only dropped when it is not partial' {
        $script:EngText | Should -Match 'try \{ \[IO\.Directory\]::Delete\(\$From, \$true\) \} catch \{ throw \[IO\.IOException\]::new\("partial: '
        $script:EngText | Should -Match "if \(\`$_\.Exception\.Message -like 'partial:\*'\) \{ \`$rec\.partial = \`$true \} else \{ \[void\]\`$done\.Remove\(\`$rec\) \}"
        $script:EngText | Should -Match "-not \(Test-FolderHasContent \(Join-Path \`$bk 'files'\)\)"
    }
}

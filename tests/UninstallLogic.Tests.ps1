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
        'Test-FolderHasContent', 'Remove-Leftovers', 'Restore-Leftovers', 'ConvertFrom-InstallDate', 'Test-RegFileScope', 'Test-ProtectedLocation',
        'Test-RemovableKey', 'Test-RemovableItem', 'Remove-LeftoverBackup', 'Test-ReparsePath')))
    # engine.ps1 sets this at file level; only its functions are loaded here
    $WinDir = Split-Path -Parent ([Environment]::SystemDirectory)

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
    It 'restoring a partial folder puts back only what is missing, and the copy goes when the rest is the same file' {
        $src = Join-Path $TestDrive 'game6'; $root = Join-Path $TestDrive 'root6'
        New-FakeFolder $src
        function Move-Any([string]$From, [string]$To) { Copy-Item -LiteralPath $From -Destination $To -Recurse; Remove-Item -LiteralPath (Join-Path $From 'a.txt'), (Join-Path $From 'sub') -Recurse; throw [IO.IOException]::new('partial: z.txt is in use') }
        $r = Remove-Leftovers $script:FakeApp @([pscustomobject]@{ Kind = 'Folder'; Path = $src; Name = $null; Level = 'safe'; Why = 'dir'; Size = [double]1 }) $script:NoOthers $root
        # robocopy /XC /XN /XO: copies only the files that are not there
        function Invoke-Quiet { param($Exe) $s = $args[0]; $d = $args[1]
            foreach ($f in Get-ChildItem -LiteralPath $s -Recurse -File) { $t = Join-Path $d $f.FullName.Substring($s.Length + 1); if (-not (Test-Path -LiteralPath $t)) { New-Item -ItemType Directory -Path (Split-Path $t) -Force | Out-Null; Copy-Item -LiteralPath $f.FullName -Destination $t } }
            $global:LASTEXITCODE = 1 }
        @(Restore-Leftovers $r.Backup) | Should -BeNullOrEmpty
        Get-Content -LiteralPath (Join-Path $src 'a.txt') | Should -Be 'a'
        Get-Content -LiteralPath (Join-Path $src 'sub\b.txt') | Should -Be 'b'
        Get-Content -LiteralPath (Join-Path $src 'z.txt') | Should -Be 'z'
        Test-Path -LiteralPath $r.Backup | Should -BeFalse
    }
    It 'restoring a partial folder never drops a file of the copy that differs from the one in place (changed since, or made again by a reinstall)' {
        $src = Join-Path $TestDrive 'game7'; $root = Join-Path $TestDrive 'root7'
        New-FakeFolder $src
        function Move-Any([string]$From, [string]$To) { Copy-Item -LiteralPath $From -Destination $To -Recurse; Remove-Item -LiteralPath (Join-Path $From 'a.txt'), (Join-Path $From 'sub') -Recurse; throw [IO.IOException]::new('partial: z.txt is in use') }
        $r = Remove-Leftovers $script:FakeApp @([pscustomobject]@{ Kind = 'Folder'; Path = $src; Name = $null; Level = 'safe'; Why = 'dir'; Size = [double]1 }) $script:NoOthers $root
        Set-Content -LiteralPath (Join-Path $src 'z.txt') 'changed since'
        New-Item -ItemType Directory -Path (Join-Path $src 'sub') -Force | Out-Null; Set-Content -LiteralPath (Join-Path $src 'sub\b.txt') 'fresh default'
        function Invoke-Quiet { param($Exe) $s = $args[0]; $d = $args[1]
            foreach ($f in Get-ChildItem -LiteralPath $s -Recurse -File) { $t = Join-Path $d $f.FullName.Substring($s.Length + 1); if (-not (Test-Path -LiteralPath $t)) { New-Item -ItemType Directory -Path (Split-Path $t) -Force | Out-Null; Copy-Item -LiteralPath $f.FullName -Destination $t } }
            $global:LASTEXITCODE = 1 }
        $errs = @(Restore-Leftovers $r.Backup)
        $errs.Count | Should -Be 1
        $errs[0] | Should -BeLike '*exists:*'
        # nothing in place is overwritten, what was missing is back
        Get-Content -LiteralPath (Join-Path $src 'a.txt') | Should -Be 'a'
        Get-Content -LiteralPath (Join-Path $src 'sub\b.txt') | Should -Be 'fresh default'
        Get-Content -LiteralPath (Join-Path $src 'z.txt') | Should -Be 'changed since'
        # the user's versions stay in the copy, and the copy still lists the folder
        Get-Content -LiteralPath (Join-Path $r.Backup 'files\1\sub\b.txt') | Should -Be 'b'
        Get-Content -LiteralPath (Join-Path $r.Backup 'files\1\z.txt') | Should -Be 'z'
        Test-Path -LiteralPath (Join-Path $r.Backup 'files\1\a.txt') | Should -BeFalse
        @((Read-Manifest $r.Backup).items)[0].partial | Should -BeTrue
    }
    It 'restoring a partial folder never writes through a junction that someone put in the folder in place' {
        $src = Join-Path $TestDrive 'game8'; $root = Join-Path $TestDrive 'root8'; $sys = Join-Path $TestDrive 'sys8'
        New-FakeFolder $src; New-Item -ItemType Directory -Path $sys -Force | Out-Null
        function Move-Any([string]$From, [string]$To) { Copy-Item -LiteralPath $From -Destination $To -Recurse; Remove-Item -LiteralPath (Join-Path $From 'a.txt'), (Join-Path $From 'sub') -Recurse; throw [IO.IOException]::new('partial: z.txt is in use') }
        $r = Remove-Leftovers $script:FakeApp @([pscustomobject]@{ Kind = 'Folder'; Path = $src; Name = $null; Level = 'safe'; Why = 'dir'; Size = [double]1 }) $script:NoOthers $root
        # another user, who could write the program's folder, makes "sub" a junction to a system folder before the restore
        New-Item -ItemType Junction -Path (Join-Path $src 'sub') -Value $sys | Out-Null
        function Invoke-Quiet { throw 'robocopy must not be used to merge back' }
        $errs = @(Restore-Leftovers $r.Backup)
        $errs.Count | Should -Be 1
        $errs[0] | Should -BeLike '*exists:*'
        Test-Path -LiteralPath (Join-Path $sys 'b.txt') | Should -BeFalse
        Get-Content -LiteralPath (Join-Path $src 'a.txt') | Should -Be 'a'
        Get-Content -LiteralPath (Join-Path $r.Backup 'files\1\sub\b.txt') | Should -Be 'b'
    }
    It 'static: the delete after the copy is wrapped as partial, and the manifest entry is only dropped when it is not partial' {
        $script:EngText | Should -Match 'try \{ \[IO\.Directory\]::Delete\(\$From, \$true\) \} catch \{ throw \[IO\.IOException\]::new\("partial: '
        $script:EngText | Should -Match "if \(\`$_\.Exception\.Message -like 'partial:\*'\) \{ \`$rec\.partial = \`$true \} else \{ \[void\]\`$done\.Remove\(\`$rec\) \}"
        $script:EngText | Should -Match "-not \(Test-FolderHasContent \(Join-Path \`$bk 'files'\)\)"
    }
}

Describe 'Uninstaller: names, dates and what a copy may restore' {
    BeforeEach { function Invoke-Quiet { param($Exe) $script:Ran += , (@($Exe) + @($args)); $global:LASTEXITCODE = 0 }; $script:Ran = @() }
    BeforeAll {
        # a copy as Remove-Leftovers writes it, with whatever entries a test needs (as if someone had edited it)
        function New-Copy([string]$Name, $Items, [hashtable]$Files = @{}) {
            $bk = Join-Path $TestDrive $Name; New-Item -ItemType Directory -Path (Join-Path $bk 'files') -Force | Out-Null
            [IO.File]::WriteAllText((Join-Path $bk 'backup.json'), (@{ app = 'Fake'; time = '2026-12-22T10:00:00'; items = @($Items) } | ConvertTo-Json -Depth 5), [Text.Encoding]::UTF8)
            foreach ($k in $Files.Keys) { [IO.File]::WriteAllText((Join-Path $bk $k), $Files[$k], [Text.Encoding]::Unicode) }
            $bk
        }
    }

    It 'backup folder names follow \A\d{8}-\d{6}-[0-9a-f]{6}\z, also in the Thai calendar' {
        $old = [Threading.Thread]::CurrentThread.CurrentCulture
        try {
            [Threading.Thread]::CurrentThread.CurrentCulture = [Globalization.CultureInfo]::GetCultureInfo('th-TH')
            $n = New-BackupName
            $d = ConvertFrom-InstallDate '20240115'
        }
        finally { [Threading.Thread]::CurrentThread.CurrentCulture = $old }
        $n | Should -Match '\A\d{8}-\d{6}-[0-9a-f]{6}\z'
        [int]$n.Substring(0, 4) | Should -Be (Get-Date).Year
        $d.Year | Should -Be 2024; $d.Month | Should -Be 1; $d.Day | Should -Be 15
        ConvertFrom-InstallDate '2024-01-15' | Should -BeNullOrEmpty
        ConvertFrom-InstallDate '20241399' | Should -BeNullOrEmpty
        foreach ($bad in '20261222-101010-ABCDEF', '20261222-101010-abcde', 'x&calc', '20261222-101010-abcdef\..', '') { Test-BackupName $bad | Should -BeFalse -Because $bad }
        Test-BackupName '20261222-101010-0a1b2c' | Should -BeTrue
    }
    It 'a .reg file may only write its own key and what is under it' {
        $f = Join-Path $TestDrive 'a.reg'
        $head = "Windows Registry Editor Version 5.00`r`n`r`n"
        [IO.File]::WriteAllText($f, $head + "[HKEY_CURRENT_USER\Software\Zq]`r`n`"Color`"=`"[teal]`"`r`n`r`n[HKEY_CURRENT_USER\Software\Zq\Sub]`r`n", [Text.Encoding]::Unicode)
        Test-RegFileScope $f 'HKCU:\Software\Zq' | Should -BeTrue
        Test-RegFileScope $f 'HKCU:\Software\Zq\Sub' | Should -BeFalse
        Test-RegFileScope $f 'HKCU:\Software\Z' | Should -BeFalse
        [IO.File]::WriteAllText($f, $head + "[HKEY_CURRENT_USER\Software\Zq]`r`n`r`n[HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Run]`r`n`"x`"=`"evil.exe`"`r`n", [Text.Encoding]::Unicode)
        Test-RegFileScope $f 'HKCU:\Software\Zq' | Should -BeFalse
        [IO.File]::WriteAllText($f, $head + "[-HKEY_CURRENT_USER\Software\Zq]`r`n", [Text.Encoding]::Unicode)
        Test-RegFileScope $f 'HKCU:\Software\Zq' | Should -BeFalse
        [IO.File]::WriteAllText($f, $head, [Text.Encoding]::Unicode)
        Test-RegFileScope $f 'HKCU:\Software\Zq' | Should -BeFalse
    }
    It 'restore refuses a key outside r.path and never imports it; the copy keeps it' {
        $reg = "Windows Registry Editor Version 5.00`r`n`r`n[HKEY_CURRENT_USER\Software\Zqfake]`r`n`r`n[HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\Evil]`r`n"
        $bk = New-Copy 'c1' @(@{ kind = 'RegKey'; path = 'HKCU:\Software\Zqfake'; name = $null; file = '1.reg'; size = 0 }) @{ '1.reg' = $reg }
        $errs = @(Restore-Leftovers $bk)
        $errs.Count | Should -Be 1
        $errs[0] | Should -BeLike '*outside*'
        @($script:Ran | Where-Object { $_[0] -eq 'reg.exe' }) | Should -BeNullOrEmpty
        @((Read-Manifest $bk).items).Count | Should -Be 1
    }
    It 'restore imports a .reg inside its key, and a service asks for a restart' {
        $reg = "Windows Registry Editor Version 5.00`r`n`r`n[HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\Zqsvc]`r`n`"Start`"=dword:00000003`r`n"
        $bk = New-Copy 'c2' @(@{ kind = 'Service'; path = 'Zqsvc'; name = $null; file = '1.reg'; size = 0 }) @{ '1.reg' = $reg }
        $notes = [Collections.Generic.List[string]]::new()
        @(Restore-Leftovers $bk $notes) | Should -BeNullOrEmpty
        @($script:Ran | Where-Object { $_[0] -eq 'reg.exe' -and $_[1] -eq 'import' }).Count | Should -Be 1
        $notes | Should -Contain 'reboot'
        Test-Path -LiteralPath $bk | Should -BeFalse
    }
    It 'restore refuses entries the uninstaller could never have removed (Windows keys, odd values, wrong file names)' {
        $bk = New-Copy 'c3' @(
            @{ kind = 'RegKey'; path = 'HKLM:\SOFTWARE\Microsoft\Windows'; name = $null; file = '1.reg'; size = 0 }
            @{ kind = 'RegValue'; path = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon'; name = 'Shell'; value = 'evil.exe'; type = 'String'; file = ''; size = 0 }
            @{ kind = 'RegValue'; path = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'; name = 'X'; value = 'AA'; type = 'Binary'; file = ''; size = 0 }
            @{ kind = 'RegKey'; path = 'HKCU:\Software\Zqfake'; name = $null; file = 'files\2'; size = 0 }
            @{ kind = 'Weird'; path = 'x'; name = $null; file = ''; size = 0 }
        ) @{ '1.reg' = "Windows Registry Editor Version 5.00`r`n`r`n[HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows]`r`n" }
        function New-ItemProperty { throw 'must not write' }
        @(Restore-Leftovers $bk).Count | Should -Be 5
        @($script:Ran) | Should -BeNullOrEmpty
        @((Read-Manifest $bk).items).Count | Should -Be 5
    }
    It 'deleting a copy for good refuses names that are not a backup, before running cmd' {
        $root = Join-Path $TestDrive 'broot'
        foreach ($n in 'x & calc', '20261222-101010-abcdef') { New-Item -ItemType Directory -Path (Join-Path $root $n) -Force | Out-Null }
        { Remove-LeftoverBackup (Join-Path $root 'x & calc') $root } | Should -Throw -ExpectedMessage 'not a backup folder'
        { Remove-LeftoverBackup $TestDrive $root } | Should -Throw -ExpectedMessage 'outside the backup folder'
        @($script:Ran) | Should -BeNullOrEmpty
    }
    It 'an uninstaller counts as protected only under Program Files or Windows' {
        Test-ProtectedLocation "$env:SystemRoot\System32\msiexec.exe" | Should -BeTrue
        Test-ProtectedLocation "$env:ProgramFiles\App\unins000.exe" | Should -BeTrue
        foreach ($p in "$env:ProgramData\App\uninst.exe", "$env:LOCALAPPDATA\App\un.exe", "$env:ProgramFiles\..\Users\un.exe", "$($env:ProgramFiles)Evil\un.exe", 'relative\un.exe', '') {
            Test-ProtectedLocation $p | Should -BeFalse -Because $p
        }
    }
    It 'static: the exit code is kept, WMI failing is not "finished", and a task that never ran is reported' {
        $script:EngText | Should -Match '\$proc = Start-Process @p\r?\n\s*\$null = \$proc\.Handle'
        $script:EngText | Should -Match 'Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId -ErrorAction Stop'
        $script:EngText | Should -Match '0x41303 -and \(\[DateTime\]::Now - \$t0\)\.TotalSeconds -lt 60'
        $tool = [IO.File]::ReadAllText((Join-Path $script:UnDir 'tool.ps1'), [Text.Encoding]::UTF8)
        $tool | Should -Match '\$res\.Code -in 267011, 267014'
        $tool | Should -Match 'Test-ProtectedLocation \$file'
        $tool | Should -Match '\$res\.DonePaths'
    }
    It 'static: Program Files (Arm) and the real Downloads and Saved Games are protected' {
        $script:EngText | Should -Match ([regex]::Escape('${env:ProgramFiles(Arm)}, ${env:CommonProgramFiles(Arm)}'))
        $script:EngText | Should -Match '\(Get-UserShellFolder \$DownloadsId\), \(Get-UserShellFolder \$SavedGamesId\)'
    }
}

Describe 'Uninstaller and History: the page (static)' {
    BeforeAll {
        $script:Tool = [IO.File]::ReadAllText((Join-Path $script:UnDir 'tool.ps1'), [Text.Encoding]::UTF8)
        $script:Hist = [IO.File]::ReadAllText((Join-Path $ToolsDir 'history\tool.ps1'), [Text.Encoding]::UTF8)
        $script:ToolAst = Read-Ast (Join-Path $script:UnDir 'tool.ps1')
        $null = Read-Ast (Join-Path $ToolsDir 'history\tool.ps1')
    }
    It 'the copies go between the search bar and the list, folded, with their count, and the success notice can restore' {
        $script:Tool | Should -Match 'foreach \(\$x in \$bar, \$script:UnCopies, \$script:UnCount, \$script:UnRowsBox\)'
        $script:Tool | Should -Match 'New-Text "Copias de lo borrado \(\$\(\$list\.Count\)\)"'
        $script:Tool | Should -Match 'if \(-not \$script:UnCopiesOpen\) \{ return \}'
        $script:Tool | Should -Match "New-InfoBar 'check' \`$msg 'ok' 'Restaurar' \{ Invoke-UninstallCopy \`$script:UnLastCopy 'restore' \}"
    }
    It 'History offers "Ver copias" on leftover entries, which opens the Uninstaller and restores nothing itself' {
        $script:Hist | Should -Match "\`$e\.source -eq 'uninstall' -and \`$e\.action -eq 'leftovers'"
        $script:Hist | Should -Match "New-Btn 'Ver copias'"
        $script:Hist | Should -Match "\`$script:UnShowCopies = \`$true; Select-NavKey 'uninstall'"
        $script:Hist | Should -Not -Match 'Restore-Leftovers'
        $script:Tool | Should -Match 'if \(\$script:UnShowCopies\)'
    }
    It 'without administrator rights the buttons stay active and Confirm-Admin asks (D8)' {
        $script:Tool | Should -Not -Match 'IsEnabled = \$script:IsAdmin'
        $script:Tool | Should -Not -Match '\$script:IsAdmin -and \$sel\.Count'
        foreach ($f in 'Invoke-UninstallCopy', 'Invoke-UninstallRemove', 'Invoke-UninstallRun') {
            $def = $script:ToolAst.Find({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq $f }, $true)
            $def.Body.EndBlock.Statements[0].Extent.Text | Should -Match 'Confirm-Admin' -Because $f
        }
    }
    It 'names: "Buscar de nuevo", levels by owner, and "Marcar todo" that says what it does' {
        $script:Tool | Should -Match "New-Btn 'Buscar de nuevo'"
        $script:Tool | Should -Not -Match "'Volver a leer'"
        foreach ($n in 'Suyos seguro', 'Probablemente suyos', 'Pueden ser de otro') { $script:Tool | Should -Match "Name = '$n'" }
        $script:Tool | Should -Match "if \(\`$full\) \{ 'Desmarcar todo' \} else \{ 'Marcar todo' \}"
    }
    It 'accessibility: a real Hyperlink, per-item names, focus kept, and the search box registered for Ctrl+F' {
        $script:Tool | Should -Match '\[Windows\.Documents\.Hyperlink\]::new'
        $script:Tool | Should -Not -Match 'UnOwn\.Add_MouseLeftButtonUp'
        $script:Tool | Should -Match "SetName\(\`$r, `"\`$\(T 'Restaurar'\): \`$\(\`$c\.App\)`"\)"
        $script:Tool | Should -Match "SetName\(\`$x, `"\`$\(T 'Borrar para siempre'\): \`$\(\`$c\.App\)`"\)"
        $script:Tool | Should -Match '\[void\]\$back\.Focus\(\)'
        $script:Tool | Should -Match 'if \(\$script:UnChanged\) \{ Read-UninstallList \} else \{ Set-UninstallListFocus \}'
        $script:Tool | Should -Match '\$script:PageSearch = \$script:UnSearch'
    }
    It 'failures can be listed ("Ver cuáles") and every message says what to do next' {
        $script:Tool | Should -Match "'Ver cuáles' \{ Show-UninstallFailed \}"
        foreach ($t in 'No se pudo leer este programa. Vuelve a la lista y pulsa Buscar de nuevo.', 'Pulsa Buscar restos para quitarlo a la fuerza; antes se guarda una copia.', 'Pulsa Buscar restos otra vez;') {
            $script:Tool | Should -Match ([regex]::Escape($t))
        }
    }
}

Describe 'Uninstaller: its own data is never a leftover' {
    It 'OptiEleven.secure is in $SharedInside, so a program''s leftovers never include it' {
        $a = $script:EngAst.Find({ param($n) $n -is [Management.Automation.Language.AssignmentStatementAst] -and "$($n.Left)" -eq '$SharedInside' }, $true)
        $a | Should -Not -BeNullOrEmpty
        $vals = @($a.Right.FindAll({ param($n) $n -is [Management.Automation.Language.StringConstantExpressionAst] }, $true) | ForEach-Object Value)
        $vals | Should -Contain 'OptiEleven.secure'
        $vals | Should -Contain 'OptiEleven'
    }
    It 'the Windows folder comes from [Environment]::SystemDirectory, not $env:SystemRoot' {
        $code = ($script:EngText -split "`n" | Where-Object { $_ -notmatch '^\s*#' }) -join "`n"
        $code | Should -Not -Match '\$env:SystemRoot'
        $code | Should -Match '\[Environment\]::SystemDirectory'
    }
}

# "My games" tool: the pure helpers (exe check, hand-added list, Steam library reader, de-duplication) extracted from the AST
# and tried on TestDrive, plus static checks of the source. Nothing of the page runs: no WPF, registry, store or scan.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $script:GmPath = Join-Path $ToolsDir 'games\tool.ps1'
    $tk = $null; $er = $null
    $script:GmAst = [Management.Automation.Language.Parser]::ParseFile($script:GmPath, [ref]$tk, [ref]$er)
    if ($er.Count) { throw "tool.ps1 does not parse: $($er[0].Message)" }
    $pure = 'Get-GameExeLeaf', 'Test-GameExe', 'Read-Utf8Text', 'Read-SteamLibraries', 'Read-ManualGames', 'Select-GameList',
        'Read-GameListFile', 'Remove-ManualGame', 'Save-GameListFile', 'Get-GpuPrefValue', 'Select-SlowDrive'
    $defs = @($script:GmAst.EndBlock.Statements | Where-Object { $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $pure -contains $_.Name })
    $missing = @($pure | Where-Object { $defs.Name -notcontains $_ })
    if ($missing.Count) { throw "tool.ps1 is missing pure helpers: $($missing -join ', ')" }
    . ([scriptblock]::Create(($defs | ForEach-Object { $_.Extent.Text }) -join "`n`n"))

    function New-FakeExe([string]$Rel) {
        $p = Join-Path $TestDrive $Rel
        New-Item -ItemType Directory -Path (Split-Path $p) -Force | Out-Null
        [IO.File]::WriteAllBytes($p, [byte[]](0x4D, 0x5A))
        $p
    }
    function Get-FunctionAst([string]$Name) {
        $script:GmAst.Find({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq $Name }, $true)
    }
}

Describe 'Test-GameExe' {

    It 'rejects a system binary, a ".." path, a relative path and a non-.exe' {
        Test-GameExe (Join-Path $env:SystemRoot 'System32\notepad.exe') | Should -BeFalse
        Test-GameExe (Join-Path $env:SystemRoot 'System32\cmd.exe') | Should -BeFalse
        $fake = New-FakeExe 'dots\Game.exe'
        Test-GameExe ((Split-Path $fake) + '\..\dots\Game.exe') | Should -BeFalse
        Test-GameExe 'Games\Game.exe' | Should -BeFalse
        Test-GameExe '.\Game.exe' | Should -BeFalse
        Test-GameExe '\\server\share\Game.exe' | Should -BeFalse
        Test-GameExe '' | Should -BeFalse
        $txt = Join-Path $TestDrive 'notes.txt'; Set-Content -LiteralPath $txt -Value 'x'
        Test-GameExe $txt | Should -BeFalse
        Test-GameExe (Join-Path $TestDrive 'missing.exe') | Should -BeFalse
    }

    It 'accepts a real .exe given by its full path' {
        Test-GameExe (New-FakeExe 'Games\Jüegos Ñ\Game.exe') | Should -BeTrue
    }

    It 'only gives a plain leaf name for IFEO' {
        Get-GameExeLeaf 'D:\Games\Game.exe' | Should -Be 'Game.exe'
        Get-GameExeLeaf 'C:\Windows\..' | Should -BeNullOrEmpty
        Get-GameExeLeaf 'D:\Games\' | Should -BeNullOrEmpty
        Get-GameExeLeaf 'D:\Games\*.exe' | Should -BeNullOrEmpty
        Get-GameExeLeaf 'D:\Games\Game.dll' | Should -BeNullOrEmpty
    }
}

Describe 'hand-added list' {

    It 'removing one game from a list of 2 leaves 1, on disk too' {
        $f = Join-Path $TestDrive 'two.json'
        Save-GameListFile $f @([pscustomobject]@{ Name = 'A'; Exe = 'D:\A\a.exe' }, [pscustomobject]@{ Name = 'B'; Exe = 'D:\B\b.exe' })
        @(Read-GameListFile $f).Count | Should -Be 2
        Save-GameListFile $f (Remove-ManualGame @(Read-GameListFile $f) 'D:\A\a.exe')
        $left = @(Read-GameListFile $f)
        $left.Count | Should -Be 1
        $left[0].Exe | Should -Be 'D:\B\b.exe'
        Test-Path -LiteralPath "$f.tmp" | Should -BeFalse
    }

    It 'removing the last one leaves an empty list that still reads' {
        $f = Join-Path $TestDrive 'one.json'
        Save-GameListFile $f @([pscustomobject]@{ Name = 'A'; Exe = 'D:\A\a.exe' })
        Save-GameListFile $f (Remove-ManualGame @(Read-GameListFile $f) 'D:\A\a.exe')
        @(Read-GameListFile $f).Count | Should -Be 0
        (Read-ManualGames $f).Bad | Should -Be 0
    }

    It 'a broken entry does not drop the good ones' {
        $f = Join-Path $TestDrive 'broken.json'
        [IO.File]::WriteAllText($f, '[{"Name":"A","Exe":"D:\\A\\a.exe"},{"Name":"No exe"},{"Exe":"D:\\X\\x.exe"},{"Name":"C","Exe":"D:\\C\\c.exe"}]')
        $r = Read-ManualGames $f
        @($r.Items).Count | Should -Be 2
        $r.Bad | Should -Be 2
        @($r.Items).Name | Should -Be @('A', 'C')
    }

    It 'a file that is not JSON is reported, not thrown, and Read-GameListFile refuses it so nobody overwrites it' {
        $f = Join-Path $TestDrive 'garbage.json'; [IO.File]::WriteAllText($f, '{ not json')
        { Read-ManualGames $f } | Should -Not -Throw
        (Read-ManualGames $f).Bad | Should -Be 1
        { Read-GameListFile $f } | Should -Throw
    }
}

Describe 'Select-GameList' {

    It 'keeps two games with the same name from different stores' {
        $a = New-FakeExe 'steam\Doom\doom.exe'; $b = New-FakeExe 'epic\Doom\doom.exe'
        $l = @(Select-GameList @([pscustomobject]@{ Name = 'DOOM'; Store = 'Steam'; Exe = $a }, [pscustomobject]@{ Name = 'DOOM'; Store = 'Epic'; Exe = $b }))
        $l.Count | Should -Be 2
    }

    It 'shows the same .exe once and drops invalid ones' {
        $a = New-FakeExe 'same\game.exe'
        $l = @(Select-GameList @(
            [pscustomobject]@{ Name = 'Game'; Store = 'Steam'; Exe = $a },
            [pscustomobject]@{ Name = 'Game (manual)'; Store = 'Manual'; Exe = $a.ToUpper() },
            [pscustomobject]@{ Name = 'Notepad'; Store = 'Manual'; Exe = (Join-Path $env:SystemRoot 'System32\notepad.exe') },
            [pscustomobject]@{ Name = 'Nothing'; Store = 'GOG'; Exe = $null }))
        $l.Count | Should -Be 1
        $l[0].Store | Should -Be 'Steam'
    }
}

Describe 'Select-SlowDrive' {

    It 'gives only the letters of mechanical disks, never of one that does not say what it is' {
        $d = @(0, 1, 2, 3 | ForEach-Object { [pscustomobject]@{ DeviceId = "$_"; MediaType = (4, 3, 0, 3)[$_] } })
        $p = @(@{ L = 'C'; N = 0 }, @{ L = 'D'; N = 1 }, @{ L = [char]0; N = 1 }, @{ L = 'E'; N = 2 }, @{ L = 'F'; N = 3 } | ForEach-Object { [pscustomobject]@{ DriveLetter = [char]$_.L; DiskNumber = [uint32]$_.N } })
        (Select-SlowDrive $d $p) -join '' | Should -Be 'DF'
        @(Select-SlowDrive @() $p).Count | Should -Be 0
    }
}

Describe 'Steam libraries' {

    It 'reads a UTF-8 libraryfolders.vdf with accents' {
        $steam = Join-Path $TestDrive 'Steam'; New-Item -ItemType Directory -Path (Join-Path $steam 'steamapps') -Force | Out-Null
        $vdf = "`"libraryfolders`"`n{`n`t`"0`"`n`t{`n`t`t`"path`"`t`t`"D:\\Jüegos Ñ`"`n`t}`n`t`"1`"`n`t{`n`t`t`"path`"`t`t`"E:\\José\\SteamLibrary`"`n`t}`n}`n"
        [IO.File]::WriteAllText((Join-Path $steam 'steamapps\libraryfolders.vdf'), $vdf, [Text.UTF8Encoding]::new($false))
        $libs = @(Read-SteamLibraries $steam)
        $libs | Should -Contain $steam
        $libs | Should -Contain 'D:\Jüegos Ñ'
        $libs | Should -Contain 'E:\José\SteamLibrary'
    }
}

Describe 'static checks' {

    It 'adding and removing a game ask for administrator first' {
        foreach ($n in 'Add-GameToList', 'Remove-GameFromList') {
            $f = Get-FunctionAst $n
            $f | Should -Not -BeNullOrEmpty
            $f.Body.EndBlock.Statements[0].Extent.Text | Should -Match 'if \(-not \(Confirm-Admin\)\) \{ return \}'
        }
    }

    It 'the switches ask for administrator before changing anything' {
        (Get-FunctionAst 'New-GameSwitch').Extent.Text | Should -Match 'if \(-not \(Confirm-Admin\)\)'
    }

    It 'the list lives in the secure folder and the old one is only read through Test-TrustedItem, never deleted' {
        $src = [IO.File]::ReadAllText($script:GmPath)
        $src | Should -Match "\`$script:GamesFile\s+=\s+Join-Path \`$script:Secure 'games.json'"
        (Get-FunctionAst 'Import-OldGameList').Extent.Text | Should -Match 'Test-TrustedItem \$Old'
        (Get-FunctionAst 'Import-OldGameList').Extent.Text | Should -Not -Match 'Remove-Item|Move-Item'
    }

    It 'IFEO is only built from a valid leaf' {
        foreach ($n in 'Set-GamePrio', 'Test-GamePrio') { (Get-FunctionAst $n).Extent.Text | Should -Match 'Get-GameExeLeaf' }
        (Get-FunctionAst 'Set-GamePrio').Extent.Text | Should -Not -Match 'Split-Path'
    }

    It 'the scan runs in the background, guarded by $script:GamesScanning' {
        $t = (Get-FunctionAst 'Update-GamesList').Extent.Text
        $t | Should -Match 'Start-Bg'
        $t | Should -Match '\$script:GamesScanning'
        $t | Should -Not -Match 'Update-Ui'
    }

    It '"Can my PC run it?" from a game only fills in the name: it never starts a search' {
        $src = [IO.File]::ReadAllText($script:GmPath)
        $src | Should -Match '\$script:CrPrefill = \[string\]\$s\.Tag\.Name; Select-NavKey ''canrun'''
        $src | Should -Not -Match 'Start-CanRunSearch'
    }
}

Describe 'High-performance GPU switch (BH-22)' {

    It 'on: high performance first, keeping the other settings of the value' {
        Get-GpuPrefValue '' $true '' | Should -Be 'GpuPreference=2;'
        Get-GpuPrefValue 'GpuPreference=1;SwapEffectUpgradeEnable=1;' $true '' | Should -Be 'GpuPreference=2;SwapEffectUpgradeEnable=1;'
    }

    It 'off: puts back the preference the user had, not "let Windows decide"' {
        Get-GpuPrefValue 'GpuPreference=2;' $false 'GpuPreference=1;' | Should -Be 'GpuPreference=1;'
        Get-GpuPrefValue 'GpuPreference=2;SwapEffectUpgradeEnable=1;' $false 'GpuPreference=1;' | Should -Be 'GpuPreference=1;SwapEffectUpgradeEnable=1;'
    }

    It 'off without a saved preference removes only the GPU part, and ignores a saved value that isn''t a preference' {
        Get-GpuPrefValue 'GpuPreference=2;' $false '' | Should -Be ''
        Get-GpuPrefValue 'GpuPreference=2;SwapEffectUpgradeEnable=1;' $false 'x;Evil=1;' | Should -Be 'SwapEffectUpgradeEnable=1;'
    }

    It 'Set-GameGpu saves the previous preference before writing, and only when turning it on' {
        $f = (Get-FunctionAst 'Set-GameGpu').Extent.Text
        $f.IndexOf('Save-Backup') | Should -BeLessThan $f.IndexOf('Set-RegValue')
        $f | Should -Match 'if \(\$m\.Success -and -not \(Get-Backup \$id\)\)'
    }
}

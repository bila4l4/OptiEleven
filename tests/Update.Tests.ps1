# Automatic updates (OptiEleven\Update.ps1): versions, the GitHub redirect, the hash check, the unpacking, and the
# swap / rollback state machine on temporary folders. Nothing here touches the network (downloads are mocked),
# the registry or the real install: everything happens under Pester's TestDrive.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $script:UpdatePath = Join-Path $AppDir 'Update.ps1'
    . $script:UpdatePath
    # keep the helper log and the settings of these tests out of the real %LOCALAPPDATA%\OptiEleven
    $script:OEDataDir = Join-Path $TestDrive 'data'
    $script:OELogFile = Join-Path $TestDrive 'data\update.log'
    $script:OESettingsFile = Join-Path $TestDrive 'data\update.json'
    Add-Type -AssemblyName System.IO.Compression.FileSystem

    # a fake install: <parent>\app with OptiEleven.ps1 and version.txt
    function New-FakeApp([string]$Dir, [string]$Version, [string]$Marker = 'old') {
        New-Item -ItemType Directory -Path $Dir -Force | Out-Null
        Set-Content -LiteralPath (Join-Path $Dir 'OptiEleven.ps1') -Value "# $Marker"
        Set-Content -LiteralPath (Join-Path $Dir 'Update.ps1') -Value '# lib'
        if ($Version) { Set-Content -LiteralPath (Join-Path $Dir 'version.txt') -Value $Version }
        $Dir
    }
    function Get-Marker([string]$Dir) { (Get-Content -LiteralPath (Join-Path $Dir 'OptiEleven.ps1') -Raw).Trim() }
    # a release zip (OptiEleven\ at its root, like build\Build.ps1 makes it) and its SHA256SUMS.txt
    function New-FakeRelease([string]$Dir, [string]$Version, [string]$Marker = 'new', [switch]$WrongHash) {
        $src = Join-Path $Dir 'src'
        New-FakeApp (Join-Path $src 'OptiEleven') $Version $Marker | Out-Null
        $zip = Join-Path $Dir 'OptiEleven.zip'
        if (Test-Path $zip) { Remove-Item $zip }
        [IO.Compression.ZipFile]::CreateFromDirectory($src, $zip)
        $h = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($WrongHash) { $h = ('0' * 64) }
        [IO.File]::WriteAllText((Join-Path $Dir 'SHA256SUMS.txt'), "$h  OptiEleven.zip`n")
        $zip
    }
}

Describe 'Versions' {
    It 'reads plain version tags and nothing else' {
        ConvertTo-OEVersion 'v2.3.0' | Should -Be ([version]'2.3.0.0')
        ConvertTo-OEVersion '2.3' | Should -Be ([version]'2.3.0.0')
        foreach ($bad in '', 'latest', 'v2.3.0-beta', 'v2', '2.3.0/../x', 'V2.3.0', 'v2.3.0 ', '../v2.3.0') { ConvertTo-OEVersion $bad | Should -BeNullOrEmpty -Because $bad }
    }
    It 'compares numbers, not text, and never goes down or to an unknown version' {
        Test-OENewer 'v2.10.0' 'v2.9.9' | Should -BeTrue
        Test-OENewer 'v2.4.0' 'v2.3.0' | Should -BeTrue
        Test-OENewer 'v2.3.0' '2.3.0' | Should -BeFalse
        Test-OENewer 'v2.3' 'v2.3.0' | Should -BeFalse
        Test-OENewer 'v2.2.9' 'v2.3.0' | Should -BeFalse
        Test-OENewer 'v9.0.0' $null | Should -BeFalse
        Test-OENewer 'nonsense' 'v2.3.0' | Should -BeFalse
        Test-OESameVersion 'v2.3' '2.3.0' | Should -BeTrue
    }
}

Describe 'GitHub release addresses' {
    It 'takes the tag only from this repo''s release page' {
        Get-OETagFromLocation 'https://github.com/bila4l4/OptiEleven/releases/tag/v2.4.0' | Should -Be 'v2.4.0'
        Get-OETagFromLocation 'https://github.com/bila4l4/OptiEleven/releases/tag/v2%2E4%2E1' | Should -Be 'v2.4.1'
        foreach ($bad in @($null, '', 'https://github.com/someone/OptiEleven/releases/tag/v2.4.0', 'https://evil.example/bila4l4/OptiEleven/releases/tag/v2.4.0',
                'http://github.com/bila4l4/OptiEleven/releases/tag/v2.4.0', 'https://github.com/bila4l4/OptiEleven/releases/tag/v2.4.0?x=1',
                'https://github.com/bila4l4/OptiEleven/releases/tag/v2.4.0/../../x', 'https://github.com/bila4l4/OptiEleven/releases/tag/..%2F..%2Fx',
                'https://github.com/bila4l4/OptiEleven/releases', 'https://github.com/bila4l4/OptiEleven/releases/tag/nightly')) {
            Get-OETagFromLocation $bad | Should -BeNullOrEmpty -Because "$bad"
        }
    }
    It 'builds the download, sums and page addresses of a tag' {
        $r = Get-OEReleaseInfo 'v2.4.0'
        $r.Url | Should -Be 'https://github.com/bila4l4/OptiEleven/releases/download/v2.4.0/OptiEleven.zip'
        $r.Sums | Should -Be 'https://github.com/bila4l4/OptiEleven/releases/download/v2.4.0/SHA256SUMS.txt'
        $r.Page | Should -Be 'https://github.com/bila4l4/OptiEleven/releases/tag/v2.4.0'
        { Get-OEReleaseInfo 'x/../y' } | Should -Throw
    }
    It 'only downloads from github.com' {
        { Invoke-OEDownload 'https://example.com/OptiEleven.zip' (Join-Path $TestDrive 'x.zip') } | Should -Throw '*refusing*'
    }
    It 'uses the same redirect and SHA256SUMS.txt rules as run.ps1' {
        $run = [IO.File]::ReadAllText((Join-Path $RepoRoot 'run.ps1'))
        $run | Should -Match ([regex]::Escape('releases/latest'))
        $run | Should -Match ([regex]::Escape("'/releases/tag/([^/?#]+)$'"))
        $run | Should -Match ([regex]::Escape("'^([0-9a-fA-F]{64}) [ *]?OptiEleven\.zip\s*$'"))
        $lib = [IO.File]::ReadAllText($script:UpdatePath)
        $lib | Should -Match ([regex]::Escape("'/releases/tag/([^/?#]+)$'"))
        $lib | Should -Match ([regex]::Escape("'^([0-9a-fA-F]{64}) [ *]?'"))
    }
    It 'contacts nothing but github.com' {
        $urls = [regex]::Matches([IO.File]::ReadAllText($script:UpdatePath), 'https?://[^\s''"`)]+') | ForEach-Object Value
        @($urls).Count | Should -BeGreaterThan 2
        @($urls | Where-Object { $_ -notlike 'https://github.com/*' -and $_ -notlike 'https://github\.com/*' }) | Should -BeNullOrEmpty   # the second: the regex that reads the redirect
    }
}

Describe 'Hash check' {
    BeforeEach { $script:H = 'ab' * 32 }
    It 'finds the zip line in the formats sha256sum writes' {
        Get-OEExpectedHash @("$script:H  OptiEleven.zip") | Should -Be $script:H
        Get-OEExpectedHash @("$($script:H.ToUpper()) *OptiEleven.zip") | Should -Be $script:H
        Get-OEExpectedHash @("$('cd' * 32)  Other.zip", "$script:H  OptiEleven.zip", '') | Should -Be $script:H
    }
    It 'gives nothing for a missing, malformed or ambiguous line' {
        Get-OEExpectedHash @("$('cd' * 32)  Other.zip") | Should -BeNullOrEmpty
        Get-OEExpectedHash @('abc  OptiEleven.zip') | Should -BeNullOrEmpty
        Get-OEExpectedHash @("$script:H  OptiEleven.zip.bak") | Should -BeNullOrEmpty
        Get-OEExpectedHash @("$script:H  OptiEleven.zip", "$('cd' * 32)  OptiEleven.zip") | Should -BeNullOrEmpty
    }
    It 'accepts a matching zip and refuses a changed one or missing sums' {
        $d = Join-Path $TestDrive 'hash'; New-Item -ItemType Directory $d -Force | Out-Null
        $zip = New-FakeRelease $d 'v2.4.0'
        Assert-OEZipHash $zip (Join-Path $d 'SHA256SUMS.txt') | Should -Match '^[0-9a-f]{64}$'
        [IO.File]::AppendAllText($zip, 'x')
        { Assert-OEZipHash $zip (Join-Path $d 'SHA256SUMS.txt') } | Should -Throw '*does not match*'
        { Assert-OEZipHash $zip (Join-Path $d 'missing.txt') } | Should -Throw '*missing*'
        [IO.File]::WriteAllText((Join-Path $d 'SHA256SUMS.txt'), "nothing here`n")
        { Assert-OEZipHash $zip (Join-Path $d 'SHA256SUMS.txt') } | Should -Throw '*no single line*'
    }
    It 'accepts unsigned scripts unless this copy is signed' {
        $d = New-FakeApp (Join-Path $TestDrive 'sig') 'v2.4.0'
        Assert-OESignatures $d | Should -Be 'unsigned'
        { Assert-OESignatures $d 'CN=Someone' } | Should -Throw '*not signed*'
    }
}

Describe 'Unpacking' {
    It 'refuses a zip entry that leaves the folder' {
        $zip = Join-Path $TestDrive 'slip.zip'
        $z = [IO.Compression.ZipFile]::Open($zip, 'Create')
        try { $e = $z.CreateEntry('../evil.txt'); $w = New-Object IO.StreamWriter($e.Open()); $w.Write('x'); $w.Dispose() } finally { $z.Dispose() }
        $dest = Join-Path $TestDrive 'slip'
        { Expand-OEZip $zip $dest } | Should -Throw '*unsafe path*'
        Test-Path (Join-Path $TestDrive 'evil.txt') | Should -BeFalse
    }
    It 'unpacks a normal release' {
        $d = Join-Path $TestDrive 'unzip'; New-Item -ItemType Directory $d -Force | Out-Null
        $zip = New-FakeRelease $d 'v2.4.0'
        Expand-OEZip $zip (Join-Path $d 'out')
        Test-Path (Join-Path $d 'out\OptiEleven\OptiEleven.ps1') | Should -BeTrue
    }
}

Describe 'Where an update may be written' {
    It 'never updates Program Files, Windows or ProgramData' {
        Test-OEProtectedPath (Join-Path $env:ProgramFiles 'OptiEleven') | Should -BeTrue
        Test-OEProtectedPath (Join-Path $env:windir 'Temp\OptiEleven') | Should -BeTrue
        Test-OEProtectedPath (Join-Path $env:ProgramData 'OptiEleven\app') | Should -BeTrue
        Test-OEProtectedPath (Join-Path $env:LOCALAPPDATA 'OptiEleven\app') | Should -BeFalse
        Test-OEProtectedPath "$($env:ProgramFiles)Extra\OptiEleven" | Should -BeFalse   # a sibling folder whose name only starts the same
        (Test-OEUpdatable (Join-Path $env:ProgramFiles 'OptiEleven')).Reason | Should -Be 'protected'
    }
    It 'updates a copy in a user folder that has a version, and not one without' {
        $app = New-FakeApp (Join-Path $TestDrive 'w1\app') 'v2.4.0'
        Test-OEUserCanWrite $app | Should -BeTrue
        (Test-OEUpdatable $app).Ok | Should -BeTrue
        Remove-Item (Join-Path $app 'version.txt')
        (Test-OEUpdatable $app).Reason | Should -Be 'noversion'
    }
    It 'leaves a git checkout alone' {
        $app = New-FakeApp (Join-Path $TestDrive 'repo\OptiEleven') 'v2.4.0'
        New-Item -ItemType Directory (Join-Path $TestDrive 'repo\.git') -Force | Out-Null
        (Test-OEUpdatable $app).Reason | Should -Be 'dev'
    }
}

Describe 'Download into <name>.next' {
    BeforeEach {
        $script:Rel = Join-Path $TestDrive ('rel-' + [guid]::NewGuid().ToString('N'))
        New-Item -ItemType Directory $script:Rel -Force | Out-Null
        $script:App = New-FakeApp (Join-Path $script:Rel 'install\app') 'v2.4.0'
        $script:Info = Get-OEReleaseInfo 'v2.5.0'
        Mock Invoke-OEDownload {
            $dir = Split-Path (Split-Path $script:App -Parent) -Parent
            $f = Join-Path $dir (Split-Path $Url -Leaf)
            if (-not (Test-Path $f)) { throw 'The remote server returned an error: (404) Not Found.' }
            Copy-Item -LiteralPath $f -Destination $OutFile
        }
    }
    It 'stages a verified release with its version' {
        New-FakeRelease $script:Rel 'v2.5.0' | Out-Null
        Save-OEUpdate $script:Info $script:App | Should -Be 'unsigned'
        $next = (Get-OEPaths $script:App).Next
        Get-OEVersionAt $next | Should -Be 'v2.5.0'
        Get-Marker $next | Should -Be '# new'
        Get-OEStaged $script:App | Should -Be 'v2.5.0'
        Test-Path "$next.part" | Should -BeFalse
    }
    It 'refuses a zip that does not match SHA256SUMS.txt and leaves nothing' {
        New-FakeRelease $script:Rel 'v2.5.0' -WrongHash | Out-Null
        { Save-OEUpdate $script:Info $script:App } | Should -Throw '*does not match*'
        Test-Path (Get-OEPaths $script:App).Next | Should -BeFalse
        Test-Path "$((Get-OEPaths $script:App).Next).part" | Should -BeFalse
    }
    It 'refuses a release without SHA256SUMS.txt (run.ps1 still accepts the old ones; updates do not)' {
        New-FakeRelease $script:Rel 'v2.5.0' | Out-Null
        Remove-Item (Join-Path $script:Rel 'SHA256SUMS.txt')
        { Save-OEUpdate $script:Info $script:App } | Should -Throw '*SHA256SUMS.txt*'
        Test-Path (Get-OEPaths $script:App).Next | Should -BeFalse
    }
    It 'refuses a zip that says it is another version' {
        New-FakeRelease $script:Rel 'v2.6.0' | Out-Null
        { Save-OEUpdate $script:Info $script:App } | Should -Throw '*not v2.5.0*'
    }
    It 'reports ready, up to date, or a folder that cannot update itself' {
        $settings = Join-Path $script:Rel 'update.json'
        New-FakeRelease $script:Rel 'v2.5.0' | Out-Null
        Mock Get-OELatestRelease { Get-OEReleaseInfo 'v2.5.0' }
        (Invoke-OEUpdateCheck -AppDir $script:App -SettingsPath $settings).State | Should -Be 'ready'
        (Get-OESettings $settings).LastCheck | Should -Not -BeNullOrEmpty
        (Invoke-OEUpdateCheck -AppDir $script:App -SettingsPath $settings).State | Should -Be 'ready'   # waiting for a restart, no new download
        Mock Get-OELatestRelease { Get-OEReleaseInfo 'v2.4.0' }
        Remove-Item -Recurse (Get-OEPaths $script:App).Next
        (Invoke-OEUpdateCheck -AppDir $script:App -SettingsPath $settings -Force).State | Should -Be 'uptodate'
        (Invoke-OEUpdateCheck -AppDir $script:App -SettingsPath $settings).State | Should -Be 'notdue'
        Mock Get-OELatestRelease { Get-OEReleaseInfo 'v2.5.0' }
        Mock Test-OEUpdatable { [pscustomobject]@{ Ok = $false; Reason = 'protected' } }
        $r = Invoke-OEUpdateCheck -AppDir $script:App -SettingsPath $settings -Force
        $r.State | Should -Be 'manual'
        $r.Page | Should -Be 'https://github.com/bila4l4/OptiEleven/releases/tag/v2.5.0'
        Set-OESettings $settings -Enabled $false
        (Invoke-OEUpdateCheck -AppDir $script:App -SettingsPath $settings).State | Should -Be 'off'
        Should -Invoke Invoke-OEDownload -Times 2 -Exactly   # one release: zip + sums, once
    }
}

Describe 'Settings' {
    It 'is on by default and remembers off' {
        $f = Join-Path $TestDrive 'settings\update.json'
        (Get-OESettings $f).Enabled | Should -BeTrue
        Set-OESettings $f -Enabled $false
        (Get-OESettings $f).Enabled | Should -BeFalse
        Set-OESettings $f -Checked
        (Get-OESettings $f).Enabled | Should -BeFalse
        (Get-OESettings $f).LastCheck | Should -Not -BeNullOrEmpty
    }
    It 'checks at most once a day' {
        $now = [datetime]::new(2026, 12, 15, 12, 0, 0, [DateTimeKind]::Utc)
        Test-OECheckDue '' -Now $now | Should -BeTrue
        Test-OECheckDue 'garbage' -Now $now | Should -BeTrue
        Test-OECheckDue $now.AddHours(-2).ToString('o') -Now $now | Should -BeFalse
        Test-OECheckDue $now.AddHours(-25).ToString('o') -Now $now | Should -BeTrue
        Test-OECheckDue $now.AddHours(5).ToString('o') -Now $now | Should -BeTrue   # the clock went back
    }
}

Describe 'Swap and rollback' {
    BeforeEach {
        $script:Base = Join-Path $TestDrive ('swap-' + [guid]::NewGuid().ToString('N'))
        $script:App = New-FakeApp (Join-Path $script:Base 'app') 'v2.4.0' 'old'
        Set-Content (Join-Path $script:Base 'version.txt') 'v2.4.0'   # run.ps1's copy
        $script:P = Get-OEPaths $script:App
        New-FakeApp $script:P.Next 'v2.5.0' 'new' | Out-Null
    }
    It 'swaps the new version in, keeps the old one, and tells run.ps1' {
        Invoke-OESwap $script:App 1 | Should -Be 'swapped'
        Get-Marker $script:App | Should -Be '# new'
        Get-Marker $script:P.Prev | Should -Be '# old'
        Test-Path $script:P.Next | Should -BeFalse
        Test-Path $script:P.Trial | Should -BeTrue
        (Get-Content (Join-Path $script:Base 'version.txt') -Raw).Trim() | Should -Be 'v2.5.0'
    }
    It 'keeps the previous version until the new window opens, then drops it' {
        Invoke-OESwap $script:App 1 | Out-Null
        Register-OEStart $script:App | Should -Be 'trial'
        Confirm-OEStart $script:App | Should -BeTrue
        Test-Path $script:P.Prev | Should -BeFalse
        Test-Path $script:P.Trial | Should -BeFalse
        Register-OEStart $script:App | Should -Be 'normal'
        Confirm-OEStart $script:App | Should -BeFalse
    }
    It 'rolls back on the third start without a window, and does not take that version again' {
        Invoke-OESwap $script:App 1 | Out-Null
        Register-OEStart $script:App | Should -Be 'trial'
        Register-OEStart $script:App | Should -Be 'trial'
        Register-OEStart $script:App | Should -Be 'rollback'
        Invoke-OERollback $script:App 1 | Should -Be 'rolledback'
        Get-Marker $script:App | Should -Be '# old'
        Get-OEVersionAt $script:App | Should -Be 'v2.4.0'
        Test-Path $script:P.Prev | Should -BeFalse
        Test-Path $script:P.Failed | Should -BeFalse
        Test-Path $script:P.Trial | Should -BeFalse
        (Get-Content (Join-Path $script:Base 'version.txt') -Raw).Trim() | Should -Be 'v2.4.0'
        Get-OESkip $script:App | Should -Be 'v2.5.0'
        Get-OERollbackNotice $script:App | Should -Be 'v2.5.0'
        Get-OERollbackNotice $script:App | Should -BeNullOrEmpty   # shown once
        # the same version again is not staged; a newer one is
        New-FakeApp $script:P.Next 'v2.5.0' 'new' | Out-Null
        Get-OEStaged $script:App | Should -BeNullOrEmpty
        Test-Path $script:P.Next | Should -BeFalse
        New-FakeApp $script:P.Next 'v2.5.1' 'newer' | Out-Null
        Get-OEStaged $script:App | Should -Be 'v2.5.1'
    }
    It 'removes a staged version that is not newer and does nothing' {
        Remove-Item -Recurse $script:P.Next
        New-FakeApp $script:P.Next 'v2.4.0' 'same' | Out-Null
        Invoke-OESwap $script:App 1 | Should -Be 'nothing'
        Get-Marker $script:App | Should -Be '# old'
        Test-Path $script:P.Next | Should -BeFalse
    }
    It 'leaves everything as it was when a file of the open panel is locked' {
        $fs = [IO.File]::Open((Join-Path $script:App 'OptiEleven.ps1'), 'Open', 'Read', 'None')
        try { Invoke-OESwap $script:App 1 | Should -Be 'locked' } finally { $fs.Dispose() }
        Get-Marker $script:App | Should -Be '# old'
        Get-Marker $script:P.Next | Should -Be '# new'
        Test-Path $script:P.Prev | Should -BeFalse
        Test-Path $script:P.Trial | Should -BeFalse
    }
    It 'forgets the trial when something else replaced the folder (run.ps1)' {
        Invoke-OESwap $script:App 1 | Out-Null
        Set-Content (Join-Path $script:App 'version.txt') 'v2.6.0'
        Register-OEStart $script:App | Should -Be 'normal'
        Test-Path $script:P.Trial | Should -BeFalse
        Clear-OELeftovers $script:App
        Test-Path $script:P.Prev | Should -BeFalse
    }
    It 'never deletes a folder of the user that only has the same name' {
        New-Item -ItemType Directory $script:P.Prev -Force | Out-Null
        Set-Content (Join-Path $script:P.Prev 'photo.txt') 'mine'
        Clear-OELeftovers $script:App
        Invoke-OESwap $script:App 1 | Should -Be 'busy'
        Get-Content (Join-Path $script:P.Prev 'photo.txt') | Should -Be 'mine'
        Get-Marker $script:App | Should -Be '# old'
    }
    It 'cannot roll back without a previous version' {
        Invoke-OERollback $script:App 1 | Should -Be 'noprev'
        Get-Marker $script:App | Should -Be '# old'
    }
}

Describe 'The helper process, on a fake app' {
    # The real Update.ps1 runs as the helper, but the 'panel' it opens is a two-line script in TestDrive.
    BeforeAll {
        $script:RealLocal = $env:LOCALAPPDATA
        $env:LOCALAPPDATA = Join-Path $TestDrive 'local'   # inherited by the helper: its log stays here
        New-Item -ItemType Directory $env:LOCALAPPDATA -Force | Out-Null
        function New-HelperCase([string]$NewPanel) {
            $base = Join-Path $TestDrive ('helper ' + [guid]::NewGuid().ToString('N'))   # with a space, like many user names
            $app = New-FakeApp (Join-Path $base 'app') 'v2.4.0'
            [IO.File]::WriteAllText((Join-Path $app 'OptiEleven.ps1'), "param(`$Page) Set-Content -LiteralPath '$base\old-opened.txt' `$Page")
            Copy-Item -LiteralPath $script:UpdatePath -Destination $app -Force
            $next = New-FakeApp "$app.next" 'v2.5.0'
            [IO.File]::WriteAllText((Join-Path $next 'OptiEleven.ps1'), $NewPanel.Replace('BASE', $base))
            $app
        }
        function Wait-For([scriptblock]$Until) { for ($i = 0; $i -lt 150; $i++) { if (& $Until) { return $true }; Start-Sleep -Milliseconds 200 }; $false }
    }
    AfterAll { $env:LOCALAPPDATA = $script:RealLocal }

    It 'waits for the panel to close, swaps, and opens the new version on the same page' {
        $app = New-HelperCase "param(`$Page) Remove-Item -LiteralPath (Join-Path `$PSScriptRoot '.update-trial'); Set-Content -LiteralPath 'BASE\new-opened.txt' `$Page"
        $base = Split-Path $app
        # the 'open panel': a process whose current folder is the app's, like OptiEleven.exe opened with a double click
        $panel = Start-Process powershell.exe -ArgumentList '-NoProfile', '-Command', 'Start-Sleep 3' -WorkingDirectory $app -WindowStyle Hidden -PassThru
        Push-Location $app
        try { Start-OEHelper 'swap' $app 'cleanup' $panel.Id } finally { Pop-Location }
        Wait-For { Test-Path "$base\new-opened.txt" } | Should -BeTrue
        (Get-Content "$base\new-opened.txt") | Should -Be 'cleanup'
        Get-OEVersionAt $app | Should -Be 'v2.5.0'
        Get-OEVersionAt "$app.prev" | Should -Be 'v2.4.0'
    }
    It 'goes back to the previous version when the new one ends without a window' {
        $app = New-HelperCase 'throw "broken"'
        $base = Split-Path $app
        Start-OEHelper 'swap' $app 'home' 0
        Wait-For { Test-Path "$base\old-opened.txt" } | Should -BeTrue
        Get-OEVersionAt $app | Should -Be 'v2.4.0'
        Get-OESkip $app | Should -Be 'v2.5.0'
    }
    It 'does not start again and again when a swap cannot be done' {
        Mock Start-OEHelper { [IO.File]::WriteAllText((Get-OEPaths $AppDir).Helper, (Get-Date).ToUniversalTime().ToString('o')) }
        $app = New-HelperCase 'exit'
        Invoke-OEStartup $app | Should -Be 'handoff'
        Invoke-OEStartup $app | Should -Be 'normal'   # the panel opened again by the helper: it stays open
        Get-OEStaged $app | Should -Be 'v2.5.0'       # and the update still waits
        [IO.File]::WriteAllText((Get-OEPaths $app).Helper, (Get-Date).ToUniversalTime().AddMinutes(-11).ToString('o'))
        Invoke-OEStartup $app | Should -Be 'handoff'
    }
}

Describe 'Wiring in the panel and the build' {
    BeforeAll { $script:Core = [IO.File]::ReadAllText($CorePath, [Text.Encoding]::UTF8) }
    It 'loads Update.ps1 only for the window, before the panel loads anything else' {
        $i = $script:Core.IndexOf('. $script:UpdateLib')
        $i | Should -BeGreaterThan 0
        $i | Should -BeLessThan $script:Core.IndexOf('$script:Root       =')
        $script:Core | Should -Match ([regex]::Escape('if (-not ($NoGui -or $Status -or $StatusData -or $Preset -or $Config)'))
    }
    It 'checks in the background, after the window is on screen' {
        $script:Core | Should -Match 'Start-Bg -Work \{ param\(\$LibText'
        $script:Core | Should -Match 'Confirm-OEStart \$PSScriptRoot'
    }
    It 'the build writes version.txt only for a vX.Y.Z tag' {
        $b = [IO.File]::ReadAllText((Join-Path $RepoRoot 'build\Build.ps1'))
        $b | Should -Match ([regex]::Escape("-cmatch '^v\d+(\.\d+){1,3}$'"))
        $b | Should -Match "Join-Path \`$app 'version.txt'"
    }
    It 'Update.ps1 does nothing when it is only dot-sourced' {
        $tk = $null; $er = $null
        $ast = [Management.Automation.Language.Parser]::ParseFile($script:UpdatePath, [ref]$tk, [ref]$er)
        $er | Should -BeNullOrEmpty
        # top level: only the param block, assignments, functions and the helper's 'if ($OEUpdateAction)'
        $other = @($ast.EndBlock.Statements | Where-Object {
            -not ($_ -is [Management.Automation.Language.FunctionDefinitionAst] -or $_ -is [Management.Automation.Language.AssignmentStatementAst] -or
                ($_ -is [Management.Automation.Language.IfStatementAst] -and $_.Clauses[0].Item1.Extent.Text -eq '$OEUpdateAction')) })
        $other | Should -BeNullOrEmpty
    }
}

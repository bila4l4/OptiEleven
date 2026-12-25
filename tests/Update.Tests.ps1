# Automatic updates (OptiEleven\Update.ps1): versions, the GitHub redirect, the hash check, the unpacking, and the
# swap / rollback state machine on temporary folders. Nothing here touches the network (downloads are mocked),
# the registry or the real install: everything happens under Pester's TestDrive (the helper tests also use a folder
# of their own in TEMP, which the helper deletes).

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
        Set-Content -LiteralPath (Join-Path $Dir 'files.txt') -Value 'OptiEleven.ps1', 'Update.ps1', 'files.txt', 'version.txt'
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
    It 'names no address but github.com' {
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
    It 'signatures: <Case>' -TestCases @(
        @{ Case = 'all valid, same signer'; One = 'Valid:CN=A'; Two = 'Valid:CN=A'; Need = 'CN=A'; Want = '' }
        @{ Case = 'one unsigned'; One = 'Valid:CN=A'; Two = 'NotSigned:'; Need = ''; Want = '*without a valid signature*' }
        @{ Case = 'one altered'; One = 'Valid:CN=A'; Two = 'HashMismatch:CN=A'; Need = ''; Want = '*without a valid signature*' }
        @{ Case = 'two signers'; One = 'Valid:CN=A'; Two = 'Valid:CN=B'; Need = ''; Want = '*more than one signer*' }
        @{ Case = 'another signer than this copy'; One = 'Valid:CN=B'; Two = 'Valid:CN=B'; Need = 'CN=A'; Want = '*expected CN=A*' }
        @{ Case = 'another signer that this copy lists'; One = 'Valid:CN=A'; Two = 'Valid:CN=A'; Need = @('CN=Old', 'CN=A'); Want = '' }
        @{ Case = 'a signer that this copy does not list'; One = 'Valid:CN=C'; Two = 'Valid:CN=C'; Need = @('CN=A', 'CN=B'); Want = '*expected CN=A or CN=B*' }
        @{ Case = 'two listed signers in one release'; One = 'Valid:CN=A'; Two = 'Valid:CN=B'; Need = @('CN=A', 'CN=B'); Want = '*more than one signer*' }
    ) {
        param($One, $Two, $Need, $Want)
        $script:Sig = @{ 'OptiEleven.ps1' = $One; 'Update.ps1' = $Two }
        Mock Get-AuthenticodeSignature {
            $f = if ($LiteralPath) { [string]$LiteralPath } else { [string]$FilePath }
            $st, $cn = $script:Sig[(Split-Path $f -Leaf)].Split(':')
            [pscustomobject]@{ Path = $f; Status = $st; SignerCertificate = $(if ($cn) { [pscustomobject]@{ Subject = $cn } }) }
        }
        $d = New-FakeApp (Join-Path $TestDrive 'sigs') 'v2.4.0'
        if ($Want) { { Assert-OESignatures $d $Need } | Should -Throw $Want } else { Assert-OESignatures $d $Need | Should -Be 'signed: CN=A' }
    }
    It 'accepts unsigned scripts unless this copy is signed' {
        $d = New-FakeApp (Join-Path $TestDrive 'sig') 'v2.4.0'
        Assert-OESignatures $d | Should -Be 'unsigned'
        { Assert-OESignatures $d 'CN=Someone' } | Should -Throw '*not signed*'
        { Assert-OESignatures $d 'CN=Someone', 'CN=Next' } | Should -Throw '*not signed*'
    }
    It 'who may sign the next update: <Case>' -TestCases @(
        @{ Case = 'the signer of this copy and its list'; One = 'Valid:CN=A'; Two = 'Valid:CN=A'; Want = @('CN=A', 'CN=New') }
        @{ Case = 'not the list if Update.ps1 was altered'; One = 'Valid:CN=A'; Two = 'HashMismatch:CN=A'; Want = @('CN=A') }
        @{ Case = 'not the list if somebody else signed Update.ps1'; One = 'Valid:CN=A'; Two = 'Valid:CN=New'; Want = @('CN=A') }
        @{ Case = 'nobody, not even the list, if the signature of this copy is broken'; One = 'HashMismatch:CN=A'; Two = 'Valid:CN=A'; Want = $null }
        @{ Case = 'nothing is asked of an unsigned copy'; One = 'NotSigned:'; Two = 'NotSigned:'; Want = @() }
    ) {
        param($One, $Two, $Want)
        $script:Sig = @{ 'OptiEleven.ps1' = $One; 'Update.ps1' = $Two }
        Mock Get-AuthenticodeSignature {
            $f = if ($LiteralPath) { [string]$LiteralPath } else { [string]$FilePath }
            $st, $cn = $script:Sig[(Split-Path $f -Leaf)].Split(':')
            [pscustomobject]@{ Path = $f; Status = $st; SignerCertificate = $(if ($cn) { [pscustomobject]@{ Subject = $cn } }) }
        }
        $OESigners = @('CN=New')
        $d = New-FakeApp (Join-Path $TestDrive 'who') 'v2.4.0'
        $got = @(Get-OESigner $d)
        if ($null -eq $Want) { $got.Count | Should -Be 1; $got[0] | Should -Match 'not valid' } else { $got -join '|' | Should -Be ($Want -join '|') }
    }
    It 'the list of signers is code of Update.ps1 and not something it reads' {
        $ast = [Management.Automation.Language.Parser]::ParseFile((Join-Path $AppDir 'Update.ps1'), [ref]$null, [ref]$null)
        $a = @($ast.FindAll({ param($x) $x -is [Management.Automation.Language.AssignmentStatementAst] -and $x.Left.Extent.Text -match 'OESigners' }, $true))
        $a.Count | Should -Be 1
        @($a[0].Right.FindAll({ param($x) $x -is [Management.Automation.Language.CommandAst] -or $x -is [Management.Automation.Language.VariableExpressionAst] }, $true)).Count | Should -Be 0
    }
}

Describe 'Unpacking' {
    It 'refuses a zip entry that leaves the folder: <Name>' -TestCases @(@{ Name = '../evil.txt' }, @{ Name = '..\evil.txt' }, @{ Name = 'a/../../slip-other/evil.txt' }, @{ Name = 'C:\evil-optieleven.txt' }) {
        param($Name)
        $zip = Join-Path $TestDrive ([guid]::NewGuid().ToString('N') + '.zip')
        $z = [IO.Compression.ZipFile]::Open($zip, 'Create')
        try { $e = $z.CreateEntry($Name); $w = New-Object IO.StreamWriter($e.Open()); $w.Write('x'); $w.Dispose() } finally { $z.Dispose() }
        { Expand-OEZip $zip (Join-Path $TestDrive 'slip') } | Should -Throw '*unsafe path*'
        Test-Path (Join-Path $TestDrive 'evil.txt') | Should -BeFalse
    }
    It 'refuses a zip that unpacks to too much' {
        $d = Join-Path $TestDrive 'big'; New-Item -ItemType Directory $d -Force | Out-Null
        $zip = New-FakeRelease $d 'v2.4.0'
        $keep = $script:OEMaxUnpacked; $script:OEMaxUnpacked = 5
        try { { Expand-OEZip $zip (Join-Path $d 'out') } | Should -Throw '*not an OptiEleven release*' } finally { $script:OEMaxUnpacked = $keep }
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
        Get-OEFolderProblem $app | Should -Be ''
        (Test-OEUpdatable $app).Ok | Should -BeTrue
        Remove-Item (Join-Path $app 'version.txt')
        (Test-OEUpdatable $app).Reason | Should -Be 'noversion'
    }
    It 'reads who else can write: <Case>' -TestCases @(
        @{ Case = 'user profile'; App = 'ME;FA'; Parent = 'ME;FA'; Want = '' }
        @{ Case = 'default folder under C:\, open to everyone signed in, like its app'; App = 'AU;0x1301bf'; Parent = 'AU;LC'; Want = '' }
        @{ Case = 'administrators only'; App = 'BU;FR'; Parent = 'ME;FA'; Want = 'protected' }
        @{ Case = 'administrators only, users may create folders beside it'; App = 'BU;FR'; Parent = 'AU;LC'; Want = 'protected' }
        @{ Case = 'only this user in the app, others may plant a folder beside it'; App = 'ME;FA'; Parent = 'AU;LC'; Want = 'shared' }
        @{ Case = 'only this user in the app, new folders beside it open to others'; App = 'ME;FA'; Parent = 'AU;0x1301bf;IO'; Want = 'shared' }
        @{ Case = 'another user can change the parent'; App = 'ME;FA'; Parent = 'S-1-5-21-1-2-3-1001;FA'; Want = 'shared' }
    ) {
        param($App, $Parent, $Want)
        function New-Acl([string]$Spec) {
            $me = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
            $x = $Spec.Replace('ME', $me).Split(';')
            $d = New-Object Security.AccessControl.DirectorySecurity
            $d.SetSecurityDescriptorSddlForm("O:BAD:(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI$(if ($x[2]) { 'IO' });$($x[1]);;;$($x[0]))")
            $d
        }
        $script:AclApp = New-Acl $App; $script:AclParent = New-Acl $Parent
        Mock Get-Acl { if ($LiteralPath -like '*\app') { $script:AclApp } else { $script:AclParent } }
        Get-OEFolderProblem (New-FakeApp (Join-Path $TestDrive 'acl\app') 'v2.4.0') | Should -Be $Want
    }
    It 'a planted <name>.next beside a protected app is neither offered, used nor deleted' {
        $app = New-FakeApp (Join-Path $TestDrive 'planted\app') 'v2.4.0'
        New-FakeApp "$app.next" 'v99.0.0' 'evil' | Out-Null
        Mock Get-OEFolderProblem { 'protected' }
        Mock Get-OELatestRelease { Get-OEReleaseInfo 'v2.4.0' }
        (Invoke-OEUpdateCheck -AppDir $app -SettingsPath (Join-Path $TestDrive 'planted\u.json') -Force).State | Should -Be 'uptodate'
        Invoke-OESwap $app 1 | Should -Be 'refused'
        Get-Marker $app | Should -Be '# old'
        Test-Path "$app.next" | Should -BeTrue
    }
    It 'leaves a folder with many other files alone' {
        $app = New-FakeApp (Join-Path $TestDrive 'mixed\app') 'v2.4.0'
        $keep = $script:OEMaxExtra; $script:OEMaxExtra = 2
        try { 1..3 | ForEach-Object { Set-Content (Join-Path $app "photo$_.txt") 'x' }; (Test-OEUpdatable $app).Reason | Should -Be 'mixed' } finally { $script:OEMaxExtra = $keep }
        Remove-Item (Join-Path $app 'files.txt')
        (Test-OEUpdatable $app).Reason | Should -Be 'mixed'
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
    It 'refuses an unsigned update for a signed copy' {
        New-FakeRelease $script:Rel 'v2.5.0' | Out-Null
        Mock Get-OESigner { 'CN=A' }
        { Save-OEUpdate $script:Info $script:App } | Should -Throw '*not signed*'
        Test-Path (Get-OEPaths $script:App).Next | Should -BeFalse
    }
    It 'after a network error keeps the panel quiet and tries again in an hour, not in a day' {
        $settings = Join-Path $script:Rel 'update.json'
        Mock Get-OELatestRelease { throw 'no network' }
        (Invoke-OEUpdateCheck -AppDir $script:App -SettingsPath $settings).State | Should -Be 'error'
        (Invoke-OEUpdateCheck -AppDir $script:App -SettingsPath $settings).State | Should -Be 'notdue'
        Test-OECheckDue (Get-OESettings $settings).LastCheck -Now (Get-Date).ToUniversalTime().AddMinutes(61) | Should -BeTrue
    }
    It 'asks again each time the panel opens, and says which version it is downloading' {
        $settings = Join-Path $script:Rel 'update.json'; New-FakeRelease $script:Rel 'v2.5.0' | Out-Null
        Set-OESettings $settings -Checked
        Mock Get-OELatestRelease { Get-OEReleaseInfo 'v2.5.0' }
        (Invoke-OEUpdateCheck -AppDir $script:App -SettingsPath $settings).State | Should -Be 'notdue'
        $p = @{ Tag = '' }
        (Invoke-OEUpdateCheck -AppDir $script:App -SettingsPath $settings -Now -Progress $p).State | Should -Be 'ready'
        $p.Tag | Should -Be 'v2.5.0'
        Set-OESettings $settings -Enabled $false
        (Invoke-OEUpdateCheck -AppDir $script:App -SettingsPath $settings -Now).State | Should -Be 'off'
    }
    It 'puts it in before the window opens, but does not wait for GitHub nor go round in circles' {
        Mock Test-OEOwnProcess { $true }
        $wait = { param($Done, $Tag = '') $script:Said = @(); Wait-OEUpdateJob @{ Handle = @{ IsCompleted = $Done }; Progress = @{ Tag = $Tag } } $script:App { param($v) $script:Said += $v } 1 }
        New-FakeApp "$($script:App).next" 'v2.5.0' 'waiting' | Out-Null
        & $wait $true | Should -Be 'v2.5.0'
        $sw = [Diagnostics.Stopwatch]::StartNew(); & $wait $false | Should -Be ''; $sw.ElapsedMilliseconds | Should -BeLessThan 700   # GitHub has not answered
        & $wait $false 'v2.5.0' | Should -Be ''; $script:Said | Should -Be @('v2.5.0')   # the download is slow: it waits a little, and it is told once
        $trial = (Get-OEPaths $script:App).Trial; Set-Content -LiteralPath $trial -Value '{}'
        & $wait $true | Should -Be ''; Remove-Item -LiteralPath $trial   # the last update has not shown its window yet
        Mock Test-OEHelperRecent { $true }; & $wait $true | Should -Be ''   # it has just failed
    }
    It 'does not download again a version that was rolled back' {
        Write-OEJson (Get-OEPaths $script:App).Skip ([pscustomobject]@{ Version = 'v2.5.0'; Noticed = $true })
        Mock Get-OELatestRelease { Get-OEReleaseInfo 'v2.5.0' }
        (Invoke-OEUpdateCheck -AppDir $script:App -SettingsPath (Join-Path $script:Rel 'u.json')).State | Should -Be 'skipped'
        Should -Invoke Invoke-OEDownload -Times 0
    }
    It 'replaces a waiting version when a newer one is out, and drops one that was withdrawn' {
        New-FakeRelease $script:Rel 'v2.5.0' | Out-Null
        New-FakeApp "$($script:App).next" 'v2.4.5' 'waiting' | Out-Null
        Mock Get-OELatestRelease { Get-OEReleaseInfo 'v2.5.0' }
        $u = Join-Path $script:Rel 'u.json'
        (Invoke-OEUpdateCheck -AppDir $script:App -SettingsPath $u -Force).Tag | Should -Be 'v2.5.0'
        Get-OEStaged $script:App | Should -Be 'v2.5.0'
        Mock Get-OELatestRelease { Get-OEReleaseInfo 'v2.4.0' }
        (Invoke-OEUpdateCheck -AppDir $script:App -SettingsPath $u -Force).State | Should -Be 'uptodate'
        Get-OEStaged $script:App | Should -BeNullOrEmpty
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
    It 'takes a damaged file as off: it may have said so' {
        $f = Join-Path $TestDrive 'settings\broken.json'
        New-Item -ItemType Directory (Split-Path $f) -Force | Out-Null
        Set-Content $f '{ "Enabled": fal'
        (Get-OESettings $f).Enabled | Should -BeFalse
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
    BeforeAll {
        function Set-OETrialTime([string]$App, [int]$Minutes) {
            $f = (Get-OEPaths $App).Trial; $t = Read-OEJson $f
            $t.Time = (Get-Date).ToUniversalTime().AddMinutes($Minutes).ToString('o'); Write-OEJson $f $t
        }
    }
    BeforeEach {
        $script:Base = Join-Path $TestDrive ('swap-' + [guid]::NewGuid().ToString('N'))
        $script:App = New-FakeApp (Join-Path $script:Base 'app') 'v2.4.0' 'old'
        Set-Content (Join-Path $script:Base 'version.txt') 'v2.4.0'   # run.ps1's copy
        $script:P = Get-OEPaths $script:App
        New-FakeApp $script:P.Next 'v2.5.0' 'new' | Out-Null
    }
    It 'a power cut right after the renames leaves the new version on trial' {
        Mock Sync-OERootVersion { throw 'power cut' }
        { Invoke-OESwap $script:App } | Should -Throw 'power cut'
        Get-Marker $script:App | Should -Be '# new'
        $t = Read-OEJson $script:P.Trial
        $t.From | Should -Be 'v2.4.0'
        $t.To | Should -Be 'v2.5.0'
    }
    It 'a read-only file left by an earlier try does not block the next one' {
        $f = Join-Path $script:P.Next 'left.txt'
        Set-Content $f 'x'; (Get-Item $f).IsReadOnly = $true
        Invoke-OESwap $script:App | Should -Be 'swapped'
        Test-Path (Join-Path $script:App 'left.txt') | Should -BeFalse
    }
    It 'a swap brings back the files of the user from an old .prev, and does nothing if it cannot' {
        New-FakeApp $script:P.Prev 'v2.3.0' 'older' | Out-Null
        Set-Content (Join-Path $script:P.Prev 'mine.txt') 'mine'
        $lock = [IO.File]::Open((Join-Path $script:P.Prev 'mine.txt'), 'Open', 'Read', 'None')
        try { Invoke-OESwap $script:App | Should -Be 'busy' } finally { $lock.Dispose() }
        Get-Content (Join-Path $script:P.Prev 'mine.txt') | Should -Be 'mine'
        Get-Marker $script:App | Should -Be '# old'
        Invoke-OESwap $script:App | Should -Be 'swapped'
        Get-Content (Join-Path $script:App 'mine.txt') | Should -Be 'mine'
    }
    It 'brings back the files of the user from a .prev that nobody is trying, before deleting it' {
        New-FakeApp $script:P.Prev 'v2.3.0' 'older' | Out-Null
        Set-Content (Join-Path $script:P.Prev 'mine.txt') 'mine'
        Clear-OELeftovers $script:App
        Get-Content (Join-Path $script:App 'mine.txt') | Should -Be 'mine'
        Get-Marker $script:App | Should -Be '# old'
        Test-Path $script:P.Prev | Should -BeFalse
    }
    It 'swaps the new version in, keeps the old one, and tells run.ps1' {
        Invoke-OESwap $script:App | Should -Be 'swapped'
        Get-Marker $script:App | Should -Be '# new'
        Get-Marker $script:P.Prev | Should -Be '# old'
        Test-Path $script:P.Next | Should -BeFalse
        Test-Path $script:P.Trial | Should -BeTrue
        (Get-Content (Join-Path $script:Base 'version.txt') -Raw).Trim() | Should -Be 'v2.5.0'
    }
    It 'keeps the previous version until the new window opens, then drops it' {
        Invoke-OESwap $script:App | Out-Null
        Register-OEStart $script:App | Should -Be 'trial'
        Confirm-OEStart $script:App | Should -BeTrue
        Test-Path $script:P.Prev | Should -BeFalse
        Test-Path $script:P.Trial | Should -BeFalse
        Register-OEStart $script:App | Should -Be 'normal'
        Confirm-OEStart $script:App | Should -BeFalse
    }
    It 'takes the tasks away when it goes back to a version without OptiEleven-Admin.exe, only in the installed copy' {
        Mock Clear-OETasks {}   # never the real ones of this PC
        Invoke-OESwap $script:App | Out-Null; Invoke-OERollback $script:App | Should -Be 'rolledback'
        Should -Invoke Clear-OETasks -Times 0
    }
    It 'rolls back on the third start without a window, and does not take that version again' {
        Invoke-OESwap $script:App | Out-Null
        Register-OEStart $script:App | Should -Be 'trial'
        Register-OEStart $script:App | Should -Be 'trial'
        Register-OEStart $script:App | Should -Be 'trial'   # three starts in a moment: impatient double clicks, not a broken version
        Set-OETrialTime $script:App -10
        Register-OEStart $script:App | Should -Be 'rollback'
        Invoke-OERollback $script:App | Should -Be 'rolledback'
        Get-Marker $script:App | Should -Be '# old'
        Get-OEVersionAt $script:App | Should -Be 'v2.4.0'
        Test-Path $script:P.Prev | Should -BeFalse
        Test-Path $script:P.Failed | Should -BeFalse
        Test-Path $script:P.Trial | Should -BeFalse
        (Get-Content (Join-Path $script:Base 'version.txt') -Raw).Trim() | Should -Be 'v2.5.0'   # so run.ps1 doesn't install it again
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
        Invoke-OESwap $script:App | Out-Null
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
    It 'keeps the files of the user through a swap, even when the release now has one of that name' {
        New-Item -ItemType Directory (Join-Path $script:App 'lang') -Force | Out-Null
        Set-Content (Join-Path $script:App 'my-profile.json') 'mine'
        Set-Content (Join-Path $script:App 'lang\fr.json') 'mine too'
        New-Item -ItemType Directory (Join-Path $script:P.Next 'lang') -Force | Out-Null
        Set-Content (Join-Path $script:P.Next 'lang\fr.json') 'official'
        Add-Content (Join-Path $script:P.Next 'files.txt') 'lang\fr.json'
        Set-Content (Join-Path $script:P.Next 'my-profile.json') 'older copy of a failed try'
        Invoke-OESwap $script:App | Should -Be 'swapped'
        Confirm-OEStart $script:App | Should -BeTrue
        Get-Content (Join-Path $script:App 'my-profile.json') | Should -Be 'mine'
        Get-Content (Join-Path $script:App 'lang\fr.json') | Should -Be 'official'
        Get-Content (Join-Path $script:App 'lang\fr.json.user') | Should -Be 'mine too'
    }
    It 'a try that failed leaves nothing that blocks the next one (a script of the user in a signed copy)' {
        Set-Content (Join-Path $script:App 'mine.ps1') '# mine'
        Mock Get-OESigner { 'CN=A' }
        Mock Assert-OESignatures { if (Test-Path (Join-Path $Dir 'mine.ps1')) { throw 'scripts without a valid signature: mine.ps1' }; 'signed' }
        $hold = [IO.File]::Open((Join-Path $script:App 'OptiEleven.ps1'), 'Open', 'Read', 'ReadWrite')
        try { Invoke-OESwap $script:App 1 | Should -Be 'locked' } finally { $hold.Dispose() }
        Test-Path (Join-Path $script:P.Next 'mine.ps1') | Should -BeTrue   # the leftover this is about
        Invoke-OESwap $script:App | Should -Be 'swapped'
        Get-Content (Join-Path $script:App 'mine.ps1') | Should -Be '# mine'
    }
    It 'puts the app back when the second rename fails (<Way>)' -TestCases @(@{ Way = 'swap' }, @{ Way = 'rollback' }) {
        param($Way)
        if ($Way -eq 'rollback') { Invoke-OESwap $script:App | Should -Be 'swapped' }
        $script:FailFrom = if ($Way -eq 'swap') { $script:P.Next } else { $script:P.Prev }
        Mock Rename-OEDir { if ($From -eq $script:FailFrom) { return $false }; [IO.Directory]::Move($From, $To); $true }
        $(if ($Way -eq 'swap') { Invoke-OESwap $script:App 1 } else { Invoke-OERollback $script:App 1 }) | Should -Be 'failed'
        Get-Marker $script:App | Should -Be $(if ($Way -eq 'swap') { '# old' } else { '# new' })
        Test-Path $script:FailFrom | Should -BeTrue
    }
    It 'does not delete through a link' {
        $real = New-FakeApp (Join-Path $script:Base 'elsewhere') 'v1.0.0' 'precious'
        New-Item -ItemType Junction -Path $script:P.Prev -Value $real | Out-Null
        try { Invoke-OESwap $script:App 1 | Should -Be 'busy'; Get-Marker $real | Should -Be '# precious' }
        finally { [IO.Directory]::Delete($script:P.Prev) }
    }
    It 'drops an older download of run.ps1 that would install itself over the new version' {
        New-FakeApp (Join-Path $script:Base 'next') 'v2.3.0' | Out-Null
        Invoke-OESwap $script:App | Should -Be 'swapped'
        Test-Path (Join-Path $script:Base 'next') | Should -BeFalse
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
        function Wait-For([scriptblock]$Until) { for ($i = 0; $i -lt 450; $i++) { if (& $Until) { return $true }; Start-Sleep -Milliseconds 200 }; $false }
    }
    AfterAll { $env:LOCALAPPDATA = $script:RealLocal }

    It 'waits for the panel to close, swaps, and opens the new version on the same page' {
        $app = New-HelperCase "param(`$Page) Remove-Item -LiteralPath (Join-Path `$PSScriptRoot '.update-trial'); Set-Content -LiteralPath 'BASE\new-opened.txt' `$Page"
        $base = Split-Path $app
        # the 'open panel': a process whose current folder is the app's, like OptiEleven.exe opened with a double click
        $panel = Start-Process powershell.exe -ArgumentList '-NoProfile', '-Command', 'Start-Sleep 8' -WorkingDirectory $app -WindowStyle Hidden -PassThru
        Push-Location $app
        try { Start-OEHelper 'swap' $app 'cleanup' $panel.Id } finally { Pop-Location }
        $panel.HasExited | Should -BeFalse   # the helper is already up and waits for it
        Wait-For { (Get-Content "$base\new-opened.txt" -ErrorAction SilentlyContinue) -eq 'cleanup' } | Should -BeTrue
        $panel.HasExited | Should -BeTrue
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
    Context 'what a start of the panel decides' {
        BeforeEach {
            $script:Case = New-HelperCase 'exit'
            Mock Test-OEOwnProcess { $true }
            Mock Start-OEHelper { [IO.File]::WriteAllText((Get-OEPaths $AppDir).Helper, (Get-Date).ToUniversalTime().ToString('o')) }
        }
        AfterEach { if ($script:OEPanelMutex) { $script:OEPanelMutex.Dispose(); $script:OEPanelMutex = $null } }
        It 'hands a waiting update to the helper once, not again and again when it cannot be done' {
            Invoke-OEStartup $script:Case | Should -Be 'handoff'
            Should -Invoke Start-OEHelper -Times 1 -Exactly -ParameterFilter { $Action -eq 'swap' }
            Invoke-OEStartup $script:Case | Should -Be 'normal'   # opened again by the helper: it stays open
            $script:OEPanelMutex.Dispose()
            Get-OEStaged $script:Case | Should -Be 'v2.5.0'       # and the update still waits
            [IO.File]::WriteAllText((Get-OEPaths $script:Case).Helper, (Get-Date).ToUniversalTime().AddHours(-25).ToString('o'))
            Invoke-OEStartup $script:Case | Should -Be 'handoff'
        }
        It 'opens with its own mutex even while another program holds the one of the helper' {
            $h = New-OEMutex $script:Case 'helper'
            try {
                Invoke-OEStartup $script:Case | Should -Be 'normal'
                $script:OEPanelMutex | Should -Not -BeNullOrEmpty
            }
            finally { $h.Dispose() }
        }
        It 'does nothing when updates are off, or from an open console' {
            Set-OESettings -Enabled $false
            try { Invoke-OEStartup $script:Case | Should -Be 'normal' } finally { Set-OESettings -Enabled $true }
            $script:OEPanelMutex.Dispose()
            Mock Test-OEOwnProcess { $false }
            Invoke-OEStartup $script:Case | Should -Be 'normal'
            Should -Invoke Start-OEHelper -Times 0
        }
        It 'does nothing while another panel has the folder open, and the helper neither' {
            $other = New-OEMutex $script:Case 'panel'
            try {
                Invoke-OEStartup $script:Case | Should -Be 'normal'
                Mock Start-OEPanel { }
                Invoke-OEHelper 'swap' $script:Case 0 'home'
                Get-OEVersionAt $script:Case | Should -Be 'v2.4.0'
                Get-OEHelperResult $script:Case | Should -Be 'busy'
                Should -Invoke Start-OEPanel -Times 0
                Should -Invoke Start-OEHelper -Times 0
                Test-OEOtherPanel $script:Case | Should -BeTrue
            }
            finally { $other.Dispose() }
            Test-OEOtherPanel $script:Case | Should -BeFalse   # its own mutex doesn't count
            Close-OEPanelMutex
            Test-OEMutex $script:Case 'panel' | Should -BeFalse
        }
        It 'steps aside while the helper works' {
            $h = New-OEMutex $script:Case 'helper'
            try {
                Invoke-OEStartup $script:Case | Should -Be 'normal'   # no marker of the helper: some other program holds the name
                [IO.File]::WriteAllText((Get-OEPaths $script:Case).Helper, (Get-Date).ToUniversalTime().ToString('o'))
                Invoke-OEStartup $script:Case | Should -Be 'handoff'
                Should -Invoke Start-OEHelper -Times 0
            }
            finally { $h.Dispose() }
        }
        It 'touches nothing while the panel is still open' {
            Mock Start-OEPanel { }
            $open = New-OEMutex $script:Case 'panel'
            try { Invoke-OEHelper 'swap' $script:Case $PID 'home' 1 } finally { $open.Dispose() }
            Get-OEVersionAt $script:Case | Should -Be 'v2.4.0'
            Should -Invoke Start-OEPanel -Times 0 -Exactly
        }
        It 'opens the panel when the one that handed over has no window and does not end' {
            Mock Start-OEPanel { }
            Invoke-OEHelper 'swap' $script:Case $PID 'home' 1
            Get-OEVersionAt $script:Case | Should -Be 'v2.4.0'
            Should -Invoke Start-OEPanel -Times 1 -Exactly
        }
        It 'keeps waiting for a panel that is just ending and cannot be waited for yet' {
            # seen on a GitHub runner: Wait-Process failed at once, the process was still listed, and nothing opened
            $script:Asked = 0
            Mock Wait-Process { throw 'Access is denied' }
            Mock Get-Process { [pscustomobject]@{ Id = $Id } }
            Mock Test-OERunning { (++$script:Asked) -lt 4 }
            Mock Start-OEPanel { }
            Invoke-OEHelper 'swap' $script:Case 999999 'home'
            Get-OEVersionAt $script:Case | Should -Be 'v2.5.0'
            Should -Invoke Start-OEPanel -Times 1 -Exactly
        }
        It 'tells a running process from one that ended' {
            Test-OERunning $PID | Should -BeTrue
            $p = Start-Process cmd.exe -ArgumentList '/c exit' -WindowStyle Hidden -PassThru
            $null = $p.Handle; $p.WaitForExit()
            Test-OERunning $p.Id | Should -BeFalse
        }
    }
    It 'opens the panel as usual when the helper cannot start' {
        $app = New-HelperCase 'exit'
        Set-Content -LiteralPath (Join-Path $app 'Update.ps1') 'exit 1'   # as if an antivirus had stopped it
        { Start-OEHelper 'swap' $app 'home' 0 } | Should -Throw '*did not start*'
        Get-OEVersionAt $app | Should -Be 'v2.4.0'
    }
    It 'knows a process that ends with the panel from an open console' {
        Test-OEOwnProcess 'OptiEleven' @('OptiEleven.exe') | Should -BeTrue
        Test-OEOwnProcess 'powershell' @('powershell', '-NoProfile', '-File', 'C:\x\OptiEleven.ps1') | Should -BeTrue
        Test-OEOwnProcess 'powershell' @('powershell', '-NoExit', '-File', 'C:\x\OptiEleven.ps1') | Should -BeFalse
        Test-OEOwnProcess 'powershell' @('powershell') | Should -BeFalse
        Test-OEOwnProcess 'powershell_ise' @('powershell_ise') | Should -BeFalse
    }
}

Describe 'Wiring in the panel and the build' {
    BeforeAll { $script:Core = [IO.File]::ReadAllText($CorePath, [Text.Encoding]::UTF8) }
    It 'loads Update.ps1 only for the window, before the panel loads anything else' {
        $i = $script:Core.IndexOf('. $script:UpdateLib')
        $i | Should -BeGreaterThan 0
        $i | Should -BeLessThan $script:Core.IndexOf('$script:Root       =')
        $script:Core | Should -Match ([regex]::Escape('if (-not ($NoGui -or $Status -or $StatusData -or $PanelJob -or $QuickBoost -or $Preset -or $Config)'))
    }
    It 'ends at once on a handoff, and trusts a new version only when its window is on screen' {
        $ast = [Management.Automation.Language.Parser]::ParseInput($script:Core, [ref]$null, [ref]$null)
        $if = $ast.Find({ param($a) $a -is [Management.Automation.Language.IfStatementAst] -and $a.Clauses[0].Item1.Extent.Text -match '^\(Invoke-OEStartup .*-eq ''handoff''$' }, $true)
        $if.Clauses[0].Item2.Statements[0] | Should -BeOfType ([Management.Automation.Language.ReturnStatementAst])
        $ok = @($ast.FindAll({ param($a) $a -is [Management.Automation.Language.CommandAst] -and $a.GetCommandName() -eq 'Confirm-OEStart' }, $true))
        $ok.Count | Should -Be 1
        for ($n = $ok[0].Parent; $n -and -not ($n -is [Management.Automation.Language.InvokeMemberExpressionAst]); $n = $n.Parent) { }
        $n.Member.Value | Should -Be 'Add_ContentRendered'
        $script:Core | Should -Match 'Start-Bg -Work \{ param\(\$LibText'
    }
    It 'the build writes version.txt only for a vX.Y.Z tag' {
        $b = [IO.File]::ReadAllText((Join-Path $RepoRoot 'build\Build.ps1'))
        $b | Should -Match ([regex]::Escape("-cmatch '^v\d+(\.\d+){1,3}$'"))
        $b | Should -Match "Join-Path \`$app 'version.txt'"
        $b | Should -Match "Join-Path \`$app 'files.txt'"
    }
    It 'the build makes OptiEleven-Admin.exe before the list of files, and it is signed like the others' {
        $b = [IO.File]::ReadAllText((Join-Path $RepoRoot 'build\Build.ps1'))
        $b.IndexOf("'Native.ps1') -Out") | Should -BeGreaterThan $b.IndexOf("Join-Path `$app 'version.txt'"); $b.IndexOf("'Native.ps1') -Out") | Should -BeLessThan $b.IndexOf('# files.txt: what belongs')
        foreach ($f in '.signpath\artifact-configuration.xml', 'OptiEleven\Update.ps1') { [IO.File]::ReadAllText((Join-Path $RepoRoot $f)) | Should -Match 'OptiEleven-Admin\.exe' }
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

Describe 'run.ps1 after a power cut in the middle of an update' {
    BeforeAll {
        $run = [IO.File]::ReadAllText((Join-Path $RepoRoot 'run.ps1')) -replace "`r", ''
        $i = $run.IndexOf('    if (-not (Test-Path -LiteralPath $app)) {'); $e = $run.IndexOf('    # an update downloaded last time goes in now')
        if ($i -lt 0 -or $e -lt $i) { throw 'run.ps1: recovery block not found' }
        $script:Recover = [scriptblock]::Create('param($home_, $app)' + "`n" + $run.Substring($i, $e - $i))
        function Write-Step($Text) { $script:Said = $Text }
        function New-Home([string]$Name) { $script:Said = $null; (New-Item -ItemType Directory (Join-Path $TestDrive $Name)).FullName }
    }
    It 'puts the newest backup back when app is missing' {
        $h = New-Home 'cut'; [void](New-FakeApp "$h\app.old" 'v2.4.0' 'four'); [void](New-FakeApp "$h\app.prev" 'v2.10.0' 'ten')
        & $script:Recover $h "$h\app"
        Get-Marker "$h\app" | Should -Be '# ten'
        Test-Path "$h\app.prev" | Should -BeFalse; Test-Path "$h\app.old" | Should -BeTrue
        $script:Said | Should -Match 'previous version is back'
    }
    It 'leaves an app that is there alone' {
        $h = New-Home 'fine'; [void](New-FakeApp "$h\app" 'v2.4.0' 'now'); [void](New-FakeApp "$h\app.prev" 'v2.5.0' 'other')
        & $script:Recover $h "$h\app"
        Get-Marker "$h\app" | Should -Be '# now'; Test-Path "$h\app.prev" | Should -BeTrue; $script:Said | Should -BeNullOrEmpty
    }
    It 'ignores a backup without a version, or without the panel, and an empty folder' {
        $h = New-Home 'none'; [void](New-FakeApp "$h\app.prev" ''); [void](New-Item -ItemType Directory "$h\app.old"); Set-Content "$h\app.old\version.txt" 'v2.4.0'
        & $script:Recover $h "$h\app"
        Test-Path "$h\app" | Should -BeFalse; $script:Said | Should -BeNullOrEmpty
    }
}

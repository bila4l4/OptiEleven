# OptiEleven-Setup.exe: OptiEleven\Setup.ps1 on fake copies in TestDrive (a test registry key, no real shortcut touched), and the real program
# compiled around a small zip. That program works in Program Files, so it only runs on the machines of GitHub, and with stand-ins for its scripts.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $script:Root = Split-Path $PSScriptRoot -Parent
    foreach ($f in 'Update.ps1', 'Desktop.ps1', 'Admin.ps1', 'Setup.ps1') { . (Join-Path $script:Root "OptiEleven\$f") }
    $src = [regex]::Match([IO.File]::ReadAllText($CorePath, [Text.Encoding]::UTF8), "(?s)\$GpSource = @'\r?\n(.+?)\r?\n'@").Groups[1].Value
    if (-not ('GP.Link' -as [type])) { Add-Type -TypeDefinition $src }
    $script:OELogFile = Join-Path $TestDrive 'update.log'
    $script:Key = "HKCU:\Software\OptiElevenSetupTest-$([guid]::NewGuid().ToString('N'))"
    # a release folder: a few files, files.txt and version.txt
    function New-Copy([string]$Dir, [string]$Version, [string]$Text = $Version, [switch]$NoList) {
        [void][IO.Directory]::CreateDirectory("$Dir\native")
        foreach ($f in 'OptiEleven.ps1', 'OptiEleven.exe', 'native\x.dll') { [IO.File]::WriteAllText("$Dir\$f", $Text) }
        if ($Version) { [IO.File]::WriteAllText("$Dir\version.txt", $Version) }
        if (-not $NoList) { [IO.File]::WriteAllLines("$Dir\files.txt", @('OptiEleven.ps1', 'OptiEleven.exe', 'native\x.dll', 'version.txt', 'files.txt')) }
        $Dir
    }
    function Get-Text([string]$App) { [IO.File]::ReadAllText("$App\OptiEleven.exe") }
}
AfterAll { Remove-Item -LiteralPath $script:Key -Recurse -Force -ErrorAction SilentlyContinue }

Describe 'Installing' {
    BeforeEach { $script:Home_ = Join-Path $TestDrive "$([guid]::NewGuid().ToString('N'))\OptiEleven"; $script:App = "$($script:Home_)\app" }
    It 'puts the app in a clean PC, with the version that run.ps1 reads' {
        Install-OECopy (New-Copy "$($script:Home_)\in" 'v2.6.0') $script:App | Should -Be 'installed'
        Get-Text $script:App | Should -Be 'v2.6.0'; Test-Path "$($script:Home_)\in" | Should -BeFalse
        (Get-Content "$($script:Home_)\version.txt" -Raw).Trim() | Should -Be 'v2.6.0'
    }
    It 'replaces an older copy and the same version, and keeps the files of the user' {
        [void](New-Copy $script:App 'v2.5.0'); [IO.File]::WriteAllText("$($script:App)\mine.json", 'mine')
        Install-OECopy (New-Copy "$($script:Home_)\in" 'v2.6.0') $script:App | Should -Be 'installed'
        Get-Text $script:App | Should -Be 'v2.6.0'; Get-Content "$($script:App)\mine.json" | Should -Be 'mine'
        Install-OECopy (New-Copy "$($script:Home_)\in" 'v2.6.0' 'repaired') $script:App | Should -Be 'installed'
        Get-Text $script:App | Should -Be 'repaired'; Get-Content "$($script:App)\mine.json" | Should -Be 'mine'
    }
    It 'replaces 2.3.0 and older, which have no files.txt, and a damaged copy' {
        [void](New-Copy $script:App 'v2.3.0' -NoList)
        Install-OECopy (New-Copy "$($script:Home_)\in" 'v2.6.0') $script:App | Should -Be 'installed'; Get-Text $script:App | Should -Be 'v2.6.0'
        [IO.File]::Delete("$($script:App)\OptiEleven.exe"); [IO.File]::Delete("$($script:App)\version.txt")
        Install-OECopy (New-Copy "$($script:Home_)\in" 'v2.6.0') $script:App | Should -Be 'installed'; Get-Text $script:App | Should -Be 'v2.6.0'
        @(Get-ChildItem $script:Home_ -Directory | ForEach-Object Name | Where-Object { $_ -like 'app.old*' }).Count | Should -Be 0
    }
    It 'never goes back to an older version, and asks to close an open panel without touching it' {
        [void](New-Copy $script:App 'v2.7.0')
        Install-OECopy (New-Copy "$($script:Home_)\in" 'v2.6.0') $script:App | Should -Be 'newer'; Get-Text $script:App | Should -Be 'v2.7.0'
        $m = New-OEMutex $script:App 'panel'
        try { Install-OECopy (New-Copy "$($script:Home_)\in2" 'v2.8.0') $script:App | Should -Be 'open' } finally { $m.Dispose() }
        Get-Text $script:App | Should -Be 'v2.7.0'
        $f = [IO.File]::Open("$($script:App)\OptiEleven.exe", 'Open', 'Read', 'None')   # a file in use
        try { Install-OECopy "$($script:Home_)\in2" $script:App 0 | Should -Be 'open' } finally { $f.Dispose() }
        Get-Text $script:App | Should -Be 'v2.7.0'
        Install-OECopy "$($script:Home_)\in2" $script:App | Should -Be 'installed'   # and Try again works
        Get-Text $script:App | Should -Be 'v2.8.0'
    }
}

Describe 'In Program Files' {
    BeforeEach {
        $script:PF = Join-Path $TestDrive "$([guid]::NewGuid().ToString('N'))\OptiEleven\app"; $script:OEDataDir = Join-Path $TestDrive "$([guid]::NewGuid().ToString('N'))\OptiEleven"
        # never the windows, the tasks or the entries of this PC
        Mock Close-OEPanels { $true }; Mock Sync-OETask {}; Mock Test-OEOwnDesktop { $true }; Mock Move-OELinks {}; Mock Register-OEInstalled {}; Mock Set-OEStartMenu {}; Mock Install-OEProtected { 'installed' }; Mock Stop-OETray { $true }
    }
    It 'asks for nothing if this version, or a newer one, is there with all its files' {
        $in = New-Copy (Join-Path $TestDrive "$([guid]::NewGuid().ToString('N'))") 'v2.9.0'
        Test-OEReady $in $script:PF | Should -BeFalse
        [void](New-Copy $script:PF 'v2.8.0'); Test-OEReady $in $script:PF | Should -BeFalse
        [void](New-Copy $script:PF 'v2.9.0'); Test-OEReady $in $script:PF | Should -BeTrue
        [void](New-Copy $script:PF 'v3.0.0'); Test-OEReady $in $script:PF | Should -BeTrue
        [IO.File]::Delete("$($script:PF)\OptiEleven.exe"); Test-OEReady $in $script:PF | Should -BeFalse   # the antivirus took one: it is put back
    }
    It 'closes what is open, installs and makes the task' {
        $in = New-Copy (Join-Path $TestDrive "$([guid]::NewGuid().ToString('N'))") 'v2.9.0'; [void](New-Copy $script:PF 'v2.8.0')
        Install-OEForAll $in $script:PF | Should -Be 'installed'
        Should -Invoke Close-OEPanels -Times 1 -Exactly; Should -Invoke Install-OEProtected -Times 1 -Exactly; Should -Invoke Sync-OETask -Times 1 -Exactly
    }
    It 'changes nothing if a window stays open, and makes no task for the account of another password' {
        $in = New-Copy (Join-Path $TestDrive "$([guid]::NewGuid().ToString('N'))") 'v2.9.0'
        Mock Test-OEOwnDesktop { $false }; Install-OEForAll $in $script:PF | Should -Be 'installed'; Should -Invoke Sync-OETask -Times 0
        Mock Close-OEPanels { $false }; Install-OEForAll $in $script:PF | Should -Be 'open'; Should -Invoke Install-OEProtected -Times 1 -Exactly
    }
    It 'does not close a newer version to put this one' {
        $in = New-Copy (Join-Path $TestDrive "$([guid]::NewGuid().ToString('N'))") 'v2.9.0'; [void](New-Copy $script:PF 'v3.0.0'); Mock Install-OEProtected { 'newer' }
        Install-OEForAll $in $script:PF | Should -Be 'newer'; Should -Invoke Close-OEPanels -Times 0; Should -Invoke Sync-OETask -Times 0
    }
    It 'takes the shortcuts there and the old copy away, but not the files of the user' {
        [void](New-Copy $script:PF 'v2.9.0'); $old = New-Copy (Join-Path $script:OEDataDir 'app') 'v2.6.0'
        Complete-OEInstall $script:PF; $old | Should -Not -Exist
        Should -Invoke Move-OELinks -Times 1 -Exactly -ParameterFilter { $From -eq $old -and $To -eq $script:PF }; Should -Invoke Register-OEInstalled -Times 1 -Exactly -ParameterFilter { $AppDir -eq $script:PF }
        [void](New-Copy $old 'v2.6.0'); [IO.File]::WriteAllText("$old\mi-perfil.json", 'x'); Complete-OEInstall $script:PF; "$old\mi-perfil.json" | Should -Exist
    }
}

Describe 'Closing the windows' {
    It 'asks them to close and says if one stays' {
        # two windows of the test, with a name of their own: never those of OptiEleven
        $name = "oewin$([guid]::NewGuid().ToString('N').Substring(0, 8))"; $exe = Join-Path $TestDrive "$name.exe"
        Add-Type -TypeDefinition 'using System; using System.Windows.Forms; static class W { [STAThread] static void Main(string[] a) { var f = new Form { Text = "OptiEleven test", ShowInTaskbar = false }; if (a.Length > 0) f.FormClosing += (s, e) => e.Cancel = true; Application.Run(f); } }' -ReferencedAssemblies System.Windows.Forms -OutputAssembly $exe -OutputType WindowsApplication
        Close-OEPanels 1 $name | Should -BeTrue   # none
        foreach ($stays in $false, $true) {
            $q = if ($stays) { Start-Process $exe -ArgumentList 'stay' -PassThru } else { Start-Process $exe -PassThru }
            try { for ($i = 0; $i -lt 100; $i++) { $q.Refresh(); if ($q.MainWindowHandle -ne 0) { break }; Start-Sleep -Milliseconds 100 }; Close-OEPanels $(if ($stays) { 2 } else { 20 }) $name | Should -Be (-not $stays) }
            finally { if (-not $q.HasExited) { $q.Kill() } }
        }
    }
}

Describe 'Taking it out' {
    It 'removes its files, settings, shortcuts and entry, and leaves what is not its own' {
        $home_ = Join-Path $TestDrive 'out\OptiEleven'; $app = "$home_\app"; $links = Join-Path $TestDrive 'links'; [void][IO.Directory]::CreateDirectory("$links\folder")
        [void](New-Copy $app 'v2.6.0'); [IO.File]::WriteAllText("$home_\ai.key", 'x'); [void](New-Copy "$app.prev" 'v2.5.0'); [IO.File]::WriteAllText("$TestDrive\set.exe", 'setup')
        $away = Join-Path $TestDrive 'documents'; [void][IO.Directory]::CreateDirectory($away); [IO.File]::WriteAllText("$away\photo.jpg", 'x')
        New-Item -ItemType Junction -Path "$home_\link" -Target $away | Out-Null
        [GP.Link]::Save("$links\folder\Mine.lnk", "$app\OptiEleven.exe", 'x', 'x'); [GP.Link]::Save("$links\Other.lnk", "$env:SystemRoot\notepad.exe", 'x', 'x')
        Register-OEUninstall $app "$TestDrive\set.exe" $script:Key
        $e = Get-ItemProperty $script:Key; $e.DisplayName | Should -Be 'OptiEleven'; $e.DisplayVersion | Should -Be '2.6.0'; $e.UninstallString | Should -Be "`"$home_\Uninstall.exe`" -Uninstall"
        [IO.File]::WriteAllText("$app\version.txt", 'v2.7.0'); Sync-OEInstalledVersion $app $script:Key; (Get-ItemProperty $script:Key).DisplayVersion | Should -Be '2.7.0'
        $m = New-OEMutex $app 'panel'; try { Uninstall-OECopy $app $script:Key @($links) | Should -Be 'open' } finally { $m.Dispose() }
        Test-Path "$app\OptiEleven.exe" | Should -BeTrue
        Uninstall-OECopy $app $script:Key @($links, "$TestDrive\nothing") | Should -Be 'removed'
        Test-Path $home_ | Should -BeFalse; Test-Path $script:Key | Should -BeFalse
        Test-Path "$links\folder\Mine.lnk" | Should -BeFalse; Test-Path "$links\Other.lnk" | Should -BeTrue; Test-Path "$away\photo.jpg" | Should -BeTrue
    }
    It 'keeps a file of the user, and a bad line in files.txt can not reach outside' {
        $home_ = Join-Path $TestDrive 'keep\OptiEleven'; $app = "$home_\app"; [void](New-Copy $app 'v2.6.0'); [IO.File]::WriteAllText("$app\mine.json", 'mine'); [IO.File]::WriteAllText("$TestDrive\keep\safe.txt", 'x')
        [IO.File]::AppendAllText("$app\files.txt", "..\..\safe.txt`r`n$TestDrive\keep\safe.txt`r`n")
        Uninstall-OECopy $app $script:Key @() | Should -Be 'removed'
        @(Get-ChildItem $home_ -Recurse -File | ForEach-Object Name) | Should -Be @('mine.json'); Test-Path "$TestDrive\keep\safe.txt" | Should -BeTrue
        { Uninstall-OECopy "$TestDrive\keep" $script:Key @() } | Should -Throw
    }
}

Describe 'The program' {
    It 'compiles around a zip, unpacks it and says how it went' {
        $dist = Join-Path $TestDrive 'dist'; $rel = Join-Path $TestDrive 'rel\OptiEleven'; [void][IO.Directory]::CreateDirectory("$rel\native"); [void][IO.Directory]::CreateDirectory($dist)
        [IO.File]::WriteAllText("$rel\version.txt", 'v9.8.7')
        # stand-ins: they write down what they got, and touch nothing of this PC
        $got = Join-Path $TestDrive 'got.txt'; $busy = Join-Path $TestDrive 'busy'
        [IO.File]::WriteAllText("$rel\Update.ps1", ''); [IO.File]::WriteAllText("$rel\Admin.ps1", ''); [IO.File]::WriteAllText("$rel\Desktop.ps1", 'function Start-OETray {}')
        [IO.File]::WriteAllText("$rel\Setup.ps1", @"
function Test-OEReady { `$false }
function Install-OEForAll(`$From, `$App) { [IO.File]::WriteAllText('$got', "`$From|`$App"); if (Test-Path '$busy') { 'open' } else { 'installed' } }
function Complete-OEInstall(`$App) { [IO.File]::AppendAllText('$got', "|`$App") }
function Uninstall-OECopy { 'open' }
"@)
        Add-Type -TypeDefinition 'public class SetupStandIn {}' -OutputAssembly "$rel\native\OptiEleven.Native.dll"
        Compress-Archive -LiteralPath $rel -DestinationPath "$dist\OptiEleven.zip"
        & (Join-Path $script:Root 'build\Setup.ps1') -Dist $dist | Out-Null
        $exe = "$dist\OptiEleven-Setup.exe"; (Get-Item $exe).VersionInfo.FileVersion | Should -Be '9.8.7'
        $sums = @(Get-Content "$dist\SHA256SUMS.txt"); $sums.Count | Should -Be 2; Get-OEExpectedHash $sums | Should -Be (Get-FileHash "$dist\OptiEleven.zip").Hash
        # NEVER on the PC of a person: it works in Program Files, and with OptiEleven installed -Uninstall hands over to the real copy and removes it
        $pf = Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'OptiEleven'
        if (-not $env:GITHUB_ACTIONS -or -not (Test-OEAdmin) -or (Test-Path -LiteralPath $pf)) { return }
        (Start-Process $exe -ArgumentList '-Quiet' -Wait -PassThru).ExitCode | Should -Be 0
        $a = [IO.File]::ReadAllText($got) -split '\|'; $a[0] | Should -BeLike "$pf\optieleven-setup-*\OptiEleven"; $a[1] | Should -Be "$pf\app"; $a[2] | Should -Be "$pf\app"
        (Start-Process $exe -ArgumentList '-Elevated' -Wait -PassThru).ExitCode | Should -Be 0; [IO.File]::ReadAllText($got) | Should -Not -Match '\|.*\|'   # what is of the user is not done there
        [IO.File]::WriteAllText($busy, ''); foreach ($x in '-Quiet', '-Elevated') { (Start-Process $exe -ArgumentList $x -Wait -PassThru).ExitCode | Should -Be 2 }
        (Start-Process $exe -ArgumentList '-Uninstall', '-Quiet' -Wait -PassThru).ExitCode | Should -Be 2
        $pf | Should -Not -Exist   # nothing left of the unpacking
    }
}

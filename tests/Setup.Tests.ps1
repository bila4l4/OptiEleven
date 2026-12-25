# OptiEleven-Setup.exe: OptiEleven\Setup.ps1 on fake copies in TestDrive (a test registry key, no real shortcut touched), and the real program
# compiled around a small zip, with LOCALAPPDATA in TestDrive.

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
        # stand-ins: they answer with what they got, and touch nothing of this PC
        [IO.File]::WriteAllText("$rel\Update.ps1", 'function Get-OEVersionAt {}'); [IO.File]::WriteAllText("$rel\Admin.ps1", ''); [IO.File]::WriteAllText("$rel\Desktop.ps1", 'function Set-OEStartMenu {}')
        [IO.File]::WriteAllText("$rel\Setup.ps1", 'function Install-OECopy($From, $App) { [IO.File]::WriteAllText((Join-Path (Split-Path $App) "got.txt"), "$From|$App"); "installed" }; function Register-OEUninstall { }; function Uninstall-OECopy { "open" }')
        Add-Type -TypeDefinition 'public class SetupStandIn {}' -OutputAssembly "$rel\native\OptiEleven.Native.dll"
        Compress-Archive -LiteralPath $rel -DestinationPath "$dist\OptiEleven.zip"
        & (Join-Path $script:Root 'build\Setup.ps1') -Dist $dist | Out-Null
        $exe = "$dist\OptiEleven-Setup.exe"; (Get-Item $exe).VersionInfo.FileVersion | Should -Be '9.8.7'
        $sums = @(Get-Content "$dist\SHA256SUMS.txt"); $sums.Count | Should -Be 2; Get-OEExpectedHash $sums | Should -Be (Get-FileHash "$dist\OptiEleven.zip").Hash
        $env:LOCALAPPDATA, $was = (Join-Path $TestDrive 'local'), $env:LOCALAPPDATA
        try {
            (Start-Process $exe -ArgumentList '-Quiet' -Wait -PassThru).ExitCode | Should -Be 0
            [IO.File]::ReadAllText("$TestDrive\local\OptiEleven\got.txt") | Should -Match ([regex]::Escape("\OptiEleven|$TestDrive\local\OptiEleven\app") + '$')
            @(Get-ChildItem "$TestDrive\local\OptiEleven" | ForEach-Object Name) | Should -Be @('got.txt')   # nothing left of the unpacking
            # NEVER with OptiEleven installed: -Uninstall hands over to the real copy in Program Files, and removes it from this PC
            if (-not (Test-Path -LiteralPath (Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'OptiEleven'))) {
                (Start-Process $exe -ArgumentList '-Uninstall', '-Quiet' -Wait -PassThru).ExitCode | Should -Be 2
            }
        }
        finally { $env:LOCALAPPDATA = $was }
    }
}

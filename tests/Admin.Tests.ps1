# One permission (OptiEleven\Admin.ps1 and launcher\Admin.cs): the copy in Program Files, the task that opens it and what goes through it.
# The folders are in TestDrive. What needs administrator rights (the permissions of the folder and the task) runs on GitHub.

BeforeDiscovery { $script:Elevated = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator) }
BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $script:Root = Split-Path $PSScriptRoot -Parent
    foreach ($f in 'Update.ps1', 'Desktop.ps1', 'Admin.ps1', 'Setup.ps1') { . (Join-Path $script:Root "OptiEleven\$f") }
    $src = [regex]::Match([IO.File]::ReadAllText($CorePath, [Text.Encoding]::UTF8), "(?s)\$GpSource = @'\r?\n(.+?)\r?\n'@").Groups[1].Value
    if (-not ('GP.Link' -as [type])) { Add-Type -TypeDefinition $src }
    $script:OEDataDir = Join-Path $TestDrive 'data'; $script:OELogFile = Join-Path $TestDrive 'update.log'
    $script:PF = Join-Path $TestDrive 'Program Files\OptiEleven\app'
    function Get-OEInstalledApp { $script:PF }
    function New-Copy([string]$Dir, [string]$Version) {
        [void][IO.Directory]::CreateDirectory("$Dir\native")
        foreach ($f in 'OptiEleven.ps1', 'OptiEleven.exe', 'OptiEleven-Tray.exe', 'native\x.dll') { [IO.File]::WriteAllText("$Dir\$f", $Version) }
        [IO.File]::WriteAllText("$Dir\version.txt", $Version)
        [IO.File]::WriteAllLines("$Dir\files.txt", @('OptiEleven.ps1', 'OptiEleven.exe', 'OptiEleven-Tray.exe', 'native\x.dll', 'version.txt', 'files.txt'))
        $Dir
    }
    # launcher\Admin.cs as it is, in a program that prints what the test asks
    $script:Exe = Join-Path $TestDrive 'probe.exe'
    $main = Join-Path $TestDrive 'probe.cs'
    [IO.File]::WriteAllText($main, @'
using System;
using System.Linq;
static class Probe {
    static int Main(string[] a) {
        if (a[0] == "allowed") { Console.Write(Admin.Allowed(a.Skip(1).ToArray())); return 0; }
        if (a[0] == "line") { Console.Write(Admin.Line(a.Skip(1).ToArray())); return 0; }
        Admin.CleanEnvironment();
        foreach (System.Collections.DictionaryEntry x in Environment.GetEnvironmentVariables()) Console.WriteLine(x.Key + "=" + x.Value);
        return 0;
    }
}
'@)
    $log = & "$env:windir\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:exe "/out:$script:Exe" $main (Join-Path $script:Root 'launcher\Admin.cs') 2>&1
    if ($LASTEXITCODE) { throw "csc: $log" }
}

Describe 'What the task lets through' {
    It 'opens a page or a Boost' {
        foreach ($a in @('-Page', 'cleanup'), @('-Page', 'cat-clean'), @('-QuickBoost', 'run', '-BoostToken', ('a' * 32)), @('-QuickBoost', 'run', '-BoostToken', ('0' * 32), '-CloseApps', 'Discord,Epic Games Launcher'), @('-QuickBoost', 'undo', '-BoostToken', ('f' * 32))) {
            & $script:Exe allowed @a | Should -Be 'True' -Because "$a"
        }
    }
    It 'and nothing else' {
        foreach ($a in @('-Config', 'C:\x.json'), @('-Preset', 'Avanzado'), @('-NoGui'), @('-Page', 'a b'), @('-Page', '..\x'), @('-Page', "home`n"), @('-QuickBoost', 'other'), @('-BoostToken', 'x'), @('-CloseApps', 'a|b'), @('-page', 'home'), @('home'), @('-Uninstall'), @('-Page')) {
            & $script:Exe allowed @a | Should -Be 'False' -Because "$a"
        }
    }
    It 'keeps each argument whole' {
        & $script:Exe line -CloseApps 'Epic Games Launcher,Steam' | Should -Be '-CloseApps "Epic Games Launcher,Steam"'
    }
}

Describe 'The environment as administrator' {
    BeforeAll {
        # what a program of the user could leave in HKCU\Environment
        $si = [Diagnostics.ProcessStartInfo]::new($script:Exe, 'env'); $si.UseShellExecute = $false; $si.RedirectStandardOutput = $true; $si.StandardOutputEncoding = [Text.Encoding]::Default
        foreach ($x in @('windir', 'C:\evil'), @('ProgramFiles', 'C:\evil'), @('ComSpec', 'C:\evil\cmd.exe'), @('TEMP', 'C:\Windows\System32'), @('LOCALAPPDATA', 'C:\evil'), @('COR_PROFILER', '{x}'), @('PSModulePath', 'C:\evil'), @('MINE', '1')) { $si.EnvironmentVariables[$x[0]] = $x[1] }
        $si.EnvironmentVariables['PATH'] = 'C:\evil;' + $env:PATH
        $q = [Diagnostics.Process]::Start($si); $out = $q.StandardOutput.ReadToEnd(); $q.WaitForExit()
        $script:E = @{}; foreach ($l in $out -split "`r?`n") { if ($l -match '^([^=]+)=(.*)$') { $script:E[$Matches[1]] = $Matches[2] } }
        $script:Me = [Environment]::GetFolderPath('UserProfile')
    }
    It 'does not depend on the variables of the user' {
        $script:E.windir | Should -Be ([Environment]::GetFolderPath('Windows')); $script:E.ProgramFiles | Should -Be ([Environment]::GetFolderPath('ProgramFiles'))
        $script:E.ComSpec | Should -Be (Join-Path ([Environment]::SystemDirectory) 'cmd.exe')
        $script:E.TEMP | Should -Be "$($script:Me)\AppData\Local\Temp"; $script:E.LOCALAPPDATA | Should -Be "$($script:Me)\AppData\Local"
        $script:E.Keys | Should -Not -Contain 'COR_PROFILER'; $script:E.Keys | Should -Not -Contain 'MINE'
        "$($script:E.PSModulePath)$($script:E.PATH)" | Should -Not -Match 'evil'
    }
    It 'keeps what programs need, with winget from its own folder' {
        foreach ($n in 'USERNAME', 'APPDATA', 'ProgramData', 'SystemRoot', 'SystemDrive', 'PATHEXT', 'PROCESSOR_ARCHITECTURE', 'PUBLIC', 'ProgramFiles(x86)') { $script:E[$n] | Should -Not -BeNullOrEmpty -Because $n }
        $script:E.PATH | Should -Match ([regex]::Escape([Environment]::SystemDirectory))
        $script:E.PATH | Should -Not -Match 'AppData'
    }
}

Describe 'Going to Program Files' {
    BeforeEach {
        $script:PF = Join-Path $TestDrive "$([guid]::NewGuid().ToString('N'))\OptiEleven\app"
        $script:From = New-Copy (Join-Path $TestDrive "$([guid]::NewGuid().ToString('N'))\app") 'v2.7.0'
        Mock Protect-OEInstallDir { [void][IO.Directory]::CreateDirectory($Dir) }
        Mock Test-OEUpdatable { [pscustomobject]@{ Ok = $true; Reason = '' } }
        Mock Get-OEFolderProblem { '' }
    }
    It 'copies this version, with the files of the user, and leaves the one that is open' {
        [IO.File]::WriteAllText("$($script:From)\mine.json", 'x')
        Install-OEProtected $script:From $script:PF | Should -Be 'installed'
        foreach ($f in 'OptiEleven.exe', 'native\x.dll', 'version.txt', 'files.txt', 'mine.json') { "$($script:PF)\$f" | Should -Exist; "$($script:From)\$f" | Should -Exist }
        "$($script:PF).next" | Should -Not -Exist
        Should -Invoke Protect-OEInstallDir -Times 1 -Exactly
    }
    It 'replaces an older one and keeps a newer one' {
        [void](New-Copy $script:PF 'v2.6.9'); Install-OEProtected $script:From $script:PF | Should -Be 'installed'
        [IO.File]::ReadAllText("$($script:PF)\OptiEleven.exe") | Should -Be 'v2.7.0'
        [IO.File]::WriteAllText("$($script:PF)\version.txt", 'v2.8.0'); Install-OEProtected $script:From $script:PF | Should -Be 'newer'
    }
    It 'waits for another day when that copy is open' {
        [void](New-Copy $script:PF 'v2.6.9'); $m = New-OEMutex $script:PF 'panel'
        try { Install-OEProtected $script:From $script:PF | Should -Be 'open' } finally { $m.Dispose() }
    }
    It 'never writes outside its folder' {
        [IO.File]::AppendAllText("$($script:From)\files.txt", "..\out.txt`r`n"); [IO.File]::WriteAllText((Join-Path (Split-Path $script:From) 'out.txt'), 'x')
        [void](Install-OEProtected $script:From $script:PF)
        Join-Path (Split-Path $script:PF) 'out.txt' | Should -Not -Exist
    }
    It 'takes the shortcuts to the new copy, and only those of the old one' {
        [void](New-Copy $script:PF 'v2.7.0'); $links = Join-Path $TestDrive ([guid]::NewGuid().ToString('N')); [void][IO.Directory]::CreateDirectory("$links\folder")
        [GP.Link]::Save("$links\folder\Mine.lnk", "$($script:From)\OptiEleven.exe", 'x', 'OptiEleven.Panel'); [GP.Link]::Save("$links\Other.lnk", "$env:SystemRoot\notepad.exe", 'x', $null)
        Move-OELinks $script:From $script:PF $links
        [GP.Link]::Target("$links\folder\Mine.lnk") | Should -Be "$($script:PF)\OptiEleven.exe"
        [GP.Link]::Target("$links\Other.lnk") | Should -Be "$env:SystemRoot\notepad.exe"
    }
}

Describe 'What the panel does when it opens' {
    BeforeEach {
        $script:PF = Join-Path $TestDrive "$([guid]::NewGuid().ToString('N'))\OptiEleven\app"; $script:OEDataDir = Join-Path $TestDrive "$([guid]::NewGuid().ToString('N'))\OptiEleven"
        Mock Test-OEAdmin { $true }; Mock Test-OEOwnDesktop { $true }; Mock Test-OEAlwaysAsk { $false }; Mock Test-OEAsk { $false }; Mock Get-OETask { $null }; Mock Stop-OETray { $true }
        Mock Register-OETask {}; Mock Unregister-OETask {}; Mock Register-OEInstalled {}; Mock Move-OELinks {}; Mock Install-OEProtected { 'installed' }
    }
    It 'installs itself and makes the task once' {
        $a = New-Copy (Join-Path $script:OEDataDir 'app') 'v2.7.0'
        Invoke-OEOnePermission $a | Should -Be $script:PF
        Should -Invoke Register-OETask -Times 1 -Exactly; Should -Invoke Move-OELinks -Times 1 -Exactly
    }
    It 'leaves a zip in another folder alone' {
        $z = New-Copy (Join-Path $TestDrive "$([guid]::NewGuid().ToString('N'))\OptiEleven") 'v2.7.0'
        Invoke-OEOnePermission $z | Should -Be $z
        Should -Invoke Install-OEProtected -Times 0; Should -Invoke Register-OETask -Times 0
    }
    It 'does nothing with the password of another account, or without administrator' {
        $a = New-Copy (Join-Path $script:OEDataDir 'app') 'v2.7.0'
        Mock Test-OEOwnDesktop { $false }; Invoke-OEOnePermission $a | Should -Be $a
        Mock Test-OEOwnDesktop { $true }; Mock Test-OEAdmin { $false }; Invoke-OEOnePermission $a | Should -Be $a
        Should -Invoke Register-OETask -Times 0
    }
    It 'respects who wants to be asked: Windows on "Always notify" or the setting of the panel' {
        $a = New-Copy (Join-Path $script:OEDataDir 'app') 'v2.7.0'
        Mock Test-OEAlwaysAsk { $true }; [void](Invoke-OEOnePermission $a); Should -Invoke Unregister-OETask -Times 1 -Exactly
        Mock Test-OEAlwaysAsk { $false }; Mock Test-OEAsk { $true }; [void](Invoke-OEOnePermission $a)
        Should -Invoke Register-OETask -Times 0
    }
    It 'takes the old copy away from the new one, and keeps the settings' {
        [void](New-Copy $script:PF 'v2.7.0'); $old = New-Copy (Join-Path $script:OEDataDir 'app') 'v2.6.0'
        foreach ($f in 'version.txt', 'Uninstall.exe', 'boost.txt') { [IO.File]::WriteAllText((Join-Path $script:OEDataDir $f), 'x') }
        Invoke-OEOnePermission $script:PF | Should -Be $script:PF
        $old | Should -Not -Exist; Join-Path $script:OEDataDir 'Uninstall.exe' | Should -Not -Exist; Join-Path $script:OEDataDir 'boost.txt' | Should -Exist
    }
}

Describe 'Opened again' {
    BeforeEach { $script:OEPageFile = Join-Path $TestDrive "$([guid]::NewGuid().ToString('N')).txt"; $script:A = Join-Path $TestDrive ([guid]::NewGuid().ToString('N')) }
    It 'opens normally when there is no panel, or when nobody answers' {
        Send-OEPage $script:A 'cleanup' | Should -BeFalse
        $ev = New-OEPageEvent $script:A
        try { Send-OEPage $script:A 'cleanup' 200 | Should -BeFalse; $script:OEPageFile | Should -Not -Exist } finally { $ev.Dispose() }
    }
    It 'gives the page to the open panel' {
        $ev = New-OEPageEvent $script:A
        $ps = [powershell]::Create().AddScript({
            param($Dir, $App, $File)
            foreach ($f in 'Update.ps1', 'Admin.ps1') { . ([scriptblock]::Create(([IO.File]::ReadAllText("$Dir\$f") -replace '(?m)^#Requires.*$', ''))) }
            $script:OEPageFile = $File; Send-OEPage $App 'cleanup' 5000
        }.ToString()).AddArgument((Join-Path $script:Root 'OptiEleven')).AddArgument($script:A).AddArgument($script:OEPageFile)
        try {
            $h = $ps.BeginInvoke(); $ev.WaitOne(5000) | Should -BeTrue
            Receive-OEPage | Should -Be 'cleanup'
            $ps.EndInvoke($h)[0] | Should -BeTrue
        }
        finally { $ps.Dispose(); $ev.Dispose() }
    }
    It 'does not take anything that is not a page' {
        [IO.File]::WriteAllText($script:OEPageFile, '..\x y'); Receive-OEPage | Should -Be ''; $script:OEPageFile | Should -Not -Exist
        Send-OEPage $script:A '..\x' | Should -BeFalse
    }
}

Describe 'With administrator rights' -Skip:(-not $script:Elevated) {
    It 'makes a folder where only administrators write' {
        $d = Join-Path $TestDrive 'pf\OptiEleven'; Protect-OEInstallDir $d; [void][IO.Directory]::CreateDirectory("$d\app"); [IO.File]::WriteAllText("$d\app\x.txt", 'x')
        foreach ($p in $d, "$d\app", "$d\app\x.txt") {
            $acl = Get-Acl -LiteralPath $p
            $acl.GetOwner([Security.Principal.SecurityIdentifier]).Value | Should -BeIn 'S-1-5-32-544', ([Security.Principal.WindowsIdentity]::GetCurrent().User.Value)
            foreach ($r in $acl.GetAccessRules($true, $true, [Security.Principal.SecurityIdentifier])) {
                if ($r.IdentityReference.Value -notin 'S-1-5-18', 'S-1-5-32-544') { ([int]$r.FileSystemRights -band 0x000D0156) | Should -Be 0 -Because "$($r.IdentityReference) in $p" }
            }
        }
        $script:PF = "$d\app"; Get-OEFolderProblem $script:PF | Should -Be ''
    }
    It 'does not trust that folder if a user could write in it' {
        $d = Join-Path $TestDrive 'pf2\OptiEleven'; [void][IO.Directory]::CreateDirectory("$d\app"); & icacls.exe $d /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null
        $script:PF = "$d\app"; Get-OEFolderProblem $script:PF | Should -Not -Be ''
    }
    It 'makes and takes away the task' {
        try {
            Register-OETask $script:PF; $t = Get-OETask; $t | Should -Not -BeNullOrEmpty
            $x = [xml]$t.Xml
            $x.Task.Principals.Principal.RunLevel | Should -Be 'HighestAvailable'; $x.Task.Principals.Principal.LogonType | Should -Be 'InteractiveToken'
            $x.Task.Actions.Exec.Arguments | Should -Be '-FromTask $(Arg0)'; $x.Task.Actions.Exec.Command | Should -Be "$($script:PF)\OptiEleven.exe"; $x.Task.Triggers.ChildNodes.Count | Should -Be 0
            $x.Task.Settings.MultipleInstancesPolicy | Should -Be 'Parallel'; $x.Task.Settings.ExecutionTimeLimit | Should -Be 'PT0S'
            # the user can start it and not change it
            $me = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
            $acl = [Security.AccessControl.RawSecurityDescriptor]::new($t.GetSecurityDescriptor(4)).DiscretionaryAcl   # Windows writes some users with a short name
            @($acl | Where-Object { $_.SecurityIdentifier.Value -eq $me } | ForEach-Object { '{0:x}' -f $_.AccessMask }) | Should -Contain '1200a9'
            @($acl | Where-Object { $_.SecurityIdentifier.Value -notin 'S-1-5-18', 'S-1-5-32-544' -and ($_.AccessMask -band 0xD0116) }) | Should -BeNullOrEmpty
        }
        finally { Unregister-OETask }
        Get-OETask | Should -BeNullOrEmpty
    }
}

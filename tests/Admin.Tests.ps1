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
        foreach ($f in 'OptiEleven.ps1', 'OptiEleven.exe', 'OptiEleven-Admin.exe', 'OptiEleven-Tray.exe', 'native\x.dll') { [IO.File]::WriteAllText("$Dir\$f", $Version) }
        [IO.File]::WriteAllText("$Dir\version.txt", $Version)
        [IO.File]::WriteAllLines("$Dir\files.txt", @('OptiEleven.ps1', 'OptiEleven.exe', 'OptiEleven-Admin.exe', 'OptiEleven-Tray.exe', 'native\x.dll', 'version.txt', 'files.txt'))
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
        if (a[0] == "unasked") { Console.Write(Admin.Unasked(a.Skip(1).ToArray())); return 0; }
        if (a[0] == "line") { Console.Write(Admin.Line(a.Skip(1).ToArray())); return 0; }
        if (a[0] == "starts") {
            dynamic s = Activator.CreateInstance(Type.GetTypeFromProgID("Schedule.Service")); s.Connect();
            Console.Write(Admin.Starts(s.GetFolder(a[1]).GetTask(a[2]))); return 0;
        }
        Admin.CleanEnvironment();
        foreach (System.Collections.DictionaryEntry x in Environment.GetEnvironmentVariables()) Console.WriteLine(x.Key + "=" + x.Value);
        return 0;
    }
}
'@)
    $log = & "$env:windir\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:exe /r:Microsoft.CSharp.dll "/out:$script:Exe" $main (Join-Path $script:Root 'launcher\Admin.cs') 2>&1
    if ($LASTEXITCODE) { throw "csc: $log" }
}

Describe 'What the task lets through' {
    It 'opens a page or a Boost' {
        foreach ($a in @('-Page', 'cleanup'), @('-Page', 'cat-clean'), @('-QuickBoost', 'run', '-BoostToken', ('a' * 32)), @('-QuickBoost', 'run', '-BoostToken', ('0' * 32), '-CloseApps', 'Discord,Epic Games Launcher'), @('-QuickBoost', 'undo', '-BoostToken', ('f' * 32)), @('-QuickBoost', 'clean', '-BoostToken', ('f' * 32), '-CleanIds', 'temp-user,wu'), @('-QuickBoost', 'fps', '-BoostToken', ('f' * 32))) {
            & $script:Exe allowed @a | Should -Be 'True' -Because "$a"
        }
    }
    It 'and nothing else' {
        foreach ($a in @('-Config', 'C:\x.json'), @('-Preset', 'Avanzado'), @('-NoGui'), @('-Page', 'a b'), @('-Page', '..\x'), @('-Page', "home`n"), @('-QuickBoost', 'other'), @('-BoostToken', 'x'), @('-CloseApps', 'a|b'), @('-CleanIds', 'C:\x'), @('-CleanIds', 'a b'), @('-page', 'home'), @('home'), @('-Uninstall'), @('-Page')) {
            & $script:Exe allowed @a | Should -Be 'False' -Because "$a"
        }
    }
    It 'if the task gives no rights Windows asks, except for what nobody clicked' {
        & $script:Exe unasked -QuickBoost memory -BoostToken ('a' * 32) | Should -Be 'True'
        foreach ($a in @('-QuickBoost', 'run'), @('-QuickBoost', 'clean', '-CleanIds', 'memory'), @('-Page', 'memory'), @()) { & $script:Exe unasked @a | Should -Be 'False' -Because "$a" }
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
        $script:E.Keys | Should -Not -Contain 'COR_PROFILER'; $script:E.COR_ENABLE_PROFILING | Should -Be '0'; $script:E.Keys | Should -Not -Contain 'MINE'
        "$($script:E.PSModulePath)$($script:E.PATH)" | Should -Not -Match 'evil'
    }
    It 'keeps what programs need, with winget from its own folder' {
        foreach ($n in 'USERNAME', 'APPDATA', 'ProgramData', 'SystemRoot', 'SystemDrive', 'PATHEXT', 'PROCESSOR_ARCHITECTURE', 'PUBLIC', 'ProgramFiles(x86)') { $script:E[$n] | Should -Not -BeNullOrEmpty -Because $n }
        $script:E.PATH | Should -Match ([regex]::Escape([Environment]::SystemDirectory))
        $script:E.PATH | Should -Not -Match 'AppData'
    }
}

# launcher\admin.c, what the task starts. In a folder of the test, beside a program that is not OptiEleven and only writes what it got
Describe 'OptiEleven-Admin.exe' {
    BeforeAll {
        $d = Join-Path $TestDrive 'a folder'; [void][IO.Directory]::CreateDirectory($d); $script:Native = "$d\OptiEleven-Admin.exe"
        $script:Built = @(& (Join-Path $script:Root 'build\Native.ps1') -Out $script:Native -Version 'v9.8.7' 3>$null)[-1]
        $cs = Join-Path $TestDrive 'got.cs'
        [IO.File]::WriteAllText($cs, 'using System; using System.IO; static class P { static int Main() { using (var w = new StreamWriter(AppDomain.CurrentDomain.BaseDirectory + "got.txt")) { w.WriteLine(Environment.CommandLine); foreach (System.Collections.DictionaryEntry x in Environment.GetEnvironmentVariables()) w.WriteLine(x.Key + "=" + x.Value); } return 42; } }')
        $log = & "$env:windir\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe "/out:$d\OptiEleven.exe" $cs 2>&1; if ($LASTEXITCODE) { throw "csc: $log" }
        if ($script:Built) {
            $si = [Diagnostics.ProcessStartInfo]::new($script:Native, '-FromTask -CloseApps "Epic Games, a^b & c" "x\\" \"z'); $si.UseShellExecute = $false
            # the profiler does not exist: if it got to the .NET program, Windows would only write it down
            foreach ($x in @('COR_ENABLE_PROFILING', '1'), @('COR_PROFILER', '{0F1E2D3C-4B5A-4697-8877-665544332211}'), @('COR_PROFILER_PATH', 'C:\evil\no.dll'), @('SystemRoot', 'C:\evil'), @('windir', 'C:\evil'),
                @('USERPROFILE', 'C:\evil'), @('LOCALAPPDATA', 'C:\evil'), @('TEMP', 'C:\evil'), @('ProgramFiles', 'C:\evil'), @('PATH', 'C:\evil'), @('MINE', '1')) { $si.EnvironmentVariables[$x[0]] = $x[1] }
            $q = [Diagnostics.Process]::Start($si); if (-not $q.WaitForExit(60000)) { $q.Kill(); throw 'it did not end' }
            $script:Code = $q.ExitCode; $script:Got = [IO.File]::ReadAllLines("$d\got.txt")
        }
    }
    BeforeEach { if (-not $script:Built) { Set-ItResult -Skipped -Because 'this PC has no MSVC' } }
    It 'passes on the arguments letter by letter, waits and returns the exit code' {
        $script:Got[0] | Should -BeExactly ('"' + (Join-Path (Split-Path $script:Native) 'OptiEleven.exe') + '" -FromTask -CloseApps "Epic Games, a^b & c" "x\\" \"z'); $script:Code | Should -Be 42
    }
    It 'gives none of the variables it got, and the ones that programs need' {
        ($script:Got | Select-Object -Skip 1) -join "`n" | Should -Not -Match 'evil|COR_PROFILER|COMPLUS|MINE='
        $script:Got | Should -Contain 'COR_ENABLE_PROFILING=0' -Because 'without it .NET looks in HKCU\Software\Microsoft\.NETFramework'
        $v = @{}; foreach ($l in $script:Got | Select-Object -Skip 1) { $k, $x = $l -split '=', 2; $v[$k] = $x }
        $me = [Environment]::GetFolderPath('UserProfile'); $v.USERPROFILE | Should -Be $me; $v.SystemRoot | Should -Be ([Environment]::GetFolderPath('Windows'))
        $v.LOCALAPPDATA | Should -BeLike "$me\*"; $v.TEMP | Should -Be "$($v.LOCALAPPDATA)\Temp"; $v.USERNAME | Should -Be ([Environment]::UserName)
        foreach ($n in 'windir', 'ComSpec', 'ProgramFiles', 'ProgramData', 'APPDATA', 'PATH', 'PATHEXT', 'SystemDrive', 'HOMEPATH') { $v[$n] | Should -Not -BeNullOrEmpty -Because $n }
    }
    It 'says which version it is' { (Get-Item $script:Native).VersionInfo.ProductVersion | Should -Be '9.8.7' }
}

Describe 'Which task is good' {
    It 'only one that starts OptiEleven-Admin.exe with the arguments of the task, and nothing else' {
        $app = New-Copy (Join-Path $TestDrive "$([guid]::NewGuid().ToString('N'))\app") 'v2.9.0'
        $new = { param($Path, $Arguments = '-FromTask $(Arg0)', $Count = 1, $Type = 0)
            $x = [pscustomobject]@{ Type = $Type; Path = $Path; Arguments = $Arguments }; $a = [pscustomobject]@{ Count = $Count; X = $x } | Add-Member -MemberType ScriptMethod -Name Item -Value { param($i) $this.X } -PassThru
            [pscustomobject]@{ Definition = [pscustomobject]@{ Actions = $a } } }
        Test-OETaskAction (& $new "$app\OptiEleven-Admin.exe") $app | Should -BeTrue
        Test-OETaskAction (& $new "$app\OptiEleven.exe") $app | Should -BeFalse   # 2.7 and 2.8
        Test-OETaskAction (& $new "$app\OptiEleven-Admin.exe" '-FromTask $(Arg0) -x') $app | Should -BeFalse
        Test-OETaskAction (& $new "$app\OptiEleven-Admin.exe" '-FromTask $(Arg0)' 2) $app | Should -BeFalse
        Test-OETaskAction (& $new "$app\OptiEleven-Admin.exe" '-FromTask $(Arg0)' 1 5) $app | Should -BeFalse
        Test-OETaskAction $null $app | Should -BeFalse
        [IO.File]::Delete("$app\OptiEleven-Admin.exe"); Test-OETaskAction (& $new "$app\OptiEleven-Admin.exe") $app | Should -BeFalse
        { Register-OETask $app } | Should -Throw   # before it touches Task Scheduler
    }
}

Describe 'Going to Program Files' {
    BeforeEach {
        $script:PF = Join-Path $TestDrive "$([guid]::NewGuid().ToString('N'))\OptiEleven\app"
        $script:From = New-Copy (Join-Path (Split-Path $script:PF) 'in\OptiEleven') 'v2.7.0'
        Mock Protect-OEInstallDir { [void][IO.Directory]::CreateDirectory($Dir) }
        Mock Test-OEUpdatable { [pscustomobject]@{ Ok = $true; Reason = '' } }
        Mock Get-OEFolderProblem { '' }
    }
    It 'puts the release in, and only one that is beside it, where only administrators write' {
        $user = New-Copy (Join-Path $TestDrive "$([guid]::NewGuid().ToString('N'))\app") 'v2.7.0'
        { Install-OEProtected $user $script:PF } | Should -Throw '*is not in*'; $script:PF | Should -Not -Exist
        Install-OEProtected $script:From $script:PF | Should -Be 'installed'
        foreach ($f in 'OptiEleven.exe', 'OptiEleven-Admin.exe', 'native\x.dll', 'version.txt', 'files.txt') { "$($script:PF)\$f" | Should -Exist }
        "$($script:PF).next" | Should -Not -Exist; $script:From | Should -Not -Exist
        Should -Invoke Protect-OEInstallDir -Times 1 -Exactly
    }
    It 'replaces a damaged one, and what an uninstall left there stays as data' {
        [void](New-Copy $script:PF 'v2.6.0'); [IO.File]::WriteAllText("$($script:PF)\mi-perfil.json", 'x'); [IO.File]::Delete("$($script:PF)\version.txt")
        Install-OEProtected $script:From $script:PF | Should -Be 'installed'; Get-Content "$($script:PF)\mi-perfil.json" | Should -Be 'x'; Get-Content "$($script:PF)\version.txt" | Should -Be 'v2.7.0'
        Remove-Item $script:PF -Recurse; [void][IO.Directory]::CreateDirectory($script:PF); [IO.File]::WriteAllText("$($script:PF)\mi-perfil.json", 'x'); $in = New-Copy (Join-Path (Split-Path $script:PF) 'in\OptiEleven') 'v2.7.0'
        Install-OEProtected $in $script:PF | Should -Be 'installed'; "$($script:PF)\OptiEleven.exe" | Should -Exist
        @(Get-ChildItem (Split-Path $script:PF) -Recurse -Filter 'mi-perfil.json').Count | Should -Be 1
    }
    It 'takes a build with no version on a clean PC, and never over a release' {
        [IO.File]::Delete("$($script:From)\version.txt"); Install-OEProtected $script:From $script:PF | Should -Be 'installed'
        [IO.File]::WriteAllText("$($script:PF)\version.txt", 'v2.7.0'); $in = New-Copy (Join-Path (Split-Path $script:PF) 'in\OptiEleven') 'v2.7.0'; [IO.File]::Delete("$in\version.txt")
        Install-OEProtected $in $script:PF | Should -Be 'newer'
    }
    It 'downloads its own version instead of copying the folder of the user' {
        Mock Save-OEUpdate { [void](New-Copy "$($script:PF).next" $Release.Tag) }
        Install-OERelease 'v2.7.0' $script:PF | Should -Be 'installed'; Get-Content "$($script:PF)\version.txt" | Should -Be 'v2.7.0'
        Should -Invoke Save-OEUpdate -Times 1 -Exactly -ParameterFilter { $Release.Url -eq 'https://github.com/bila4l4/OptiEleven/releases/download/v2.7.0/OptiEleven.zip' }
        Install-OERelease 'v2.7.0' $script:PF | Should -Be 'newer'; Install-OERelease 'v2.6.0' $script:PF | Should -Be 'newer'
        Should -Invoke Save-OEUpdate -Times 1 -Exactly
        { Install-OERelease '' $script:PF } | Should -Throw
    }
    It 'replaces an older one, with the files of the user, and keeps a newer one' {
        [void](New-Copy $script:PF 'v2.6.9'); [IO.File]::WriteAllText("$($script:PF)\mi-perfil.json", 'x')
        Install-OEProtected $script:From $script:PF | Should -Be 'installed'
        [IO.File]::ReadAllText("$($script:PF)\OptiEleven.exe") | Should -Be 'v2.7.0'; Get-Content "$($script:PF)\mi-perfil.json" | Should -Be 'x'
        [IO.File]::WriteAllText("$($script:PF)\version.txt", 'v2.8.0'); Install-OEProtected (New-Copy $script:From 'v2.7.0') $script:PF | Should -Be 'newer'
    }
    It 'waits for another day when that copy is open' {
        [void](New-Copy $script:PF 'v2.6.9'); $m = New-OEMutex $script:PF 'panel'
        try { Install-OEProtected $script:From $script:PF | Should -Be 'open' } finally { $m.Dispose() }
    }
    It 'takes the shortcuts to the new copy, and only those of the old one' {
        $script:From = New-Copy (Join-Path $TestDrive "$([guid]::NewGuid().ToString('N'))\app") 'v2.6.0'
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
        Mock Register-OETask {}; Mock Unregister-OETask {}; Mock Register-OEInstalled {}; Mock Move-OELinks {}; Mock Install-OERelease { [void](New-Copy $To $Version); 'installed' }
        Mock Remove-OEWrongTasks {}   # never the real ones of this PC
    }
    It 'installs itself and makes the task once' {
        $a = New-Copy (Join-Path $script:OEDataDir 'app') 'v2.7.0'
        Invoke-OEOnePermission $a | Should -Be $script:PF
        Should -Invoke Install-OERelease -Times 1 -Exactly -ParameterFilter { $Version -eq 'v2.7.0' -and $To -eq $script:PF }
        Should -Invoke Remove-OEWrongTasks -Times 1 -Exactly; Should -Invoke Register-OETask -Times 1 -Exactly; Should -Invoke Move-OELinks -Times 1 -Exactly
    }
    It 'makes no task without OptiEleven-Admin.exe' {
        [void](New-Copy $script:PF 'v2.9.0'); [IO.File]::Delete("$($script:PF)\OptiEleven-Admin.exe")
        [void](Invoke-OEOnePermission $script:PF); Should -Invoke Remove-OEWrongTasks -Times 1 -Exactly; Should -Invoke Register-OETask -Times 0
    }
    It 'leaves a zip in another folder alone' {
        $z = New-Copy (Join-Path $TestDrive "$([guid]::NewGuid().ToString('N'))\OptiEleven") 'v2.7.0'
        Invoke-OEOnePermission $z | Should -Be $z
        Should -Invoke Install-OERelease -Times 0; Should -Invoke Register-OETask -Times 0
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
    It 'leaves the old copy where it is with files of the user in it, or if it is newer' {
        [void](New-Copy $script:PF 'v2.7.0'); $old = New-Copy (Join-Path $script:OEDataDir 'app') 'v2.6.0'
        [void][IO.Directory]::CreateDirectory("$old\tools\x"); foreach ($f in 'mi-perfil.json', 'tools\x\tool.ps1') { [IO.File]::WriteAllText("$old\$f", 'x') }
        [void](Invoke-OEOnePermission $script:PF); "$old\mi-perfil.json" | Should -Exist; "$($script:PF)\tools" | Should -Not -Exist
        Remove-Item "$old\mi-perfil.json", "$old\tools" -Recurse; [IO.File]::WriteAllText("$old\version.txt", 'v2.9.0'); [void](Invoke-OEOnePermission $script:PF); $old | Should -Exist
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
            $script:PF = New-Copy (Join-Path $TestDrive 'task\OptiEleven\app') 'v2.9.0'
            Register-OETask $script:PF
            # one like those of 2.8, which started OptiEleven.exe: it is replaced
            $d = (Get-OETask).Definition; $d.Actions.Item(1).Path = "$($script:PF)\OptiEleven.exe"
            $s = New-Object -ComObject Schedule.Service; $s.Connect(); [void]$s.GetFolder('\OptiEleven').RegisterTaskDefinition((Get-OETaskName), $d, 6, $null, $null, 3)
            Test-OETaskAction (Get-OETask) $script:PF | Should -BeFalse
            Mock Test-OEAlwaysAsk { $false }; Mock Test-OEAsk { $false }; Sync-OETask $script:PF
            $t = Get-OETask; $t | Should -Not -BeNullOrEmpty; Test-OETaskAction $t $script:PF | Should -BeTrue
            & $script:Exe starts '\OptiEleven' (Get-OETaskName) | Should -Be "$($script:PF)\OptiEleven-Admin.exe"
            $x = [xml]$t.Xml
            $x.Task.Principals.Principal.RunLevel | Should -Be 'HighestAvailable'; $x.Task.Principals.Principal.LogonType | Should -Be 'InteractiveToken'
            $x.Task.Actions.Exec.Arguments | Should -Be '-FromTask $(Arg0)'; $x.Task.Actions.Exec.Command | Should -Be "$($script:PF)\OptiEleven-Admin.exe"; $x.Task.Triggers.ChildNodes.Count | Should -Be 0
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

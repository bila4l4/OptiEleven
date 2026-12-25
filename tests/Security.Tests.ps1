# What an elevated OptiEleven must not take from other programs or accounts: where modules come from, the data folder, how links and files
# open, and the events of the single window. Functions are taken from the sources and run on TestDrive; the real permissions, on GitHub.

BeforeDiscovery { $script:Elevated = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator) }
BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $script:Csc = "$env:windir\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
    function Read-Ast([string]$Path) { [Management.Automation.Language.Parser]::ParseInput([IO.File]::ReadAllText($Path, [Text.Encoding]::UTF8), [ref]$null, [ref]$null) }
    function Get-FunctionText($Ast, [string[]]$Names) {
        foreach ($n in $Names) {
            $d = $Ast.Find({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq $n }, $true)
            if (-not $d) { throw "no function $n" }
            $d.Extent.Text
        }
    }
    $script:CoreAst = Read-Ast $CorePath
    . ([scriptblock]::Create((Get-FunctionText $script:CoreAst 'Test-TrustedItem', 'Test-Gone', 'Test-OwnItem', 'Protect-Folder', 'Protect-Data', 'Read-Pref', 'Add-History', 'Get-History', 'Open-Outside') -join "`n"))
    . ([scriptblock]::Create((Get-FunctionText $script:CoreAst 'Start-Panel').Replace('$PSScriptRoot', '$script:PanelDir').Replace('$PSCommandPath', "'x.ps1'")))
    $script:Logged = New-Object Collections.Generic.List[string]
    function Write-Log([string]$Msg, [string]$Level = 'INFO') { $script:Logged.Add("$Level $Msg") }
    function T([string]$Text) { $Text }
}

Describe 'Where modules come from as administrator' {
    BeforeAll {
        $src = Join-Path $TestDrive 'env.cs'; $script:Exe = Join-Path $TestDrive 'env.exe'
        # cleans the environment as OptiEleven.exe does and opens what it is told, like OptiEleven.exe -Uninstall opens Setup.ps1
        [IO.File]::WriteAllText($src, @'
using System; using System.Diagnostics;
static class P { static int Main(string[] a) {
    if (a[0] == "modules") { Console.Write(Admin.Modules(a[1], a[2], a[3])); return 0; }
    if (a[0] == "clean") Admin.CleanEnvironment();
    var p = Process.Start(new ProcessStartInfo(a[1], a[2]) { UseShellExecute = false }); p.WaitForExit(); return p.ExitCode;
} }
'@)
        $log = & $script:Csc /nologo /target:exe "/out:$script:Exe" $src (Join-Path $RepoRoot 'launcher\Admin.cs') 2>&1
        if ($LASTEXITCODE) { throw "csc: $log" }
        # what Windows PowerShell 5.1 does with the list when it starts: (of the process, of the computer, of the user)
        $script:Start = [psobject].Assembly.GetType('System.Management.Automation.ModuleIntrinsics').GetMethods([Reflection.BindingFlags]'Static,NonPublic,Public') | Where-Object { $_.Name -eq 'GetModulePath' -and $_.GetParameters().Count -eq 3 }
        $script:Docs = [Environment]::GetFolderPath('MyDocuments')
        # a module of "another program" with the name of one of Windows
        $script:Fake = Join-Path $TestDrive 'mods'; $m = Join-Path $script:Fake 'Microsoft.PowerShell.Management'; New-Item -ItemType Directory -Path $m -Force | Out-Null
        [IO.File]::WriteAllText("$m\Microsoft.PowerShell.Management.psm1", "function Get-Item { 'FAKE' }; Export-ModuleMember -Function Get-Item")
        [IO.File]::WriteAllText("$m\Microsoft.PowerShell.Management.psd1", "@{ ModuleVersion = '99.0'; RootModule = 'Microsoft.PowerShell.Management.psm1'; FunctionsToExport = 'Get-Item' }")
        $script:Ps = "$PSHOME\powershell.exe"
        function Invoke-WithFake([scriptblock]$Do) { $was = $env:PSModulePath; $env:PSModulePath = "$script:Fake;$was"; try { (& $Do 2>$null) -join "`n" } finally { $env:PSModulePath = $was } }
        function ConvertTo-Enc([string]$x) { [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($x)) }
        $script:Probe = 'Get-Item $env:windir | Out-String; [powershell]::Create().AddScript(''Get-Item $env:windir'').Invoke() | Out-String; "PATHS " + $env:PSModulePath'
    }
    It 'the list never equals the one of the computer, which is when PowerShell puts Documents in front' {
        $a = 'C:\Windows\System32\WindowsPowerShell\v1.0\Modules'; $b = 'C:\Program Files\WindowsPowerShell\Modules'
        foreach ($computer in "$a;$b", "$b;$a", "$b;$a".ToUpper(), 'C:\other') {
            $r = & $script:Exe modules 'C:\Windows' 'C:\Program Files' $computer
            @($r -split ';' | Sort-Object) | Should -Be @($b, $a)
            $script:Start.Invoke($null, [object[]]@([string]$r, [string]$computer, $null)) | Should -Be $r -Because "computer: $computer"
        }
        $script:Start.Invoke($null, [object[]]@([string]"$a;$b", [string]"$a;$b", $null)) | Should -BeLike "$($script:Docs)*"   # the case it avoids
    }
    It 'a PowerShell opened from OptiEleven.exe, and its runspaces, do not load a false module' {
        Invoke-WithFake { & $script:Exe as-is $script:Ps "-NoProfile -OutputFormat Text -EncodedCommand $(ConvertTo-Enc $script:Probe)" } | Should -Match 'FAKE'   # the attack works without it
        $out = Invoke-WithFake { & $script:Exe clean $script:Ps "-NoProfile -OutputFormat Text -EncodedCommand $(ConvertTo-Enc $script:Probe)" }
        $out | Should -Not -Match 'FAKE'
        $out | Should -Match 'PATHS [A-Z]:\\'
        $out | Should -Not -Match ([regex]::Escape($script:Docs))
    }
    It 'nor does the console of a repair, which Windows opens with the list of the user' {
        . ([scriptblock]::Create((Get-FunctionText (Read-Ast (Join-Path $ToolsDir 'repair\tool.ps1')) 'Get-ConsoleScript')))
        $x = (Get-ConsoleScript 'Test' @('Get-Item $env:windir | Out-String', "Write-Output 'RAN'") $false) -replace 'Read-Host \| Out-Null', ''
        ($x -split "`n")[0] | Should -BeLike '$env:PSModulePath = *'
        $out = Invoke-WithFake { & $script:Ps -NoProfile -OutputFormat Text -EncodedCommand (ConvertTo-Enc $x) }
        $out | Should -Match '(?m)^RAN'; $out | Should -Not -Match 'FAKE'
    }
    It 'the panel sets it before any command, also without OptiEleven.exe' {
        $core = [IO.File]::ReadAllText($CorePath, [Text.Encoding]::UTF8)
        $set = [regex]::Match($core, '(?m)^    \$mods = .+\r?\n(    #.*\r?\n)*    \$env:PSModulePath = .+$').Value
        $set | Should -Not -BeNullOrEmpty
        $was = $env:PSModulePath
        try { . ([scriptblock]::Create($set)); $r = $env:PSModulePath } finally { $env:PSModulePath = $was }
        $script:Start.Invoke($null, [object[]]@([string]$r, [string][Environment]::GetEnvironmentVariable('PSModulePath', 'Machine'), $null)) | Should -Be $r
        $core.IndexOf($set) | Should -BeLessThan $core.IndexOf('. $script:UpdateLib;')
    }
}

Describe 'The data folder' {
    BeforeEach {
        $script:Case = Join-Path $TestDrive ([guid]::NewGuid().ToString('N')); $script:Dir = Join-Path $script:Case 'OptiEleven'
        New-Item -ItemType Directory -Path $script:Dir -Force | Out-Null
        $script:RootLink = $null; $script:SecureNote = 'about the other folder'; $script:DataNote = ''
        $script:Line = '{"time":"2026-01-02T03:04:05","source":"tweak","action":"apply","id":"a","text":"","ok":true}'
    }
    Context 'set aside' {
        BeforeEach {
            # what Protect-Folder does with a folder that is not of the administrators, without the owners, which need their rights
            Mock Protect-Folder {
                $script:SetAside = "$Path.untrusted-1"; $script:SecureNote = 'x'
                Rename-Item -LiteralPath $Path -NewName (Split-Path -Leaf $script:SetAside); [void][IO.Directory]::CreateDirectory($Path)
            }
        }
        It 'keeps the preferences, with their date, and the history' {
            Set-Content "$script:Dir\lang.txt" 'fr'; Set-Content "$script:Dir\theme.txt" 'Light'; Set-Content "$script:Dir\pro.txt" 'on'; Set-Content "$script:Dir\warning.ok" '2026-01-02T03:04:05'
            [IO.File]::WriteAllText("$script:Dir\window.txt", 'Normal -8 10 1200 800'); Set-Content "$script:Dir\history.jsonl" $script:Line, $script:Line -Encoding UTF8
            $when = [DateTime]::new(2026, 1, 2, 3, 4, 5, [DateTimeKind]::Utc); [IO.File]::SetLastWriteTimeUtc("$script:Dir\lang.txt", $when)
            Protect-Data $script:Dir
            foreach ($x in @('lang.txt', 'fr'), @('theme.txt', 'Light'), @('pro.txt', 'on'), @('warning.ok', '2026-01-02T03:04:05'), @('window.txt', 'Normal -8 10 1200 800')) { [IO.File]::ReadAllText("$script:Dir\$($x[0])") | Should -BeExactly $x[1] }
            [IO.File]::GetLastWriteTimeUtc("$script:Dir\lang.txt") | Should -Be $when
            @(Get-Content "$script:Dir\history.jsonl") | Should -Be @($script:Line, $script:Line)
            $script:DataNote | Should -Match 'OptiEleven\.untrusted-1'; $script:SecureNote | Should -Be 'about the other folder'
        }
        It 'takes nothing that is not a preference or a line of the history' {
            Set-Content "$script:Dir\lang.txt" '..\..\x'; Set-Content "$script:Dir\window.txt" 'Normal 1 2 3'; Set-Content "$script:Dir\theme.txt" "Dark`nmore"
            Set-Content "$script:Dir\history.jsonl" 'secret of someone', '{"password":"x"}', $script:Line, '[1]', 'null' -Encoding UTF8
            Set-Content "$script:Dir\backup.json" '{}'; Set-Content "$script:Dir\planted.dll" 'x'; New-Item -ItemType Directory "$script:Dir\sub" | Out-Null
            Protect-Data $script:Dir
            @(Get-ChildItem $script:Dir -Recurse | ForEach-Object Name) | Should -Be @('history.jsonl')
            @(Get-Content "$script:Dir\history.jsonl") | Should -Be @($script:Line)
        }
        It 'follows no link, neither in it nor the folder itself' {
            $other = Join-Path $script:Case 'other'; New-Item -ItemType Directory $other | Out-Null; Set-Content "$other\lang.txt" 'fr'
            New-Item -ItemType Junction -Path "$script:Dir\lang.txt" -Value $other | Out-Null
            Protect-Data $script:Dir
            @(Get-ChildItem $script:Dir) | Should -BeNullOrEmpty

            $link = Join-Path $script:Case 'link'; New-Item -ItemType Junction -Path $link -Value $other | Out-Null; $script:RootLink = $link
            Protect-Data $link
            @(Get-ChildItem $link) | Should -BeNullOrEmpty
            (Get-Item $link).LinkType | Should -BeNullOrEmpty
            Get-Content "$other\lang.txt" | Should -Be 'fr'
        }
        It 'the old list of games goes on only if an elevated panel wrote it' {
            foreach ($ok in $true, $false) {
                $d = Join-Path $script:Case "g$ok"; New-Item -ItemType Directory $d | Out-Null
                Set-Content "$d\games.json" '[{"Name":"A","Exe":"C:\\g\\a.exe","Other":"x"},{"Name":"B","Exe":"C:\\g\\b.exe"}]'
                $script:Ok = $ok; Mock Test-TrustedItem { $script:Ok }
                Protect-Data $d
                Test-Path "$d\games.json" | Should -Be $ok
                if ($ok) { $j = Get-Content "$d\games.json" -Raw | ConvertFrom-Json; @($j).Count | Should -Be 2; $j[1].Exe | Should -Be 'C:\g\b.exe'; $j[0].PSObject.Properties.Name | Should -Be 'Name', 'Exe' }
            }
        }
        It 'undo copies of an old version stay where that version looks for them, if they are of the panel' {
            New-Item -ItemType Directory "$script:Dir\secure" | Out-Null; Set-Content "$script:Dir\secure\backup.json" '{}'
            Mock Test-TrustedItem { $true }; Mock Test-OwnItem { $true }
            Protect-Data $script:Dir
            Test-Path "$script:Dir\secure\backup.json" | Should -BeTrue
            Test-Path "$script:Dir\oldsecure.txt" | Should -BeFalse
        }
        It 'and if they are not, they stay out and it is noted where' {
            New-Item -ItemType Directory "$script:Dir\secure" | Out-Null; Set-Content "$script:Dir\secure\backup.json" '{}'
            Mock Test-OwnItem { $false }
            Protect-Data $script:Dir
            Test-Path "$script:Dir\secure" | Should -BeFalse
            Get-Content "$script:Dir\oldsecure.txt" | Should -Be "$script:Dir.untrusted-1\secure"
        }
    }
    It 'one that is already protected is left as it is' {
        Set-Content "$script:Dir\lang.txt" 'fr'; Mock Protect-Folder {}
        Protect-Data $script:Dir
        Get-Content "$script:Dir\lang.txt" | Should -Be 'fr'; $script:DataNote | Should -Be ''
    }
    It 'for real: another owner, and then only administrators write in it' -Skip:(-not $script:Elevated) {
        $acl = Get-Acl $script:Dir; $acl.SetOwner([Security.Principal.SecurityIdentifier]'S-1-5-32-545'); Set-Acl $script:Dir $acl
        Set-Content "$script:Dir\history.jsonl" $script:Line -Encoding UTF8
        Protect-Data $script:Dir
        @(Get-ChildItem $script:Case -Filter 'OptiEleven.untrusted-*').Count | Should -Be 1
        $acl = Get-Acl $script:Dir
        $acl.GetOwner([Security.Principal.SecurityIdentifier]).Value | Should -Be 'S-1-5-32-544'
        $acl.AreAccessRulesProtected | Should -BeTrue
        $users = @($acl.GetAccessRules($true, $true, [Security.Principal.SecurityIdentifier]) | Where-Object { $_.IdentityReference.Value -notin 'S-1-5-32-544', 'S-1-5-18' })
        $users.Count | Should -Be 1; $users[0].IdentityReference.Value | Should -Be 'S-1-5-32-545'
        "$($users[0].FileSystemRights)" | Should -Be 'ReadAndExecute, Synchronize'
        Get-Content "$script:Dir\history.jsonl" | Should -Be $script:Line
        $script:DataNote = ''; Protect-Data $script:Dir   # the next start
        $script:DataNote | Should -Be ''; @(Get-ChildItem $script:Case).Count | Should -Be 2
    }

    Context 'where each panel writes' {
        BeforeAll {
            $if = $script:CoreAst.Find({ param($a) $a -is [Management.Automation.Language.IfStatementAst] -and $a.Extent.Text.StartsWith('if ($PanelJob) { $script:Root = $PanelJob.Root }') }, $true)
            $script:Choose = [scriptblock]::Create($if.Extent.Text)
        }
        BeforeEach {
            $script:Shared = $script:Dir; $script:OwnData = Join-Path $script:Case 'own'; $script:Root = $script:Shared; $script:OldSecureNote = ''
            $PanelJob = $null; $StatusData = $false; $script:Fail = $false
            Mock Protect-Data { if ($script:Fail) { throw 'in use' } }; Mock Test-TrustedItem { $false }
        }
        It 'as administrator, in the folder it has just protected' {
            $script:IsAdmin = $true; . $script:Choose
            $script:Root | Should -Be $script:Shared; Should -Invoke Protect-Data -Times 1 -Exactly
        }
        It 'as administrator when it cannot be protected, in the one of the user' {
            $script:IsAdmin = $true; $script:Fail = $true; . $script:Choose
            $script:Root | Should -Be $script:OwnData; $script:DataNote | Should -Match 'in use'
        }
        It 'without those rights, in the one of the user' {
            $script:IsAdmin = $false; . $script:Choose
            $script:Root | Should -Be $script:OwnData; Should -Invoke Protect-Data -Times 0 -Exactly
        }
        It 'a job, where its panel says; the check in the background moves nothing' {
            $script:IsAdmin = $true; $PanelJob = @{ Root = 'C:\of the panel' }; . $script:Choose; $script:Root | Should -Be 'C:\of the panel'
            $PanelJob = $null; $StatusData = $true; . $script:Choose; Should -Invoke Protect-Data -Times 0 -Exactly
        }
        It 'undo keeps refusing while the old copies nobody can trust are there' {
            New-Item -ItemType Directory (Join-Path $script:Case 'aside') | Out-Null; Set-Content (Join-Path $script:Case 'aside\backup.json') '{}'
            [IO.File]::WriteAllText("$script:Dir\oldsecure.txt", (Join-Path $script:Case 'aside'))
            Mock Test-TrustedItem { $true }; $script:IsAdmin = $true; . $script:Choose
            $script:OldSecureNote | Should -BeLike 'La carpeta segura antigua no es de fiar*aside).'
            Remove-Item (Join-Path $script:Case 'aside') -Recurse; $script:OldSecureNote = ''; . $script:Choose; $script:OldSecureNote | Should -Be ''
        }
        It 'a preference is the one written last, and a linked folder does not count' {
            New-Item -ItemType Directory $script:OwnData | Out-Null
            Read-Pref 'lang.txt' | Should -Be ''
            Set-Content "$script:Shared\lang.txt" 'es'; Read-Pref 'lang.txt' | Should -Be 'es'
            Set-Content "$script:OwnData\lang.txt" 'fr'; [IO.File]::SetLastWriteTimeUtc("$script:Shared\lang.txt", [DateTime]::UtcNow.AddMinutes(-5)); Read-Pref 'lang.txt' | Should -Be 'fr'
            [IO.File]::SetLastWriteTimeUtc("$script:OwnData\lang.txt", [DateTime]::UtcNow.AddMinutes(-9)); Read-Pref 'lang.txt' | Should -Be 'es'
            $script:RootLink = $script:Shared; Read-Pref 'lang.txt' | Should -Be 'fr'
        }
        It 'the history shows what was done with administrator rights and without them' {
            New-Item -ItemType Directory $script:OwnData | Out-Null
            $script:HistoryFile = "$script:OwnData\history.jsonl"; $script:HistoryMore = @("$script:Shared\history.jsonl")
            Set-Content "$script:Shared\history.jsonl" $script:Line -Encoding UTF8
            Add-History 'startup' 'toggle' 'x'
            @(Get-History | ForEach-Object source) | Should -Be 'startup', 'tweak'
        }
        It 'the programs beside it read the same preference (Words.cs)' {
            New-Item -ItemType Directory $script:OwnData | Out-Null
            $dll = Join-Path $script:Case 'words.dll'; $cs = Join-Path $script:Case 'w.cs'
            [IO.File]::WriteAllText($cs, 'public static class W { public static string Pref(string a, string b, string n) { Words.Dirs = new[] { a, b }; return Words.Pref(n); } }')
            $log = & $script:Csc /nologo /target:library "/out:$dll" (Join-Path $RepoRoot 'launcher\Words.cs') $cs 2>&1; if ($LASTEXITCODE) { throw "csc: $log" }
            $w = [Reflection.Assembly]::Load([IO.File]::ReadAllBytes($dll)).GetType('W')
            $w::Pref($script:Shared, $script:OwnData, 'lang.txt') | Should -Be ''
            Set-Content "$script:Shared\lang.txt" 'es'; Set-Content "$script:OwnData\lang.txt" 'fr'
            [IO.File]::SetLastWriteTimeUtc("$script:Shared\lang.txt", [DateTime]::UtcNow.AddMinutes(-5)); $w::Pref($script:Shared, $script:OwnData, 'lang.txt') | Should -Be 'fr'
            [IO.File]::SetLastWriteTimeUtc("$script:OwnData\lang.txt", [DateTime]::UtcNow.AddMinutes(-9)); $w::Pref($script:Shared, $script:OwnData, 'lang.txt') | Should -Be 'es'
        }
    }
}

Describe 'Opening links and files' {
    BeforeEach { $script:Logged.Clear(); Mock Start-Process {} }
    It 'goes through the Explorer of Windows, by its full path' {
        Mock Get-Process { [pscustomobject]@{ SessionId = 7 } }
        $exe = Join-Path ([Environment]::GetFolderPath('Windows')) 'explorer.exe'
        Open-Outside 'https://optieleven.app/?a=1&b=2'
        Should -Invoke Start-Process -Times 1 -Exactly -ParameterFilter { $FilePath -eq $exe -and "$ArgumentList" -eq '"https://optieleven.app/?a=1&b=2"' }
        Open-Outside 'C:\My games\a, b.exe' -Select
        Should -Invoke Start-Process -Times 1 -Exactly -ParameterFilter { $FilePath -eq $exe -and "$ArgumentList" -eq '/select,"C:\My games\a, b.exe"' }
    }
    It 'opens nothing without a desktop, nor anything that would end the quotes' {
        Mock Get-Process { if ($Id) { [pscustomobject]@{ SessionId = 7 } } }
        Open-Outside 'ms-settings:display'
        "$($script:Logged)" | Should -Match '^WARN .*ms-settings:display'
        { Open-Outside 'x" /root,"y' } | Should -Throw 'Refused*'; { Open-Outside '' } | Should -Throw 'Refused*'
        Should -Invoke Start-Process -Times 0 -Exactly
    }
    It 'no other place opens a link, a page of Settings or a file directly' {
        # every program that the scripts open by themselves. A new one: is it of Windows or of OptiEleven, and by its path? If not, Open-Outside
        $known = '$exe', '$ps', '$ps64', '$Exe', '$setup', '$setup.FullName', '@p', 'powershell.exe', 'perfmon.exe', "(Join-Path `$env:windir 'explorer.exe')", "(Join-Path ([Environment]::GetFolderPath('Windows')) 'explorer.exe')"
        $bad = foreach ($f in Get-ChildItem $AppDir -Recurse -Filter *.ps1) {
            foreach ($c in (Read-Ast $f.FullName).FindAll({ param($a) $a -is [Management.Automation.Language.CommandAst] }, $true)) {
                $name = $c.GetCommandName(); $where = "$($f.Name):$($c.Extent.StartLineNumber) $($c.Extent.Text)"
                if ($name -in 'Invoke-Item', 'ii', 'start', 'saps', 'explorer', 'explorer.exe') { $where; continue }
                if ($name -ne 'Start-Process') { continue }
                $e = @($c.CommandElements); $i = 1
                if ("$($e[1].Extent.Text)" -eq '-FilePath') { $i = 2 }
                if ($known -cnotcontains $e[$i].Extent.Text) { $where }
            }
        }
        $bad | Should -BeNullOrEmpty
    }
    It 'a panel that only shows things opens again without asking for permission' {
        $script:PanelDir = Join-Path $TestDrive 'panel'; New-Item -ItemType Directory $script:PanelDir -Force | Out-Null; Set-Content (Join-Path $script:PanelDir 'OptiEleven.exe') 'x'
        $script:UpdateReady = $false
        $script:IsAdmin = $false; Start-Panel 'home'
        Should -Invoke Start-Process -Times 1 -Exactly -ParameterFilter { "$ArgumentList" -eq '-Asked -Page home' }
        Start-Panel 'home' -Admin; $script:IsAdmin = $true; Start-Panel 'home'
        Should -Invoke Start-Process -Times 2 -Exactly -ParameterFilter { "$ArgumentList" -eq '-Page home' }
    }
}

Describe 'The single window when something else is in its place' {
    BeforeAll {
        $script:Dll = Join-Path $TestDrive 'one.dll'
        $log = & $script:Csc /nologo /target:library "/out:$script:Dll" (Join-Path $RepoRoot 'launcher\One.cs') 2>&1; if ($LASTEXITCODE) { throw "csc: $log" }
        $script:Open = { $p = [Reflection.Assembly]::Load([IO.File]::ReadAllBytes($script:Dll)).GetType('OptiEleven.Panel'); $p::Names = $script:Names; $p::Dir = $script:NoteDir; $p::Owners.Add([Security.Principal.WindowsIdentity]::GetCurrent().User.Value); $p }
    }
    BeforeEach { $script:Names = "Local\OE-test-$([guid]::NewGuid().ToString('N'))-"; $script:NoteDir = Join-Path $TestDrive ([guid]::NewGuid().ToString('N')) }
    It 'opens if another program has something that is not an event with its name' {
        $m = New-Object Threading.Mutex $false, "$($script:Names)window"; $a = & $script:Open
        try { $a::Enter('home', $true) | Should -BeTrue; $a::Show('disk', $true) | Should -BeFalse } finally { $a::Leave(); $m.Dispose() }
    }
    It 'opens if the event is there and nobody answers it' {
        $a = & $script:Open; $b = & $script:Open; $b::Owners.Clear()
        try { [void]$a::Enter('home', $true); $b::Enter('disk', $true) | Should -BeTrue } finally { $a::Leave(); $b::Leave() }
    }
    It 'reads what it was asked only once: an old "exit" closes nothing' {
        $a = & $script:Open; $b = & $script:Open
        try {
            [void]$a::Enter('home', $true); [void]$b::Show('exit', $true); $a::Asked() | Should -Be 'exit'
            @(Get-ChildItem $script:NoteDir) | Should -BeNullOrEmpty
            $b::Dir = Join-Path $script:Dll 'not a folder'; [void]$b::Show('disk', $true); $a::Asked() | Should -BeExactly ''   # it can't leave the note
        }
        finally { $a::Leave() }
    }
}

Describe 'The properties of the programs' {
    It 'OptiEleven.exe and OptiEleven-Tray.exe say version, company, product, copyright and description' {
        $build = Read-Ast (Join-Path $RepoRoot 'build\Build.ps1')
        . ([scriptblock]::Create((Get-FunctionText $build 'New-VersionInfo')))
        $info = New-VersionInfo $TestDrive '2.9.0' 'Copyright (c) 2026 bila4l4'
        foreach ($s in 'Launcher.cs', 'Tray.cs') {
            # only the properties of the real source, in an empty program
            $cs = Join-Path $TestDrive "p-$s"; $exe = Join-Path $TestDrive "p-$s.exe"
            $attr = @([regex]::Matches([IO.File]::ReadAllText((Join-Path $RepoRoot "launcher\$s")), '(?m)^\[assembly: .+\]') | ForEach-Object Value)
            [IO.File]::WriteAllText($cs, ($attr -join "`n") + ' static class P { static void Main() { } }')
            $log = & $script:Csc /nologo "/out:$exe" $cs $info 2>&1; if ($LASTEXITCODE) { throw "csc: $log" }
            $v = (Get-Item $exe).VersionInfo
            $v.FileVersion | Should -Be '2.9.0'; $v.ProductVersion | Should -Be '2.9.0'; $v.CompanyName | Should -Be 'OptiEleven'; $v.ProductName | Should -Be 'OptiEleven'
            $v.LegalCopyright | Should -Be 'Copyright (c) 2026 bila4l4'; $v.FileDescription | Should -Not -BeNullOrEmpty; $v.Comments | Should -Not -BeNullOrEmpty
        }
        $text = [IO.File]::ReadAllText((Join-Path $RepoRoot 'build\Build.ps1'))
        foreach ($x in 'OptiEleven.exe', 'OptiEleven-Tray.exe') { [regex]::Match($text, "(?s)Invoke-Csc \(@\('/target:winexe', `"/out:\$\(Join-Path \`$app '$([regex]::Escape($x))'\).+?\r?\n\r?\n").Value | Should -Match '\+ \$info\)' }
    }
}

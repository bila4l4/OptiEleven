#Requires -Version 5.1
<#
  Installs, updates and takes out the real 3.0, also from public versions of before. It changes Program Files, tasks, shortcuts and the registry, so it
  only runs on a machine of GitHub that is thrown away after. OE_PACKAGE is the folder that build\Build3.ps1 -Local made, and OE_BEFORE the same of the tag v3.1.0.
#>
BeforeAll {
    if ($env:GITHUB_ACTIONS -ne 'true') { throw 'only on a machine of GitHub' }
    $package = $env:OE_PACKAGE
    $setup = Join-Path $package 'OptiEleven-Setup.exe'
    $root = Split-Path $PSScriptRoot -Parent
    $app = Join-Path $env:ProgramFiles 'OptiEleven\app'
    $data = Join-Path $env:LOCALAPPDATA 'OptiEleven'
    $menu = Join-Path ([Environment]::GetFolderPath('Programs')) 'OptiEleven.lnk'
    $startup = Join-Path ([Environment]::GetFolderPath('Startup')) 'OptiEleven Boost.lnk'
    $entry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\OptiEleven'
    $shelf = 'C:\OptiEleven-releases'
    Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes

    function Wait-For([scriptblock]$What, [int]$Seconds, [string]$Says) {
        $end = (Get-Date).AddSeconds($Seconds)
        while ((Get-Date) -lt $end) { if (& $What) { return }; Start-Sleep -Milliseconds 300 }
        Show-All
        throw "not in $Seconds s: $Says"
    }
    # what there is, when something does not go as it should
    function Show-All {
        Write-Host '--- programs'; Get-Ours | ForEach-Object { Write-Host "$($_.Id) $($_.Path) $($_.MainWindowTitle)" }
        Write-Host '--- folders'; Get-ChildItem (Split-Path $app) -Force -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "$($_.Name) $(Get-Version $_.FullName)" }
        Write-Host '--- marks'; Get-ChildItem $app -Force -Filter '.update*' -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "$($_.Name): $(Get-Content -LiteralPath $_.FullName -Raw)" }
        Write-Host '--- tasks'; Get-ScheduledTask -TaskPath '\OptiEleven\*' -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "$($_.TaskName) $($_.State) $((Get-ScheduledTaskInfo -InputObject $_).LastTaskResult)" }
        Write-Host '--- data'; Get-ChildItem $data -ErrorAction SilentlyContinue | ForEach-Object { Write-Host $_.Name }
        foreach ($log in 'update.log', 'update.json') { Get-Content (Join-Path $data $log) -Tail 20 -ErrorAction SilentlyContinue | ForEach-Object { Write-Host $_ } }
    }
    function Get-Ours { Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith((Split-Path $app), 'OrdinalIgnoreCase') } }
    function Stop-Ours { Wait-For { Get-Ours | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 1; -not (Get-Ours) } 20 'nothing of the app running' }
    function Get-Version([string]$Folder) { $f = Join-Path $Folder 'version.txt'; if (Test-Path -LiteralPath $f) { [IO.File]::ReadAllText($f).Trim() } }
    # not the hidden one, of a new version that is being tried in its own folder
    function Get-Window { Get-Ours | Where-Object { $_.Path -eq (Join-Path $app 'OptiEleven.exe') -and $_.MainWindowTitle -eq 'OptiEleven' } | Select-Object -First 1 }
    function Invoke-Setup([string]$Program, [string[]]$Words) {
        # not -Wait: it also waits for what the program leaves open
        $p = Start-Process -FilePath $Program -ArgumentList $Words -PassThru; [void]$p.Handle
        if (-not $p.WaitForExit(300000)) { Show-All; throw "$Program does not end" }
        $p.ExitCode
    }
    function Get-Tasks { @(Get-ScheduledTask -TaskPath '\OptiEleven\*' -ErrorAction SilentlyContinue) }

    # another version with the same programs, or with one that does not open
    function New-Release([string]$Version, [switch]$Broken) {
        $folder = Join-Path $env:RUNNER_TEMP "made\$Version$(if ($Broken) { '-broken' })"
        $from = Join-Path $folder 'files'
        New-Item -ItemType Directory -Path $folder -Force | Out-Null
        Copy-Item -LiteralPath (Join-Path $package 'OptiEleven') -Destination $from -Recurse
        # with one byte more it is not signed by Microsoft, like the others are not by anybody
        if ($Broken) { [IO.File]::WriteAllBytes((Join-Path $from 'OptiEleven.exe'), [byte[]]([IO.File]::ReadAllBytes("$env:SystemRoot\System32\whoami.exe") + 0)) }
        & (Join-Path $root 'build\Build3.ps1') -Version $Version -From $from -Dist $folder | Out-Null
        $folder
    }
    function Publish-Release([string]$Folder, [string]$Version) {
        New-Item -ItemType Directory -Path $shelf -Force | Out-Null
        Copy-Item -Path (Join-Path $Folder 'OptiEleven.zip'), (Join-Path $Folder 'SHA256SUMS.txt') -Destination $shelf -Force
        [IO.File]::WriteAllText((Join-Path $shelf 'latest.txt'), $Version)
        # it has not looked today
        Remove-Item -LiteralPath (Join-Path $data 'update.json') -ErrorAction SilentlyContinue
    }
    function Install-Old([string]$Version = 'v2.9.0') {
        $from = "https://github.com/bila4l4/OptiEleven/releases/download/$Version"
        # the first installer is of 2.6. Before, the command of the page left the files of the zip in the same folder
        if ([version]$Version.Substring(1) -ge [version]'2.6.0') {
            $old = Join-Path $env:RUNNER_TEMP "Setup-$Version.exe"
            if (-not (Test-Path $old)) { Invoke-WebRequest "$from/OptiEleven-Setup.exe" -OutFile $old -UseBasicParsing }
            Invoke-Setup $old '-Quiet' | Should -Be 0
        }
        else {
            $old = Join-Path $env:RUNNER_TEMP "$Version.zip"
            Invoke-WebRequest "$from/OptiEleven.zip" -OutFile $old -UseBasicParsing
            Expand-Archive -LiteralPath $old -DestinationPath "$old.files"
            $files = Split-Path (Get-ChildItem "$old.files" -Recurse -Filter Update.ps1 | Select-Object -First 1).FullName
            New-Item -ItemType Directory -Path (Split-Path $app) -Force | Out-Null
            Copy-Item -LiteralPath $files -Destination $app -Recurse
        }
        Get-Version $app | Should -Be $Version
        Stop-Ours
    }
    # what the panel of 2.9 does when it finds a version, with its own code
    function Update-FromOld([string]$Folder, [string]$Version) {
        $script = @"
. '$app\Update.ps1'
function Invoke-OEDownload([string]`$Url, [string]`$OutFile, [int]`$TimeoutSec) { Copy-Item -LiteralPath (Join-Path '$Folder' (Split-Path -Leaf `$Url)) -Destination `$OutFile }
[void](Save-OEUpdate (Get-OEReleaseInfo '$Version') '$app')
Start-OEHelper swap '$app' home
"@
        $file = Join-Path $env:RUNNER_TEMP 'from-old.ps1'
        [IO.File]::WriteAllText($file, $script, (New-Object Text.UTF8Encoding $true))
        $said = & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $file 2>&1 | Out-String
        if ($LASTEXITCODE -ne 0) { throw $said }
    }
}

Describe 'Install' {
    It 'puts everything in its place' {
        Invoke-Setup $setup '-Quiet' | Should -Be 0
        Get-Version $app | Should -Be 'v3.2.0'
        foreach ($name in 'OptiEleven.exe', 'OptiEleven-Admin.exe', 'OptiEleven-Tray.exe', 'OptiEleven-Console.exe', 'OptiEleven-Apps.exe', 'Microsoft.ui.xaml.dll') { Join-Path $app $name | Should -Exist }
        (Get-ItemProperty $entry).DisplayVersion | Should -Be '3.2.0'
        $menu | Should -Exist
        $startup | Should -Exist
        @(Get-Tasks).Count | Should -Be 1
    }
    It 'leaves the folder to administrators only' {
        $who = (Get-Acl -LiteralPath $app).Access | Where-Object { $_.AccessControlType -eq 'Allow' -and $_.FileSystemRights -match 'Write|Modify|FullControl' } | ForEach-Object { $_.IdentityReference.Translate([Security.Principal.SecurityIdentifier]).Value } | Sort-Object -Unique
        $who | Where-Object { $_ -notin 'S-1-5-18', 'S-1-5-32-544', 'S-1-3-0', 'S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464' } | Should -BeNullOrEmpty
    }
    It 'does it again over itself, also when it is open' {
        Start-Process (Join-Path $app 'OptiEleven.exe')
        Wait-For { Get-Window } 30 'the window'
        Invoke-Setup $setup '-Quiet' | Should -Be 0
        Get-Version $app | Should -Be 'v3.2.0'
        Get-ChildItem (Split-Path $app) -Force | ForEach-Object Name | Should -Be 'app'
    }
    It 'is opened by the one-line command of the page, which downloads nothing then' {
        Stop-Ours
        $said = & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot '..\run.ps1') 6>&1 | Out-String
        Wait-For { Get-Window } 30 'the window'
        $said | Should -Match 'Opening OptiEleven'
        $said | Should -Not -Match 'Downloading'
        Stop-Ours
    }
}

Describe 'Update by itself' {
    It 'comes behind and goes in when the window closes' {
        Publish-Release (New-Release 'v3.2.1') 'v3.2.1'
        Start-Process (Join-Path $app 'OptiEleven.exe')
        Wait-For { Get-Window } 30 'the window'
        # the administrator program came by its task, without a question. The window closes in the middle of the work
        Wait-For { Get-ChildItem (Split-Path $app) -Force | Where-Object Name -ne 'app' } 60 'the new version beside the app'
        Get-Version $app | Should -Be 'v3.2.0'
        $closed = Get-Window
        $closed.CloseMainWindow() | Should -BeTrue
        $closed.WaitForExit(20000) | Should -BeTrue
        Wait-For { (Get-Version $app) -eq 'v3.2.1' } 90 'the new version in its place'
        Wait-For { -not (Test-Path "$app.prev") } 60 'the one of before goes away'
        Get-Window | Should -BeNullOrEmpty
    }
    It 'opens again when the person presses the button' {
        Publish-Release (New-Release 'v3.2.2') 'v3.2.2'
        Start-Process (Join-Path $app 'OptiEleven.exe')
        Wait-For { Get-Window } 30 'the window'
        $first = (Get-Window).Id
        $script:button = $null
        Wait-For {
            $w = Get-Window
            if ($w) {
                $e = [Windows.Automation.AutomationElement]::FromHandle($w.MainWindowHandle)
                $script:button = $e.FindFirst('Descendants', (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::AutomationIdProperty), 'home-news'))
            }
            $script:button
        } 120 'the notice in the first page'
        $script:button.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
        Wait-For { $w = Get-Window; $w -and $w.Id -ne $first } 90 'the window of the new version'
        Get-Version $app | Should -Be 'v3.2.2'
        # with what it is installed, Settings > Apps too
        Wait-For { (Get-ItemProperty $entry).DisplayVersion -eq '3.2.2' } 30 'the entry of Settings'
        Stop-Ours
    }
    It 'stays with the one it has when the new one does not open' {
        Publish-Release (New-Release 'v3.2.3' -Broken) 'v3.2.3'
        Start-Process (Join-Path $app 'OptiEleven.exe')
        Wait-For { Get-Window } 30 'the window'
        Wait-For { Test-Path (Join-Path $app '.update-skip') } 150 'the mark of the version that does not open'
        Test-Path "$app.next" | Should -BeFalse
        [void](Get-Window).CloseMainWindow()
        Start-Sleep 5
        Get-Version $app | Should -Be 'v3.2.2'
        Stop-Ours
    }
    It 'does not go back with an older installer' {
        Invoke-Setup $setup '-Quiet' | Should -Be 5
        Get-Version $app | Should -Be 'v3.2.2'
    }
}

# the list goes at the end of the file: rs\core\src\programs\carry.rs
Describe 'The installer for another PC' {
    BeforeAll {
        function New-Carrier([string]$Name, [string[]]$Ids) {
            $list = [Text.Encoding]::UTF8.GetBytes($Ids -join "`n")
            $file = Join-Path $env:RUNNER_TEMP $Name
            $all = [IO.File]::ReadAllBytes((Join-Path $app 'OptiEleven-Apps.exe')) + $list + [BitConverter]::GetBytes([uint32]$list.Length) + [Text.Encoding]::ASCII.GetBytes('OPTIELEVEN-APPS3')
            [IO.File]::WriteAllBytes($file, $all)
            $file
        }
    }
    It 'installs its programs, and says so again when they are there' {
        $file = New-Carrier 'one.exe' 'SumatraPDF.SumatraPDF'
        foreach ($time in 1, 2) {
            $p = Start-Process $file '-Quiet' -PassThru; [void]$p.Handle
            $p.WaitForExit(600000) | Should -BeTrue
            $p.ExitCode | Should -Be 0
        }
        $keys = 'HKLM:', 'HKCU:' | ForEach-Object { "$_\Software\Microsoft\Windows\CurrentVersion\Uninstall\*" }
        @(Get-ItemProperty $keys -ErrorAction SilentlyContinue | Where-Object { "$($_.PSObject.Properties['DisplayName'].Value)" -like '*Sumatra*' }).Count | Should -BeGreaterThan 0
    }
    It 'says in its window how it goes and how it went' {
        Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing, System.Windows.Forms
        $pictures = Join-Path $env:RUNNER_TEMP 'pictures'; [void](New-Item -ItemType Directory -Force $pictures)
        function Save-Picture([string]$Name) {
            $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $picture = New-Object Drawing.Bitmap $b.Width, $b.Height
            $g = [Drawing.Graphics]::FromImage($picture); $g.CopyFromScreen(0, 0, 0, 0, $picture.Size); $g.Dispose()
            $picture.Save((Join-Path $pictures "$Name.png")); $picture.Dispose()
        }
        $p = Start-Process (New-Carrier 'window.exe' 'SumatraPDF.SumatraPDF', 'voidtools.Everything') -PassThru; [void]$p.Handle
        $clock = [Diagnostics.Stopwatch]::StartNew(); $texts = @(); $going = $false
        do {
            Start-Sleep -Milliseconds 500; $p.Refresh()
            if ($p.HasExited) { throw "it closed by itself with $($p.ExitCode)" }
            # an empty IntPtr counts as true in PowerShell
            if ($p.MainWindowHandle -eq [IntPtr]::Zero) { continue }
            $root = [Windows.Automation.AutomationElement]::FromHandle($p.MainWindowHandle)
            $texts = @($root.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name })
            if (-not $going -and $texts -contains 'Installing your programs') { Start-Sleep 1; Save-Picture 'apps-going'; $going = $true }
        } until ($texts -contains 'Done' -or $texts -contains 'Some programs were not installed' -or $clock.Elapsed.TotalMinutes -gt 8)
        Save-Picture 'apps-ended'
        $going | Should -BeTrue
        $texts | Should -Contain 'Done' -Because "it says: $($texts -join ' | ')"
        [void]$p.CloseMainWindow()
        $p.WaitForExit(20000) | Should -BeTrue
        $p.ExitCode | Should -Be 0
    }
    It 'does nothing with a program that is not of OptiEleven' {
        $p = Start-Process (New-Carrier 'other.exe' 'Evil.Program', '--override') '-Quiet' -PassThru; [void]$p.Handle
        $p.WaitForExit(60000) | Should -BeTrue
        $p.ExitCode | Should -Be 255
    }
}

Describe 'Take it out' {
    It 'leaves nothing of the app' {
        Start-Process (Join-Path $app 'OptiEleven.exe')
        Wait-For { Get-Window } 30 'the window'
        $quiet = (Get-ItemProperty $entry).QuietUninstallString
        $quiet | Should -Be "`"$app\OptiEleven.exe`" -Uninstall -Quiet"
        Start-Process (Join-Path $app 'OptiEleven.exe') '-Uninstall -Quiet' -Wait
        Wait-For { -not (Test-Path $entry) } 120 'the entry of Settings goes away'
        $app | Should -Not -Exist
        $menu | Should -Not -Exist
        $startup | Should -Not -Exist
        Get-Tasks | Should -BeNullOrEmpty
        Wait-For { -not (Test-Path $data) } 20 'the preferences go away'
    }
    It 'says that all is well when there is nothing' { Invoke-Setup $setup '-Uninstall', '-Quiet' | Should -Be 0 }
}

# the public one before this, made again to look for versions in a folder: its own updater brings this one
Describe 'From 3.1.0' {
    It 'comes behind, goes in when the window closes, and opens' {
        Invoke-Setup (Join-Path $env:OE_BEFORE 'OptiEleven-Setup.exe') '-Quiet' | Should -Be 0
        Get-Version $app | Should -Be 'v3.1.0'
        Publish-Release $package 'v3.2.0'
        Start-Process (Join-Path $app 'OptiEleven.exe')
        Wait-For { Get-Window } 30 'the window of 3.1.0'
        Wait-For { Get-ChildItem (Split-Path $app) -Force | Where-Object Name -ne 'app' } 60 'the new version beside the app'
        $closed = Get-Window
        $closed.CloseMainWindow() | Should -BeTrue
        $closed.WaitForExit(20000) | Should -BeTrue
        Wait-For { (Get-Version $app) -eq 'v3.2.0' } 90 'the new version in its place'
        Wait-For { -not (Test-Path "$app.prev") } 60 '3.1.0 goes away'
        Test-Path (Join-Path $app '.update-skip') | Should -BeFalse
        Start-Process (Join-Path $app 'OptiEleven.exe')
        Wait-For { Get-Window } 30 'the window of the new version'
        Stop-Ours
        Invoke-Setup $setup '-Uninstall', '-Quiet' | Should -Be 0
        $app | Should -Not -Exist
        Remove-Item $shelf -Recurse -Force -ErrorAction SilentlyContinue
    }
}

Describe 'From 2.9.0' {
    BeforeAll { Install-Old }
    It 'comes back to 2.9.0 when 3.0 does not open' {
        Update-FromOld (New-Release 'v3.2.0' -Broken) 'v3.2.0'
        Wait-For { (Test-Path (Join-Path $app '.update-skip')) -and (Get-Version $app) -eq 'v2.9.0' } 120 '2.9.0 again'
        # it opens by itself. An open one would also keep its folder in the next test
        Wait-For { Get-Window } 60 'the window of 2.9.0'
        Stop-Ours
        Remove-Item -LiteralPath (Join-Path $app '.update-skip'), (Join-Path $app '.update-helper') -Force -ErrorAction SilentlyContinue
    }
    It 'goes to 3.2.0 and opens it' {
        Remove-Item $shelf -Recurse -Force -ErrorAction SilentlyContinue
        Update-FromOld $package 'v3.2.0'
        Wait-For { (Get-Version $app) -eq 'v3.2.0' -and -not (Test-Path (Join-Path $app '.update-trial')) } 120 '3.2.0, tried'
        Wait-For { Get-Window } 60 'its window'
        Wait-For { -not (Test-Path "$app.prev") } 30 '2.9.0 goes away'
        # nothing of 2.9 stays behind
        Join-Path $app 'Update.ps1' | Should -Not -Exist
        Wait-For { (Get-ItemProperty $entry).DisplayVersion -eq '3.2.0' } 30 'the entry of Settings'
        (Get-ItemProperty $entry).QuietUninstallString | Should -Match 'OptiEleven\.exe" -Uninstall -Quiet$'
        $tasks = @(Get-Tasks)
        $tasks.Count | Should -Be 1
        $tasks[0].Actions[0].Execute.Trim('"') | Should -Be (Join-Path $app 'OptiEleven-Admin.exe')
        $menu | Should -Exist
        Stop-Ours
    }
    It 'is taken out by the installer too' {
        Invoke-Setup $setup '-Uninstall', '-Quiet' | Should -Be 0
        $app | Should -Not -Exist
        Test-Path $entry | Should -BeFalse
        Get-Tasks | Should -BeNullOrEmpty
    }
}

# they also look for the last release, and their updater is not the one of 2.9. Until 2.8 the app was in the folder of the person, and there it stays
Describe 'From <Old>' -ForEach @(@{ Old = 'v2.8.0' }, @{ Old = 'v2.6.0' }, @{ Old = 'v2.4.0' }) {
    BeforeAll {
        $app = Join-Path $data 'app'
        Install-Old $Old
    }
    It 'goes to 3.2.0 and opens it' {
        Remove-Item $shelf -Recurse -Force -ErrorAction SilentlyContinue
        Update-FromOld $package 'v3.2.0'
        Wait-For { (Get-Version $app) -eq 'v3.2.0' -and -not (Test-Path (Join-Path $app '.update-trial')) } 120 '3.2.0, tried'
        Wait-For { Get-Window } 60 'its window'
        Wait-For { -not (Test-Path "$app.prev") } 30 "$Old goes away"
        Join-Path $app 'Update.ps1' | Should -Not -Exist
        Wait-For { (Get-ItemProperty $entry -ErrorAction SilentlyContinue).DisplayVersion -eq '3.2.0' } 30 'the entry of Settings'
        Stop-Ours
    }
    It 'is taken out by the installer too' {
        Invoke-Setup $setup '-Uninstall', '-Quiet' | Should -Be 0
        $app | Should -Not -Exist
        Test-Path $entry | Should -BeFalse
    }
    AfterAll { Stop-Ours; Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue }
}

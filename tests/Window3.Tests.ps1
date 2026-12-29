# The window of 3.0 (rs\app) as a person uses it, on a real Windows: it presses a switch, looks at the registry, undoes it and looks again.
# It changes the registry, so it only runs on a GitHub runner, from .github\workflows\rust.yml, which builds the programs and gives
# their folder in OE_WINDOW3. Anywhere else everything here is skipped.

BeforeDiscovery {
    $script:Run = $env:GITHUB_ACTIONS -eq 'true' -and [bool]$env:OE_WINDOW3
}

Describe 'The window of 3.0' -Skip:(-not $script:Run) {
    BeforeAll {
        if ($env:GITHUB_ACTIONS -ne 'true' -or -not $env:OE_WINDOW3) { throw 'changes Windows: only on GitHub runners' }
        Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing, System.Windows.Forms
        Add-Type -Namespace OE -Name Old -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr w, string l);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string name, string title);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
'@
        $script:Window = Join-Path $env:OE_WINDOW3 'OptiEleven.exe'
        $script:Admin = Join-Path $env:OE_WINDOW3 'OptiEleven-Admin.exe'
        $script:Pictures = Join-Path $env:OE_WINDOW3 'pictures'
        [void](New-Item -ItemType Directory -Force $Pictures)

        function Wait-For([scriptblock]$What, [int]$Seconds = 30) {
            $clock = [Diagnostics.Stopwatch]::StartNew()
            do { $r = & $What; if ($r) { return $r }; Start-Sleep -Milliseconds 200 } while ($clock.Elapsed.TotalSeconds -lt $Seconds)
        }
        function Save-Picture([string]$Name) {
            $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds
            $picture = New-Object Drawing.Bitmap $b.Width, $b.Height
            $g = [Drawing.Graphics]::FromImage($picture); $g.CopyFromScreen(0, 0, 0, 0, $picture.Size); $g.Dispose()
            $picture.Save((Join-Path $Pictures "$Name.png")); $picture.Dispose()
        }
        function Find-Now($By, [string]$What) {
            $Root.FindFirst('Descendants', (New-Object Windows.Automation.PropertyCondition $By, $What))
        }
        function Find-Id([string]$Id) {
            $found = Wait-For { Find-Now ([Windows.Automation.AutomationElement]::AutomationIdProperty) $Id }
            if (-not $found) { Save-Picture "without-$($Id -replace '[^\w.-]', '_')"; throw "there is no '$Id' in the window" }
            $found
        }
        function Find-Button([string]$Name) {
            $is = [Windows.Automation.AutomationElement]
            $both = New-Object Windows.Automation.AndCondition @(
                (New-Object Windows.Automation.PropertyCondition $is::NameProperty, $Name),
                (New-Object Windows.Automation.PropertyCondition $is::ControlTypeProperty, ([Windows.Automation.ControlType]::Button)))
            $Root.FindFirst('Descendants', $both)
        }
        function Push-Button($Button) { $Button.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() }
        function Get-Switch([string]$Id) { "$((Find-Id $Id).GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Current.ToggleState)" }
        function Push-Switch([string]$Id) { (Find-Id $Id).GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Toggle() }
        function Read-Value([string]$Path, [string]$Name) { (Get-ItemProperty -LiteralPath $Path -Name $Name -ErrorAction SilentlyContinue).$Name }
        function Read-Settings { Get-Content (Join-Path $env:LOCALAPPDATA 'OptiEleven\data\settings.json') -Raw | ConvertFrom-Json }
        # a page of the menu or a part of a page
        function Select-One([string]$Name) {
            $named = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::NameProperty), $Name
            $done = Wait-For {
                foreach ($one in $Root.FindAll('Descendants', $named)) {
                    $can = $null
                    if ($one.TryGetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern, [ref]$can)) { $can.Select(); return $true }
                }
            }
            if (-not $done) { Save-Picture "without-$Name"; throw "there is no '$Name' in the window" }
        }
        # a Windows without restore points asks before the first change
        function Wait-Change([string]$Id, [string]$State) {
            $done = Wait-For {
                $go = Find-Button 'Go on without it'; if ($go) { Save-Picture 'no-restore-point'; Push-Button $go; Start-Sleep -Milliseconds 500 }
                (Get-Switch $Id) -eq $State -and (Find-Button 'Undo')
            } 90
            if (-not $done) { Save-Picture "$Id-not-$State" }
            $done
        }

        # the texts that this file looks for are the ones in English
        $folder = Join-Path $env:LOCALAPPDATA 'OptiEleven\data'
        [void](New-Item -ItemType Directory -Force $folder)
        [IO.File]::WriteAllText((Join-Path $folder 'settings.json'), '{"language":"en"}')
        # a Steam with one game: its number is a real one, so that its store answers
        $script:Steam = Join-Path $env:RUNNER_TEMP 'Steam'
        $script:Game = Join-Path $Steam 'steamapps\common\Portal 2\portal2.exe'
        [void](New-Item -ItemType Directory -Force (Split-Path $Game))
        [IO.File]::WriteAllText($Game, 'made up')
        [IO.File]::WriteAllText((Join-Path $Steam 'steamapps\appmanifest_620.acf'), '"AppState" { "appid" "620" "name" "Portal 2" "installdir" "Portal 2" "LastPlayed" "1766000000" }')
        [void](New-Item -Force 'HKCU:\Software\Valve\Steam')
        Set-ItemProperty 'HKCU:\Software\Valve\Steam' SteamPath ($Steam -replace '\\', '/')
        # a program that opens with Windows and is not there
        $script:Runs = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
        if (-not (Test-Path $Runs)) { [void](New-Item -Force $Runs) }
        Set-ItemProperty $Runs 'OptiEleven-Dead' '"C:\OptiEleven-None\gone.exe"'
        $script:Process = Start-Process $Window -PassThru
        $script:Handle = Wait-For { $Process.Refresh(); if (-not $Process.HasExited) { [int64]$Process.MainWindowHandle } } 60
        if (-not $Handle) { Save-Picture 'no-window'; throw "the window did not open (it ended: $($Process.HasExited), $($Process.ExitCode))" }
        $script:Root = [Windows.Automation.AutomationElement]::FromHandle([IntPtr]$Handle)
        [void](Find-Id 'home-check')
        Start-Sleep 3
        Save-Picture 'open'
        $script:Rings = @($Root.FindAll('Descendants', (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ControlTypeProperty), ([Windows.Automation.ControlType]::ProgressBar))) | ForEach-Object { $_.Current.Name })
        $script:Last = [bool](Find-Now ([Windows.Automation.AutomationElement]::AutomationIdProperty) 'home-play')
        Select-One 'Optimize'
        [void](Find-Id 'ui-ext')
    }
    AfterAll {
        # only what this file started
        if ($Process -and -not $Process.HasExited) { $Process.Kill() }
    }

    It 'opens on how the PC is and on the last game' {
        # a runner has no graphics card worth its name, so only the others say a number
        foreach ($what in 'Processor', 'Memory', '(Disk|Drive)') { @($Rings) -match "^${what}: \d+ %" | Should -HaveCount 1 -Because "the rings say: $($Rings -join '; ')" }
        $Last | Should -BeTrue
    }

    It 'applies and undoes <Id>' -ForEach @(
        @{ Id = 'ui-ext'; Path = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'; Name = 'HideFileExt'; Value = 0 }
        @{ Id = 'priv-activity'; Path = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\System'; Name = 'PublishUserActivities'; Value = 0 }
    ) {
        $before = Read-Value $Path $Name
        [void](Wait-For { (Get-Switch $Id) -eq 'Off' })
        Get-Switch $Id | Should -Be 'Off'
        Push-Switch $Id
        Wait-Change $Id 'On' | Should -BeTrue
        Read-Value $Path $Name | Should -Be $Value
        Save-Picture "$Id-on"
        Push-Button (Find-Button 'Undo')
        Wait-For { (Get-Switch $Id) -eq 'Off' } | Should -BeTrue
        Wait-For { (Read-Value $Path $Name) -eq $before } | Should -BeTrue
    }

    It 'keeps the page in the middle, with the menu open and closed' {
        $title = [Windows.Automation.AutomationElement]::ClassNameProperty
        $window = $Root.Current.BoundingRectangle
        foreach ($turn in 1, 2) {
            # one that is on the screen, and in the right column when there are two
            $row = (Find-Id 'priv-ads').Current.BoundingRectangle
            $row.IsEmpty | Should -BeFalse
            ($window.Right - $row.Right) | Should -BeGreaterThan 0
            $menu = Find-Now $title 'SplitViewPane'
            # what is left at each side of the page: between the menu and the tabs, and between the switch and the edge
            $named = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::NameProperty), 'Recommended'
            $tab = $Root.FindAll('Descendants', $named) | ForEach-Object { $_.Current.BoundingRectangle } | Where-Object { -not $_.IsEmpty } | Select-Object -First 1
            $left = $tab.Left - $menu.Current.BoundingRectangle.Right
            [Math]::Abs($left - ($window.Right - $row.Right)) | Should -BeLessThan 60
            Push-Button (Find-Now ([Windows.Automation.AutomationElement]::AutomationIdProperty) 'PART_PaneToggleButton')
            Start-Sleep 1
        }
    }

    It 'the search opens a result with the keyboard' {
        [void]$Process.Refresh()
        (New-Object -ComObject WScript.Shell).AppActivate($Process.Id) | Should -BeTrue
        $box = Find-Now ([Windows.Automation.AutomationElement]::ClassNameProperty) 'TextBox'
        foreach ($keys in 'file ext{ENTER}', 'taskbar{DOWN}{DOWN}{ENTER}') {
            $box.SetFocus()
            foreach ($key in [regex]::Matches($keys, '\{\w+\}|.').Value) { [Windows.Forms.SendKeys]::SendWait($key); Start-Sleep -Milliseconds 150 }
            $all = Wait-For { Find-Button 'See all settings' } 10
            Save-Picture "search-$($keys -replace '\W')"
            $all | Should -BeTrue
            Push-Button $all
            Wait-For { -not (Find-Button 'See all settings') } 10 | Should -BeTrue
        }
    }

    It 'Ctrl+K goes to the search from any page' {
        # no AppActivate here: it gives the keyboard to the frame of the window, outside its content, which no person can do
        Select-One 'History'
        [Windows.Automation.AutomationElement]::FocusedElement.Current.ProcessId | Should -Be $Process.Id
        $box = Find-Now ([Windows.Automation.AutomationElement]::ClassNameProperty) 'TextBox'
        $box.Current.HasKeyboardFocus | Should -BeFalse
        $at = { $one = [Windows.Automation.AutomationElement]::FocusedElement.Current; "$($one.ClassName) '$($one.Name)'" }
        $before = & $at
        [Windows.Forms.SendKeys]::SendWait('^k')
        $there = Wait-For { $box.Current.HasKeyboardFocus } 10
        Save-Picture 'ctrl-k'
        $there | Should -BeTrue -Because "the keyboard was in $before and is in $(& $at)"
    }

    It 'makes a restore point, or says why there is none' {
        Select-One 'Settings'
        Push-Button (Find-Id 'point')
        # a server has no restore points
        $said = Wait-For { $Root.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name } | Where-Object { $_ -match '^(Created\. It is in|Not done: )' } } 90
        Save-Picture 'point'
        $said | Should -Not -BeNullOrEmpty
        [void](Find-Id 'point')
    }

    It 'finds the game of Steam and opens its page' {
        $menu = Wait-For { Find-Now ([Windows.Automation.AutomationElement]::NameProperty) 'Gaming' }
        $menu | Should -Not -BeNullOrEmpty
        $all = $Root.FindAll('Descendants', (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::NameProperty), 'Gaming'))
        foreach ($one in $all) {
            $can = $null
            if ($one.TryGetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern, [ref]$can)) { $can.Select(); break }
        }
        $tile = Find-Id 'steam:620'
        Save-Picture 'games'
        Push-Button $tile
        [void](Find-Id "game-gpu|$Game")
        Save-Picture 'game'
    }

    It 'applies and undoes <Setting> of the game' -ForEach @(
        @{ Setting = 'gpu'; Path = 'HKCU:\Software\Microsoft\DirectX\UserGpuPreferences'; Value = 'GpuPreference=2;' }
        @{ Setting = 'screen'; Path = 'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers'; Value = '~ DISABLEDXMAXIMIZEDWINDOWEDMODE' }
        @{ Setting = 'priority'; Path = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\portal2.exe\PerfOptions'; Value = 3 }
    ) {
        $id, $name = if ($Setting -eq 'priority') { 'game-priority|portal2.exe', 'CpuPriorityClass' } else { "game-$Setting|$Game", $Game }
        Wait-For { (Get-Switch $id) -eq 'Off' } | Should -BeTrue
        Read-Value $Path $name | Should -BeNullOrEmpty
        Push-Switch $id
        Wait-Change $id 'On' | Should -BeTrue
        Read-Value $Path $name | Should -Be $Value
        Push-Button (Find-Button 'Undo')
        Wait-For { (Get-Switch $id) -eq 'Off' } | Should -BeTrue
        Wait-For { $null -eq (Read-Value $Path $name) } | Should -BeTrue
    }

    It 'asks the store of Steam only after the permission' {
        $kept = Join-Path $env:LOCALAPPDATA 'OptiEleven\data\games'
        Test-Path $kept | Should -BeFalse
        Push-Button (Find-Button 'Allow')
        $answer = Wait-For { Find-Now ([Windows.Automation.AutomationElement]::NameProperty) 'Everything it needs' } 60
        Start-Sleep 2
        Save-Picture 'game-answer'
        $answer | Should -Not -BeNullOrEmpty
        @(Get-ChildItem $kept -Filter '620*.jpg').Count | Should -BeGreaterThan 0
    }

    It 'finds a game that is not in this PC' {
        Push-Button (Find-Id 'games-back')
        $box = (Find-Id 'game-search').FindFirst('Descendants', (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ControlTypeProperty), ([Windows.Automation.ControlType]::Edit)))
        (New-Object -ComObject WScript.Shell).AppActivate($Process.Id) | Should -BeTrue
        $box.SetFocus()
        foreach ($key in [regex]::Matches('half-life{ENTER}', '\{\w+\}|.').Value) { [Windows.Forms.SendKeys]::SendWait($key); Start-Sleep -Milliseconds 100 }
        $tile = Wait-For { Find-Now ([Windows.Automation.AutomationElement]::AutomationIdProperty) 'steam:70' } 60
        Start-Sleep 3
        Save-Picture 'games-search'
        $tile | Should -Not -BeNullOrEmpty
        Push-Button (Find-Button 'See my games')
        [void](Find-Id 'steam:620')
    }

    # the window of Windows for choosing a file, with the path written in it
    It 'checks <Name>' -ForEach @(
        @{ Name = 'a program of Windows'; File = 'notepad.exe'; Answer = 'Probably safe'; Reason = 'It is signed by Microsoft*' }
        @{ Name = 'a program that pretends to be a document'; File = 'invoice.pdf.exe'; Answer = 'Dangerous'; Reason = 'It is a program that pretends to be a document.' }
    ) {
        $is = [Windows.Automation.AutomationElement]
        $path = Join-Path $env:SystemRoot "System32\$File"
        if ($File -ne 'notepad.exe') {
            $path = Join-Path $env:RUNNER_TEMP $File
            Copy-Item $Window $path -Force
        }
        $menu = $Root.FindAll('Descendants', (New-Object Windows.Automation.PropertyCondition $is::NameProperty, 'Check a file'))
        foreach ($one in $menu) {
            $can = $null
            if ($one.TryGetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern, [ref]$can)) { $can.Select(); break }
        }
        Push-Button (Find-Id 'choose-file')
        $dialog = New-Object Windows.Automation.PropertyCondition $is::ClassNameProperty, '#32770'
        $of = New-Object Windows.Automation.PropertyCondition $is::ProcessIdProperty, $Process.Id
        $chooser = Wait-For {
            $found = $Root.FindFirst('Children', $dialog)
            if (-not $found) { $found = $is::RootElement.FindFirst('Children', (New-Object Windows.Automation.AndCondition $dialog, $of)) }
            $found
        }
        if (-not $chooser) { Save-Picture "no-chooser-$File" }
        $chooser | Should -Not -BeNullOrEmpty
        # these two are of the old Windows: from here they have no patterns, only their window
        $old = { param($Id, $Class) $chooser.FindFirst('Descendants', (New-Object Windows.Automation.AndCondition @(
            (New-Object Windows.Automation.PropertyCondition $is::AutomationIdProperty, $Id),
            (New-Object Windows.Automation.PropertyCondition $is::ClassNameProperty, $Class)))) }
        $box = Wait-For { & $old '1148' 'Edit' }
        [void][OE.Old]::SendMessage([IntPtr]$box.Current.NativeWindowHandle, 0x000C, [IntPtr]::Zero, $path)   # WM_SETTEXT
        [void][OE.Old]::PostMessage([IntPtr](& $old '1' 'Button').Current.NativeWindowHandle, 0x00F5, [IntPtr]::Zero, [IntPtr]::Zero)   # BM_CLICK
        $word = Wait-For { Find-Now $is::NameProperty $Answer } 90
        Start-Sleep 1
        Save-Picture "file-$File"
        $word | Should -Not -BeNullOrEmpty
        @($Root.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name } | Where-Object { $_ -like $Reason }).Count | Should -BeGreaterThan 0
    }

    It 'checks this PC without changing it' {
        $is = [Windows.Automation.AutomationElement]
        $menu = $Root.FindAll('Descendants', (New-Object Windows.Automation.PropertyCondition $is::NameProperty, 'Check my PC'))
        foreach ($one in $menu) {
            $can = $null
            if ($one.TryGetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern, [ref]$can)) { $can.Select(); break }
        }
        Push-Button (Find-Id 'check-pc')
        $again = Wait-For { Find-Button 'Check again' } 90
        Start-Sleep 1
        Save-Picture 'check'
        $again | Should -Not -BeNullOrEmpty
        # with no key and no server of ours, it offers to add a key
        [void](Find-Id 'claude-key')
    }

    It 'says what this PC is made of' {
        Select-One 'Parts'
        [void](Find-Id 'copy-parts')
        Start-Sleep 1
        Save-Picture 'parts'
        $windows = "Windows Server*"
        $texts = $Root.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name }
        @($texts -like $windows).Count | Should -BeGreaterThan 0
        Select-One 'Check'
        [void](Find-Id 'check-pc')
    }

    It 'a program that is gone stops opening with Windows, and comes back' {
        $is = [Windows.Automation.AutomationElement]
        $approved = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
        $point = Find-Now $is::NameProperty 'Windows opens a program that is gone. Can be better'
        $point | Should -Not -BeNullOrEmpty
        $point.GetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern).Expand()
        Push-Button (Find-Id 'fix-startup-gone')
        $done = Wait-For {
            $go = Find-Button 'Go on without it'; if ($go) { Push-Button $go; Start-Sleep -Milliseconds 500 }
            $value = Read-Value $approved 'OptiEleven-Dead'
            $value -and $value[0] -eq 3 -and (Find-Button 'Undo')
        } 60
        Save-Picture 'check-fixed'
        $done | Should -BeTrue
        Push-Button (Find-Button 'Undo')
        Wait-For { $null -eq (Read-Value $approved 'OptiEleven-Dead') } | Should -BeTrue
        Read-Value $Runs 'OptiEleven-Dead' | Should -Be '"C:\OptiEleven-None\gone.exe"'
    }

    It 'a game session pauses Windows and gives everything back' {
        $kept = Join-Path $env:ProgramData 'OptiEleven.secure\boost.json'
        Select-One 'Gaming'
        Select-One 'Game session'
        # so that there is one to pause, whatever this machine has running
        Start-Service BITS -ErrorAction SilentlyContinue
        $was = (Get-Service BITS).Status
        $start = Find-Id 'session-start'
        [void](Wait-For { $start.Current.IsEnabled })
        Push-Button $start
        $on = Wait-For { Find-Now ([Windows.Automation.AutomationElement]::AutomationIdProperty) 'session-end' } 90
        Save-Picture 'session'
        $on | Should -Not -BeNullOrEmpty
        if ($was -eq 'Running') { (Get-Service BITS).Status | Should -Be 'Stopped' }
        Push-Button $on
        [void](Find-Id 'session-start')
        Wait-For { -not (Test-Path $kept) } | Should -BeTrue
        (Get-Service BITS).Status | Should -Be $was
    }

    It 'a measure of FPS starts and can be cancelled' {
        Select-One 'Measure FPS'
        Push-Button (Find-Id 'fps-measure')
        $texts = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ControlTypeProperty), ([Windows.Automation.ControlType]::Text)
        $goes = Wait-For { $Root.FindAll('Descendants', $texts) | Where-Object { $_.Current.Name -like 'Measuring: *' } } 60
        Save-Picture 'measure'
        $goes | Should -Not -BeNullOrEmpty
        Push-Button (Find-Id 'fps-cancel')
        [void](Find-Id 'fps-measure')
        Wait-For { -not (Get-Process PresentMon* -ErrorAction SilentlyContinue) } | Should -BeTrue
    }

    It 'says the name of everything that the keyboard reaches' {
        $kind = { "$($_.ControlType.ProgrammaticName -replace 'ControlType.')" }
        $bad = foreach ($page in 'Home', 'Check my PC', 'Optimize', 'Gaming', 'Check a file', 'Clean', 'Programs', 'Repair', 'Tools', 'History', 'Settings') {
            Select-One $page
            Start-Sleep -Milliseconds 1500
            $all = $Root.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current } |
                Where-Object { $_.IsKeyboardFocusable -and $_.ClassName -notlike '*ScrollViewer*' }
            $all | Where-Object { -not "$($_.Name)".Trim() } | ForEach-Object { "${page}: no name in $(& $kind) $($_.ClassName) $($_.AutomationId)" }
            # two buttons with the same word need something more that tells which is which
            $all | Where-Object { (& $kind) -eq 'Button' } | Group-Object { "$($_.Name)|$($_.HelpText)" } | Where-Object Count -gt 1 | ForEach-Object { "${page}: $($_.Count) times '$($_.Name)'" }
        }
        "$($bad -join "`n")" | Should -BeNullOrEmpty
        Select-One 'Home'
    }

    It 'opens only once' {
        $second = Start-Process $Window -PassThru
        $second.WaitForExit(20000) | Should -BeTrue
        @(Get-Process OptiEleven | Where-Object Path -eq $Window).Id | Should -Be $Process.Id
    }

    It 'shows the tools of Windows, and the floating bar comes and goes' {
        Select-One 'Tools'
        Find-Id 'tool-Tasks' | Should -Not -BeNullOrEmpty
        Get-Switch 'bar' | Should -Be 'Off'
        Push-Switch 'bar'
        $bar = Wait-For { $one = [OE.Old]::FindWindow('OptiElevenBar', 'OptiEleven Bar'); if ([OE.Old]::IsWindowVisible($one)) { $one } }
        Start-Sleep 1
        Save-Picture 'tools-bar'
        $bar | Should -Not -BeNullOrEmpty
        Push-Switch 'bar'
        Wait-For { [OE.Old]::FindWindow('OptiElevenBar', 'OptiEleven Bar') -eq [IntPtr]::Zero } | Should -BeTrue
    }

    It 'the icon closes the windows that the person blocked, and forgets them' {
        $data = Join-Path $env:LOCALAPPDATA 'OptiEleven\data'
        $seen = Join-Path $data 'popups-seen.json'
        # a program with a small window that nobody asked for. Here everything has administrator rights, and the icon leaves those alone
        $program = Join-Path $env:RUNNER_TEMP 'BigSale.exe'
        Add-Type -OutputAssembly $program -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.Windows.Forms;
class BigSale { [STAThread] static void Main() { Application.Run(new Form { Text = "Big sale", Size = new Size(360, 220),
    FormBorderStyle = FormBorderStyle.FixedDialog, MaximizeBox = false, StartPosition = FormStartPosition.CenterScreen }); } }
'@
        Add-Type -TypeDefinition @'
using System; using System.ComponentModel; using System.Runtime.InteropServices; using System.Security.AccessControl; using System.Security.Principal; using System.Text;
public static class Limited {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Startup { public int cb; public string a, desktop, title; public int x, y, w, h, cx, cy, fill, flags; public short show, more; public IntPtr b, i, o, e; }
    [StructLayout(LayoutKind.Sequential)] struct Made { public IntPtr process, thread; public int id, tid; }
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int l, t, r, b; }
    [StructLayout(LayoutKind.Sequential)] struct Last { public int size; public uint time; }
    [DllImport("advapi32", SetLastError = true)] static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
    [DllImport("advapi32", SetLastError = true)] static extern bool GetTokenInformation(IntPtr token, int kind, out int value, int size, out int needs);
    [DllImport("advapi32", SetLastError = true)] static extern bool SetTokenInformation(IntPtr token, int kind, IntPtr value, int size);
    [DllImport("advapi32", SetLastError = true)] static extern bool CreateRestrictedToken(IntPtr token, uint flags, int n1, IntPtr p1, int n2, IntPtr p2, int n3, IntPtr p3, out IntPtr made);
    [DllImport("advapi32", SetLastError = true, CharSet = CharSet.Unicode)] static extern bool CreateProcessAsUserW(IntPtr token, string program, StringBuilder line, IntPtr a, IntPtr b, bool inherit, uint flags, IntPtr env, string folder, ref Startup startup, out Made made);
    [DllImport("user32")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32")] static extern bool GetWindowRect(IntPtr window, out Rect place);
    [DllImport("user32", EntryPoint = "GetWindowLongW")] static extern int GetWindowLong(IntPtr window, int what);
    [DllImport("user32")] static extern bool GetLastInputInfo(ref Last last);
    public static bool IsElevated(IntPtr process) {
        IntPtr token; int value, needs;
        if (!OpenProcessToken(process, 8, out token) || !GetTokenInformation(token, 20, out value, 4, out needs)) throw new Win32Exception();
        return value != 0;
    }
    public static string About(IntPtr window) {
        Rect r; GetWindowRect(window, out r);
        var last = new Last { size = 8 }; GetLastInputInfo(ref last);
        return string.Format("window {0} of {1}x{2}, style {3:x}, in front {4}, idle {5} ms", window, r.r - r.l, r.b - r.t, GetWindowLong(window, -16), GetForegroundWindow(), (uint)Environment.TickCount - last.time);
    }
    // the rights that a person without administrator rights has
    public static int Start(string program) {
        IntPtr mine, token;
        if (!OpenProcessToken(System.Diagnostics.Process.GetCurrentProcess().Handle, 0xF01FF, out mine)) throw new Win32Exception();
        if (!CreateRestrictedToken(mine, 4, 0, IntPtr.Zero, 0, IntPtr.Zero, 0, IntPtr.Zero, out token)) throw new Win32Exception();
        // it has to be able to open what it makes
        var who = new RawAcl(2, 3);
        foreach (var sid in new[] { WindowsIdentity.GetCurrent().User, new SecurityIdentifier("S-1-5-18"), new SecurityIdentifier("S-1-5-32-544") })
            who.InsertAce(who.Count, new CommonAce(AceFlags.None, AceQualifier.AccessAllowed, 0x10000000, sid, false, null));
        var bytes = new byte[who.BinaryLength]; who.GetBinaryForm(bytes, 0);
        IntPtr acl = Marshal.AllocHGlobal(bytes.Length + IntPtr.Size);
        Marshal.WriteIntPtr(acl, IntPtr.Add(acl, IntPtr.Size)); Marshal.Copy(bytes, 0, IntPtr.Add(acl, IntPtr.Size), bytes.Length);
        if (!SetTokenInformation(token, 6, acl, bytes.Length + IntPtr.Size)) throw new Win32Exception();
        // medium
        var sidOf = new SecurityIdentifier("S-1-16-8192"); var level = new byte[sidOf.BinaryLength]; sidOf.GetBinaryForm(level, 0);
        IntPtr label = Marshal.AllocHGlobal(level.Length + 2 * IntPtr.Size);
        Marshal.WriteIntPtr(label, IntPtr.Add(label, 2 * IntPtr.Size)); Marshal.WriteIntPtr(label, IntPtr.Size, (IntPtr)0x20); Marshal.Copy(level, 0, IntPtr.Add(label, 2 * IntPtr.Size), level.Length);
        if (!SetTokenInformation(token, 25, label, level.Length + 2 * IntPtr.Size)) throw new Win32Exception();
        var startup = new Startup(); startup.cb = Marshal.SizeOf(startup); Made made;
        if (!CreateProcessAsUserW(token, program, null, IntPtr.Zero, IntPtr.Zero, false, 0, IntPtr.Zero, null, ref startup, out made)) throw new Win32Exception();
        return made.id;
    }
}
'@
        $ways = [ordered]@{
            'a limited token' = { [void][Limited]::Start($program) }
            'runas'           = { & "$env:windir\System32\runas.exe" /machine:amd64 /trustlevel:0x20000 $program }
        }
        function Open-Sale {
            Start-Sleep 4   # it must not look as if the person had just opened it
            $said = @()
            foreach ($way in @($ways.Keys)) {
                try { $said += & $ways[$way] 2>&1 } catch { $said += "${way}: $_" }
                $sale = Wait-For { Get-Process BigSale -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle.ToInt64() } } 5
                if (-not $sale) { $said += "${way}: it does not open"; continue }
                if (-not [Limited]::IsElevated($sale.Handle)) { return $sale }
                $said += "${way}: it has administrator rights"
                $sale | Stop-Process
                $sale.WaitForExit()
                $ways.Remove($way)
            }
            throw "no way to open it: $said"
        }

        Select-One 'Pop-up windows'
        Push-Switch 'popups'
        Wait-For { (Read-Settings).popups } | Should -BeTrue
        $sale = Open-Sale
        $block = Wait-For { Find-Button 'Block' }
        Save-Picture 'tools-popups'
        if (-not $block) {
            throw "it was not noted: $([Limited]::About($sale.MainWindowHandle)). $(Get-Content $seen -Raw -ErrorAction SilentlyContinue)"
        }
        Push-Button $block
        Wait-For { Find-Button 'Allow' } | Should -Not -BeNullOrEmpty
        # the one that was open stays: only the next ones are closed
        $sale.HasExited | Should -BeFalse
        $sale | Stop-Process
        $sale = Open-Sale
        $sale.WaitForExit(10000) | Should -BeTrue
        $noted = Wait-For { $one = @((Get-Content $seen -Raw | ConvertFrom-Json).seen)[0]; if ($one.closed) { $one } }
        $noted.title | Should -Be 'Big sale'
        $noted.closed | Should -Be 1
        $noted.stays | Should -BeFalse

        # everything at once: it has to stay small
        Select-One 'Default apps'
        Push-Switch 'defaults'
        Select-One 'Shortcuts'
        Push-Switch 'bar'
        Wait-For { Test-Path (Join-Path $data 'defaults.json') } | Should -BeTrue
        Start-Sleep 5
        $icon = Get-Process OptiEleven-Tray
        $size = [Math]::Round($icon.PrivateMemorySize64 / 1MB, 1)
        "the icon with everything on uses $size MB" | ForEach-Object { Write-Host $_; Add-Content -LiteralPath $env:GITHUB_STEP_SUMMARY -Value $_ -Encoding utf8 }
        $size | Should -BeLessThan 40
        Push-Switch 'bar'
        Select-One 'Default apps'
        Save-Picture 'tools-defaults'
        Push-Switch 'defaults'
        Wait-For { -not (Test-Path (Join-Path $data 'defaults.json')) } | Should -BeTrue
        Select-One 'Pop-up windows'
        Push-Switch 'popups'
        Wait-For { -not (Test-Path $seen) -and -not (Test-Path (Join-Path $data 'popups.json')) } | Should -BeTrue
        $sale = Open-Sale
        Start-Sleep 3
        $sale.HasExited | Should -BeFalse
        $sale | Stop-Process
        Test-Path $seen | Should -BeFalse
        Select-One 'Home'
    }

    It 'the icon next to the clock opens its small window, and leaves when it is told' {
        $icon = Wait-For { Get-Process OptiEleven-Tray -ErrorAction SilentlyContinue }
        @($icon).Count | Should -Be 1
        "the icon uses $([Math]::Round($icon.PrivateMemorySize64 / 1MB, 1)) MB" | ForEach-Object { Write-Host $_; Add-Content -LiteralPath $env:GITHUB_STEP_SUMMARY -Value $_ -Encoding utf8 }
        $hidden = [OE.Old]::FindWindow('OptiElevenTray', 'OptiEleven Icon')
        $hidden | Should -Not -Be ([IntPtr]::Zero)
        # what Windows sends with a click on the icon
        [void][OE.Old]::PostMessage($hidden, 0x8001, [IntPtr]::Zero, [IntPtr]0x400)
        $is = [Windows.Automation.AutomationElement]
        $small = Wait-For { $is::RootElement.FindFirst('Children', (New-Object Windows.Automation.PropertyCondition $is::NameProperty, 'OptiEleven Boost')) }
        $small | Should -Not -BeNullOrEmpty
        $whole = Wait-For { $small.FindFirst('Descendants', (New-Object Windows.Automation.PropertyCondition $is::AutomationIdProperty, 'whole')) }
        Start-Sleep 2
        Save-Picture 'small'
        $whole | Should -Not -BeNullOrEmpty
        # the menu, as the person sees it
        [void][OE.Old]::PostMessage($hidden, 0x8001, [IntPtr]((800 -shl 16) -bor 1500), [IntPtr]0x7b)
        Start-Sleep 1
        Save-Picture 'icon-menu'
        [Windows.Forms.SendKeys]::SendWait('{ESC}')
        Get-Process -Id $small.Current.ProcessId | ForEach-Object { [void]$_.CloseMainWindow(); $_.WaitForExit(10000) | Should -BeTrue }
        [void][OE.Old]::PostMessage($hidden, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
        $icon.WaitForExit(10000) | Should -BeTrue
    }

    It 'the administrator program does not answer another program' {
        $name = 'OptiEleven-' + [guid]::NewGuid().ToString('N')
        $pipe = New-Object IO.Pipes.NamedPipeServerStream $name, 'InOut', 1, 'Byte', 'Asynchronous'
        try {
            $waiting = $pipe.WaitForConnectionAsync()
            $other = Start-Process $Admin -ArgumentList $name -PassThru
            [void]$other.Handle   # without it there is no exit code
            $waiting.Wait(20000) | Should -BeTrue
            $answer = New-Object byte[] 100
            $read = $pipe.ReadAsync($answer, 0, 100)
            $read.Wait(20000) | Should -BeTrue
            $read.Result | Should -Be 0
            $other.WaitForExit(20000) | Should -BeTrue
            $other.ExitCode | Should -Be 3
        } finally { $pipe.Dispose() }
    }

    It 'the administrator program ends when the window closes' {
        @(Get-Process OptiEleven-Admin -ErrorAction SilentlyContinue).Count | Should -Be 1
        [void]$Process.CloseMainWindow()
        $Process.WaitForExit(20000) | Should -BeTrue
        Wait-For { -not (Get-Process OptiEleven-Admin -ErrorAction SilentlyContinue) } | Should -BeTrue
    }

    It 'the terminal shows each tweak, and changes nothing without a restore point' {
        $console = Join-Path (Split-Path $Window) 'OptiEleven-Console.exe'
        $before = @(& $console --status)
        $LASTEXITCODE | Should -Be 0
        $before.Count | Should -BeGreaterThan 30
        $before | Out-Host
        # a server has no restore points
        [void](& $console --preset recommended | Out-Host)
        $LASTEXITCODE | Should -Be 2
        @(& $console --status) -join '|' | Should -Be ($before -join '|')
        [void](& $console --preset everything)
        $LASTEXITCODE | Should -Be 1
    }
}

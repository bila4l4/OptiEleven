# The panel as one more part of Windows: its place in the taskbar, the settings of Windows it follows, turning off, and what a screen reader
# and the keyboard find. No window made here is shown, the shortcuts are in test folders and the registry is only read. What writes in the
# registry (Settings > Apps, Win+R) is in IntegrationRegistry.Tests.ps1.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase, UIAutomationProvider
    $core = [IO.File]::ReadAllText($CorePath, [Text.Encoding]::UTF8)
    if (-not ('GP.Session' -as [type])) { Add-Type -TypeDefinition ([regex]::Match($core, "(?s)\`$GpSource = @'\r?\n(.+?)\r?\n'@").Groups[1].Value) }
    if (-not ('OETest.Msg' -as [type])) { Add-Type -Namespace OETest -Name Msg -MemberDefinition '[DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, int m, IntPtr w, IntPtr l);' }
    foreach ($f in 'Update.ps1', 'Desktop.ps1', 'Admin.ps1') { . (Join-Path $AppDir $f) }
    $script:Ast = [Management.Automation.Language.Parser]::ParseInput($core, [ref]$null, [ref]$null)
    foreach ($n in 'Get-Luma', 'Get-ThemeChoice', 'Get-ContrastTheme', 'Read-Look', 'Get-Zoom', 'Get-JumpTasks', 'Save-Pending', 'Restore-Pending') {
        . ([scriptblock]::Create($script:Ast.Find({ param($x) $x -is [Management.Automation.Language.FunctionDefinitionAst] -and $x.Name -eq $n }, $true).Extent.Text))
    }
    foreach ($v in '$Themes', '[xml]$xaml') { . ([scriptblock]::Create($script:Ast.Find({ param($x) $x -is [Management.Automation.Language.AssignmentStatementAst] -and $x.Left.Extent.Text -eq $v }, $true).Extent.Text)) }
}

Describe 'Taskbar' {
    It 'gives the identity of the window to a shortcut that has none, once' {
        $app = Join-Path $TestDrive 'link\app'; $menu = Join-Path $TestDrive 'link\menu'; New-Item -ItemType Directory -Path $app, $menu -Force | Out-Null
        $exe = Join-Path $app 'OptiEleven.exe'; [IO.File]::WriteAllText($exe, 'x'); $lnk = Join-Path $menu 'OptiEleven.lnk'
        [GP.Link]::Save($lnk, $exe, 'OptiEleven', $null); [GP.Link]::AppId($lnk) | Should -BeExactly ''
        Set-OEStartMenu $app $menu (Join-Path $TestDrive 'link\data') | Should -Be 'updated'
        [GP.Link]::AppId($lnk) | Should -Be 'OptiEleven.Panel'
        Set-OEStartMenu $app $menu (Join-Path $TestDrive 'link\data') | Should -Be 'none'
    }
    It 'has the same identity in the exe and the panel, and the exe sets it before its first window' {
        $cs = [IO.File]::ReadAllText((Join-Path $RepoRoot 'launcher\Launcher.cs'))
        $cs.IndexOf('AppUserModelID("OptiEleven.Panel")') | Should -BeGreaterThan 0
        $cs.IndexOf('AppUserModelID("OptiEleven.Panel")') | Should -BeLessThan $cs.IndexOf('Splash.Open(')
        [IO.File]::ReadAllText($CorePath) | Should -Match "AppUserModelID\('OptiEleven\.Panel'\)"
        [IO.File]::ReadAllText((Join-Path $RepoRoot 'launcher\Splash.cs')) | Should -Match "ShowInTaskbar='False'"
    }
    It 'has a menu whose tasks the exe lets through, with a page each' {
        function T($s) { "t:$s" }
        $Pages = [ordered]@{ check = @{ Title = 'a'; Desc = 'b' }; cleanup = @{ Title = 'c'; Desc = 'd' } }   # without fps: a tool that did not load
        $j = @(Get-JumpTasks 'C:\x\OptiEleven.exe')
        $j.Arguments -join '|' | Should -Be '-Page memory|-Page check|-Page cleanup'
        $j.Title -join '|' | Should -Be 't:Liberar memoria|t:a|t:c'
        foreach ($x in $j) { $x.Arguments | Should -Match '^-Page [A-Za-z0-9_-]{1,40}$'; $x.ApplicationPath | Should -Be 'C:\x\OptiEleven.exe' }
        foreach ($id in 'check', 'cleanup', 'fps') { Join-Path $ToolsDir "$id\tool.json" | Should -Exist }
    }
}

Describe 'The settings of Windows' {
    It 'follows the theme of Windows until the user chooses another one (<Saved>, dark <Dark>)' -TestCases @(
        @{ Saved = ''; Dark = $true; Is = 'System' }, @{ Saved = 'System'; Dark = $false; Is = 'System' }, @{ Saved = 'Dark'; Dark = $true; Is = 'System' }
        @{ Saved = 'Dark'; Dark = $false; Is = 'Dark' }, @{ Saved = 'Light'; Dark = $true; Is = 'Light' }, @{ Saved = 'Furrow'; Dark = $true; Is = 'Light' }
        @{ Saved = 'Dark chosen'; Dark = $true; Is = 'Dark' }, @{ Saved = 'Light chosen'; Dark = $false; Is = 'Light' }, @{ Saved = 'nothing'; Dark = $true; Is = 'System' }) {
        param($Saved, $Dark, $Is) Get-ThemeChoice $Saved $Dark | Should -Be $Is
    }
    It 'is light and with normal text when Windows says nothing' {
        $l = Read-Look 'HKEY_CURRENT_USER\Software\OptiEleven-no-such-key'; "$($l.Dark) $($l.Text)" | Should -Be 'False 1'
    }
    It 'grows with the text only while the smallest layout fits (<T> in <W>x<H>)' -TestCases @{ T = 1; W = 1920; H = 1080; Z = 1 }, @{ T = 1.5; W = 1920; H = 1080; Z = 1.5 }, @{ T = 2.25; W = 1366; H = 720; Z = 1.44 }, @{ T = 2; W = 886; H = 440; Z = 1 } {
        param($T, $W, $H, $Z) Get-Zoom $T $W $H | Should -Be $Z
    }
    # colors like the ones of the four contrast themes of Windows 11
    It 'can be read in a contrast theme (<Name>)' -TestCases @(
        @{ Name = 'black'; C = @{ Window = '#000000'; Text = '#ffffff'; Mark = '#d6b4fd'; MarkText = '#2b2b2b'; Gray = '#a6a6a6'; Link = '#8080ff' } }
        @{ Name = 'gray'; C = @{ Window = '#202020'; Text = '#ffffff'; Mark = '#8ee3f0'; MarkText = '#263b50'; Gray = '#a6a6a6'; Link = '#75e9fc' } }
        @{ Name = 'blue'; C = @{ Window = '#2d3236'; Text = '#ffffff'; Mark = '#a1bfde'; MarkText = '#212d3b'; Gray = '#a6a6a6'; Link = '#70ebde' } }
        @{ Name = 'cream'; C = @{ Window = '#fffaef'; Text = '#3d3d3d'; Mark = '#903909'; MarkText = '#fff5e3'; Gray = '#676767'; Link = '#1c5e75' } }) {
        param($Name, $C)
        function Lum([string]$Hex) { $v = foreach ($i in 1, 3, 5) { $x = [Convert]::ToInt32($Hex.Substring($i, 2), 16) / 255; if ($x -le 0.03928) { $x / 12.92 } else { [math]::Pow(($x + 0.055) / 1.055, 2.4) } }; 0.2126 * $v[0] + 0.7152 * $v[1] + 0.0722 * $v[2] }
        $t = Get-ContrastTheme $C; $t.Dark | Should -Be ($Name -ne 'cream')
        foreach ($k in @($Themes.Light.Keys) + @($Themes.Dark.Keys)) { $t.ContainsKey($k) | Should -BeTrue -Because $k }
        $on = 'Paper', 'Side', 'Layer', 'Paper2', 'Paper3', 'Card', 'CardHover', 'Control', 'ControlHover', 'Subtle', 'Flyout', 'AccentSoft', 'GreenSoft', 'AmberSoft', 'RedSoft', 'Glass', 'GlassHi', 'Wash' | Where-Object { $Themes.Light.ContainsKey($_) }
        @($on).Count | Should -BeGreaterThan 5
        $pairs = @(foreach ($b in $on) { foreach ($f in 'Ink', 'Ink2', 'Muted', 'Accent', 'AccentEdge', 'Green', 'Amber', 'Red', 'CardEdge', 'ControlEdge') { , @($f, $b) } }) + , @('AccentInk', 'Accent')
        foreach ($p in $pairs) { $a, $b = (Lum $t[$p[0]]), (Lum $t[$p[1]]) | Sort-Object -Descending; ($a + 0.05) / ($b + 0.05) | Should -BeGreaterThan 4.5 -Because "$($p[0]) on $($p[1])" }
    }
}

Describe 'Turning off' {
    It 'never keeps Windows waiting, and an installer only while something is changing' {
        $src = [Windows.Interop.HwndSource]::new([Windows.Interop.HwndSourceParameters]::new('session-test', 40, 40))
        try {
            $script:Busy = $true; $script:Ended = 0
            [GP.Session]::Watch($src.Handle, [Func[bool]] { $script:Busy }, [Action] { $script:Ended++ }) | Should -BeTrue
            $ask = { param($m, $w, $l) [int][OETest.Msg]::SendMessage($src.Handle, $m, $w, $l) }   # to the window of this test only
            & $ask 0x11 0 0 | Should -Be 1; & $ask 0x11 0 1 | Should -Be 0
            $script:Busy = $false; & $ask 0x11 0 1 | Should -Be 1
            [void](& $ask 0x16 0 0); $script:Ended | Should -Be 0   # another program said no
            [void](& $ask 0x16 1 0); $script:Ended | Should -Be 1
        }
        finally { $src.Dispose() }
    }
    It 'brings back the switches that were moved and not applied, once' {
        $script:PendingFile = Join-Path $TestDrive 'pending.txt'
        $row = { param($id, $was, $now) @{ Tweak = @{ Id = $id }; Applied = $was; Switch = [pscustomobject]@{ IsChecked = $now } } }
        $script:Rows = @{ a = & $row 'a' $true $false; b = & $row 'b' $false $true; c = & $row 'c' $true $true; d = & $row 'd' $null $false }
        function Get-Pending { $script:Rows.a, $script:Rows.b }
        Save-Pending
        foreach ($r in $script:Rows.Values) { $r.Switch.IsChecked = [bool]$r.Applied }
        [IO.File]::AppendAllText($script:PendingFile, "d`r`nnot-a-tweak`r`n")
        Restore-Pending; ('a', 'b', 'c', 'd' | ForEach-Object { $script:Rows[$_].Switch.IsChecked }) -join ' ' | Should -Be 'False True True False'
        $script:PendingFile | Should -Not -Exist
    }
}

Describe 'Screen readers and the keyboard' {
    BeforeAll {
        $script:Win = [Windows.Markup.XamlReader]::Load((New-Object System.Xml.XmlNodeReader $xaml)); $script:Nav = $script:Win.FindName('Nav')
    }
    AfterAll { $script:Win.Close() }
    It 'the menu says the name of each page' {
        $g = [Windows.Controls.Grid]::new(); [Windows.Automation.AutomationProperties]::SetName($g, 'Inicio'); [void]$script:Nav.Items.Add($g)
        $c = $script:Win.Content; $c.Measure([Windows.Size]::new(1300, 800)); $c.Arrange([Windows.Rect]::new(0, 0, 1300, 800)); $c.UpdateLayout()
        [Windows.Automation.Peers.ListBoxAutomationPeer]::new($script:Nav).GetChildren()[0].GetName() | Should -Be 'Inicio'
    }
    It 'Tab goes down the left side as it looks, and the menu is one stop' {
        ('BtnLang', 'SearchBox', 'Nav', 'ProSwitch', 'BtnAdmin', 'BtnTheme', 'BtnSettings' | ForEach-Object { $script:Win.FindName($_).TabIndex }) -join ' ' | Should -Be '1 2 3 4 5 6 7'
        [string][Windows.Input.KeyboardNavigation]::GetTabNavigation($script:Nav) | Should -Be 'Once'
    }
}

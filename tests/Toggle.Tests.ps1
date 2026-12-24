# The switches of the panel listen to Click. The "toggle" action of Narrator and voice control changes them without one: Add-ToggleClick
# raises it. Here with real WPF controls and their automation peers, without a window. Also the loading spinner, on a hidden surface.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase, UIAutomationProvider
    $ast = [Management.Automation.Language.Parser]::ParseFile($CorePath, [ref]$null, [ref]$null)
    $f = $ast.Find({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq 'Add-ToggleClick' }, $true)
    . ([scriptblock]::Create($f.Extent.Text)); Add-ToggleClick
    $f = $ast.Find({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq 'New-Spinner' }, $true)
    . ([scriptblock]::Create($f.Extent.Text))
    function Wait-Queue { [Windows.Threading.Dispatcher]::CurrentDispatcher.Invoke([Action] {}, [Windows.Threading.DispatcherPriority]::ApplicationIdle) }
    function New-Counted { $t = [Windows.Controls.Primitives.ToggleButton]::new(); $t.Tag = 0; $t.Add_Click({ param($src) $src.Tag++ }); $t }
}

Describe 'Switches' {
    It 'the toggle action of a screen reader raises one Click, each time' {
        $t = New-Counted; $peer = [Windows.Automation.Peers.ToggleButtonAutomationPeer]::new($t).GetPattern('Toggle')
        $peer.Toggle(); Wait-Queue; $t.IsChecked | Should -BeTrue; $t.Tag | Should -Be 1
        $peer.Toggle(); Wait-Queue; $t.IsChecked | Should -BeFalse; $t.Tag | Should -Be 2
    }
    It 'a real click still raises only one' {
        $t = New-Counted
        $click = [Windows.Controls.Primitives.ToggleButton].GetMethod('OnClick', [Reflection.BindingFlags]'Instance,NonPublic')
        [void]$click.Invoke($t, @()); Wait-Queue; $t.IsChecked | Should -BeTrue; $t.Tag | Should -Be 1
    }
    It 'our own code changing the switch raises none, also after the user touched it' {
        $t = New-Counted; $t.IsChecked = $true; Wait-Queue; $t.Tag | Should -Be 0
        [Windows.Automation.Peers.ToggleButtonAutomationPeer]::new($t).GetPattern('Toggle').Toggle(); Wait-Queue; $t.Tag | Should -Be 1
        $t.IsChecked = $true; Wait-Queue; $t.Tag | Should -Be 1
        $t.Add_Click({ param($src) $src.IsChecked = $true })   # a handler that refuses the change
        [Windows.Automation.Peers.ToggleButtonAutomationPeer]::new($t).GetPattern('Toggle').Toggle(); Wait-Queue; $t.IsChecked | Should -BeTrue; $t.Tag | Should -Be 2
    }
}

Describe 'Loading spinner' {
    It 'turns while it is on screen and stops its clock when it leaves, so an idle panel draws nothing' {
        $src = [Windows.Interop.HwndSource]::new([Windows.Interop.HwndSourceParameters]::new('spinner-test', 40, 40))
        try {
            $s = New-Spinner 22; $clock = $s.Child.Tag.Clock
            Wait-Queue; [string]$clock.CurrentState | Should -Be 'Stopped'
            $src.RootVisual = $s; Wait-Queue; [string]$clock.CurrentState | Should -Be 'Active'
            Start-Sleep -Milliseconds 200; Wait-Queue; $s.Child.RenderTransform.Angle | Should -BeGreaterThan 0
            $src.RootVisual = $null; Wait-Queue; [string]$clock.CurrentState | Should -Be 'Stopped'
        }
        finally { $src.Dispose() }
    }
}

# One panel at a time (launcher\One.cs), the place where its window opens, and the language of the programs (launcher\Words.cs).
# With other names than the real ones: nothing here reaches a panel that is open on this PC.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    . (Join-Path $AppDir 'Update.ps1')
    Add-Type -AssemblyName WindowsBase, System.Web.Extensions
    $script:Launcher = Join-Path (Split-Path $AppDir -Parent) 'launcher'
    $script:Dll = Join-Path $TestDrive 'one.dll'
    $test = Join-Path $TestDrive 'test.cs'
    [IO.File]::WriteAllText($test, 'public static class W { public static string T(string es) { return Words.T(es); } public static string Code { get { return Words.Code; } } public static bool Rtl { get { return Words.Rtl; } } }')
    $log = & "$env:windir\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:library "/out:$script:Dll" /r:System.Web.Extensions.dll "$script:Launcher\One.cs" "$script:Launcher\Words.cs" $test 2>&1
    if ($LASTEXITCODE) { throw "csc: $log" }
    # the panel of "another process": the same file loaded twice has its own state
    $script:Open = { $a = [Reflection.Assembly]::Load([IO.File]::ReadAllBytes($script:Dll)); $p = $a.GetType('OptiEleven.Panel'); $p::Names = $script:Names; $p::Dir = $script:Dir; $p::Owners.Add([Security.Principal.WindowsIdentity]::GetCurrent().User.Value); $p }
    $ast = [Management.Automation.Language.Parser]::ParseInput([IO.File]::ReadAllText($CorePath, [Text.Encoding]::UTF8), [ref]$null, [ref]$null)
    . ([scriptblock]::Create($ast.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Get-WindowPlace' }, $true).Extent.Text))
}

Describe 'One panel' {
    BeforeEach { $script:Names = "Local\OE-test-$([guid]::NewGuid().ToString('N'))-"; $script:Dir = Join-Path $TestDrive ([guid]::NewGuid().ToString('N')); $script:A = & $script:Open; $script:B = & $script:Open }
    AfterEach { $script:A::Leave(); $script:B::Leave() }
    It 'opens the first, and the second leaves its page to it' -TestCases @{ Admin = $true }, @{ Admin = $false } {
        param($Admin)
        $script:A::Enter('home', $Admin) | Should -BeTrue
        $script:A::Asked() | Should -BeNullOrEmpty
        foreach ($i in 1..5) { $script:B::Enter('cleanup', $Admin) | Should -BeFalse }
        $script:A::Asked() | Should -Be 'cleanup'
        $null -eq $script:A::Asked() | Should -BeTrue   # five clicks are one page
        $script:B::IsOpen($Admin) | Should -BeTrue
        $script:A::Leave()
        $script:B::Enter('home', $Admin) | Should -BeTrue
    }
    It 'has one window even when Windows gave permission to one and not to the other' {
        $script:A::Enter('home', $false) | Should -BeTrue
        $script:B::Enter('home', $true) | Should -BeTrue
        $script:A::Asked() | Should -Be 'exit'   # the one that only shows things closes
        $c = & $script:Open
        $c::Show('disk', $true) | Should -BeTrue
        $script:B::Asked() | Should -Be 'disk'
    }
    It 'does not answer when there is no panel, and takes nothing that is not a page' {
        $script:B::Show('cleanup', $true) | Should -BeFalse; $script:B::IsOpen($false) | Should -BeFalse
        [void]$script:A::Enter('home', $true)
        [void]$script:B::Show('..\x y', $true); $script:A::Asked() | Should -BeExactly ''
    }
    It 'does not trust an event that is not of the administrators' {
        [void]$script:A::Enter('home', $true)
        $script:B::Owners.Clear(); $script:B::Owners.Add('S-1-5-18')
        $script:B::Show('cleanup', $true) | Should -BeFalse
    }
    It 'waits for an update that is putting its files, and only for that' {
        $app = Join-Path $TestDrive 'upd'; New-Item -ItemType Directory -Path $app -Force | Out-Null
        $script:A::ObjectName("$app\", 'helper') | Should -Be (Get-OEMutexName $app 'helper')
        $script:A::Updating($app) | Should -BeFalse
        $m = New-Object Threading.Mutex $false, (Get-OEMutexName $app 'helper')
        try {
            $script:A::Updating($app) | Should -BeFalse   # a mutex alone is not an update
            Set-Content -LiteralPath "$app\.update-helper" -Value x; $script:A::Updating($app) | Should -BeTrue
            (Get-Item -LiteralPath "$app\.update-helper").LastWriteTimeUtc = [DateTime]::UtcNow.AddMinutes(-6); $script:A::Updating($app) | Should -BeFalse
        }
        finally { $m.Dispose() }
    }
}

Describe 'Where the window opens' {
    BeforeAll { $script:Screen = [Windows.Rect]::new(-1920, 0, 3840, 1080); $script:Min = [Windows.Size]::new(900, 500) }
    It 'is maximized the first time, and with a note that is not one' -TestCases @{ T = '' }, @{ T = 'Minimized 1 1 1000 700' }, @{ T = 'Normal 1 1 1000' }, @{ T = 'Normal a b c d' } {
        param($T)
        $p = Get-WindowPlace $T $script:Screen $script:Min; $p.State | Should -Be 'Maximized'; $p.Bounds | Should -BeNullOrEmpty
    }
    It 'is as the user left it, also on the second screen' {
        $p = Get-WindowPlace 'Normal -1800 40 1000 700' $script:Screen $script:Min
        $p.State | Should -Be 'Normal'; "$($p.Bounds.X) $($p.Bounds.Width)" | Should -Be '-1800 1000'
    }
    It 'comes back to the screen when that one is gone, or when it is too small' -TestCases @{ T = 'Normal 2500 40 1000 700' }, @{ T = 'Normal 100 1075 1000 700' }, @{ T = 'Normal 100 -200 1000 700' }, @{ T = 'Normal 0 0 300 200' } {
        param($T)
        $p = Get-WindowPlace $T $script:Screen $script:Min; $p.State | Should -Be 'Normal'; $p.Bounds | Should -BeNullOrEmpty
    }
}

Describe 'The words of the programs' {
    It 'is in the language of Windows, in the one the user chose, or in English' -TestCases @{ Lang = 'fr'; Ui = 'es-ES'; Code = 'fr' }, @{ Lang = ''; Ui = 'es-MX'; Code = 'es' }, @{ Lang = ''; Ui = 'ar-MA'; Code = 'ar' }, @{ Lang = ''; Ui = 'de-DE'; Code = 'en' } {
        param($Lang, $Ui, $Code)
        $ps = [powershell]::Create().AddScript({
            param($Dll, $App, $Lang, $Ui)
            [Threading.Thread]::CurrentThread.CurrentUICulture = $Ui
            $a = [Reflection.Assembly]::Load([IO.File]::ReadAllBytes($Dll)); $w = $a.GetType('Words'); $f = [Reflection.BindingFlags]'Static,NonPublic,Public'
            $w.GetField('Load', $f).SetValue($null, [Func[string, string]] { param($c) try { [IO.File]::ReadAllText("$App\lang\$c.json") } catch { throw } }.GetNewClosure())
            if ($Lang) { $w.GetField('Chosen', $f).SetValue($null, $Lang) } else { $w.GetField('Chosen', $f).SetValue($null, '') }
            $t = $a.GetType('W'); "$($t::Code) $($t::Rtl) $($t::T('Cerrar'))"
        }.ToString()).AddArgument($script:Dll).AddArgument($AppDir).AddArgument($Lang).AddArgument($Ui)
        try { $r = "$($ps.Invoke())" } finally { $ps.Dispose() }
        $word = if ($Code -eq 'es') { 'Cerrar' } else { (Read-CaseSensitiveJson "$AppDir\lang\$Code.json")['strings']['Cerrar'] }
        $r | Should -Be "$Code $($Code -eq 'ar') $word"
    }
}

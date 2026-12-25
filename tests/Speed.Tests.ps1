# Speed changes that must keep the exact behaviour: the new code is taken from OptiEleven.ps1 through the AST
# (nothing else of the script runs) and compared with the code it replaced on the same inputs. No registry, no Appx.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $script:SpeedAst = [Management.Automation.Language.Parser]::ParseFile($CorePath, [ref]$null, [ref]$null)
    $script:SpeedText = [IO.File]::ReadAllText($CorePath, [Text.Encoding]::UTF8)
    function Get-SpeedFunction([string]$Name) {
        $f = $script:SpeedAst.Find({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq $Name }, $true)
        if (-not $f) { throw "OptiEleven.ps1 has no function $Name" }
        $f.Extent.Text
    }
}

Describe 'Get-DebloatPresent (cached package names, loops instead of nested pipelines)' {
    BeforeAll {
        # the package list never comes from the PC here: the cache is filled before every call
        function Get-AppxPackage { throw 'Get-AppxPackage must not run in this test' }
        . ([scriptblock]::Create((Get-SpeedFunction 'Get-AppNames')))
        . ([scriptblock]::Create((Get-SpeedFunction 'Get-DebloatPresent')))
        # the code it replaced, word for word
        function Get-DebloatPresentOld([string[]]$List, [string[]]$names) {
            @($List | Where-Object { $pat = $_; $names | Where-Object { $_ -like $pat } | Select-Object -First 1 })
        }
        $script:Names = @('Microsoft.BingNews', 'microsoft.xboxapp', 'Microsoft.XboxGamingOverlay', 'Clipchamp.Clipchamp', 'Foo[1]', 'A.B', 'MicrosoftTeams')
    }
    It 'gives the same patterns, in the same order, as the old code for <Case>' -ForEach @(
        @{ Case = 'exact names';          List = @('Microsoft.BingNews', 'A.B') }
        @{ Case = 'case and wildcards';   List = @('MICROSOFT.XBOX*', '*clipchamp', 'Microsoft.Xbox?pp') }
        @{ Case = 'nothing installed';    List = @('Nope', 'Nope*') }
        @{ Case = 'escaped brackets';     List = @('Foo`[1`]', 'Foo[1]') }
        @{ Case = 'duplicates kept';      List = @('Microsoft.BingNews', 'Microsoft.BingNews') }
        @{ Case = 'empty list';           List = @() }
    ) {
        $script:AppxNames = $script:Names
        $new = @(Get-DebloatPresent $List)
        $old = @(Get-DebloatPresentOld $List $script:Names)
        ($new -join '|') | Should -BeExactly ($old -join '|')
        $new.Count | Should -Be $old.Count
    }
    It 'reads the list again when it was dropped, and keeps it after' {
        $script:AppxNames = $null
        function Get-AppxPackage { [pscustomobject]@{ Name = 'Microsoft.BingNews' } }
        @(Get-DebloatPresent @('Microsoft.Bing*')) | Should -Be @('Microsoft.Bing*')
        $script:AppxNames | Should -Be @('Microsoft.BingNews')
    }
}

Describe 'Installed-app cache stays honest' {
    It 'Invoke-Tweaks and Remove-AppList drop the cached package list' {
        Get-SpeedFunction 'Invoke-Tweaks' | Should -Match '\$script:AppxNames = \$null'
        Get-SpeedFunction 'Remove-AppList' | Should -Match '\$script:AppxNames = \$null'
    }
    It 'the status check sends the package list under a reserved id the window reads' {
        $script:SpeedText | Should -Match "\[pscustomobject\]@\{ Id = '__appx'; Names = \`$script:AppxNames \}"
        $script:SpeedText | Should -Match "if \(\`$x\.Id -eq '__appx'\) \{ \`$script:AppxNames = @\(\`$x\.Names\) \}"
    }
    It 'no tweak uses the reserved id __appx' {
        foreach ($f in Get-ChildItem -LiteralPath $TweaksDir -Filter '*.tweak.json' -Recurse) {
            (Read-JsonFile $f.FullName).id | Should -Not -Be '__appx'
        }
    }
}

Describe 'Live monitor types load in a fresh PowerShell 5.1 runspace' {
    It 'every file that names [ServiceProcess.*] loads System.ServiceProcess first (5.1 does not load it until Get-Service runs)' {
        $files = @(Get-Item -LiteralPath $CorePath) + @(Get-ChildItem -LiteralPath (Join-Path (Split-Path $CorePath) 'tools') -Filter '*.ps1' -Recurse)
        foreach ($f in $files) {
            $text = [IO.File]::ReadAllText($f.FullName)
            $use = [regex]::Match($text, '\[(System\.)?ServiceProcess\.')
            if (-not $use.Success) { continue }
            $load = [regex]::Match($text, 'Add-Type -AssemblyName System\.ServiceProcess')
            $load.Success | Should -BeTrue -Because "$($f.Name) uses ServiceProcess types"
            $load.Index | Should -BeLessThan $use.Index -Because "$($f.Name) must load the assembly before the first use"
        }
    }
    It 'every file that names [Microsoft.VisualBasic.*] loads Microsoft.VisualBasic first' {
        $files = @(Get-Item -LiteralPath $CorePath) + @(Get-ChildItem -LiteralPath (Join-Path (Split-Path $CorePath) 'tools') -Filter '*.ps1' -Recurse)
        foreach ($f in $files) {
            $text = [IO.File]::ReadAllText($f.FullName)
            $use = [regex]::Match($text, '\[Microsoft\.VisualBasic\.')
            if (-not $use.Success) { continue }
            $load = [regex]::Match($text, 'Add-Type -AssemblyName Microsoft\.VisualBasic')
            $load.Success | Should -BeTrue -Because "$($f.Name) uses Microsoft.VisualBasic types"
            $load.Index | Should -BeLessThan $use.Index -Because "$($f.Name) must load the assembly before the first use"
        }
    }
}

Describe 'Registry reads through .NET keep the provider for every other case' {
    BeforeAll { . ([scriptblock]::Create((Get-SpeedFunction 'Open-RegKey'))) }
    # only paths the fast path refuses: those return before any registry access
    It 'Open-RegKey refuses <Path> so the caller uses the provider' -ForEach @(
        @{ Path = 'Registry::HKEY_CURRENT_USER\Environment' }
        @{ Path = 'HKCR:\Directory' }
        @{ Path = 'HKU:\.DEFAULT' }
        @{ Path = 'HKCU:\Software/Microsoft' }
        @{ Path = 'HKLM:' }
        @{ Path = 'HKLM:\' }
        @{ Path = '' }
    ) {
        $k = Open-RegKey $Path
        $k | Should -BeOfType ([bool])
        $k | Should -BeFalse
    }
    It 'Get-RegState and Get-SvcState still hold their provider code as the fallback' {
        $rs = Get-SpeedFunction 'Get-RegState'
        $rs | Should -Match 'Open-RegKey \$r\.Path'
        $rs | Should -Match 'elseif \(Test-Path -LiteralPath \$r\.Path\) \{\s+\$k = Get-Item -LiteralPath \$r\.Path'
        $rs | Should -Match "GetValue\(\`$r\.Name, \`$null, 'DoNotExpandEnvironmentNames'\)"
        $ss = Get-SpeedFunction 'Get-SvcState'
        $ss | Should -Match 'Open-RegKey \$p'
        $ss | Should -Match '\$k = Get-ItemProperty -LiteralPath \$p'
    }
    It 'the fast path only opens keys read-only' {
        Get-SpeedFunction 'Open-RegKey' | Should -Match '\.OpenSubKey\(\$Matches\[2\]\)'
        Get-SpeedFunction 'Open-RegKey' | Should -Not -Match 'OpenSubKey\([^)]*,'
    }
}

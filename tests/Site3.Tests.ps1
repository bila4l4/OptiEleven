# The page of 3.0 and its one-line command, which wait in site/ until the release. Nothing here downloads or installs.

BeforeAll {
    $RepoRoot = Split-Path $PSScriptRoot -Parent
    $run = [IO.File]::ReadAllText((Join-Path $RepoRoot 'site\run.ps1'))
    $page = Join-Path $TestDrive 'page'
    & (Join-Path $RepoRoot 'tools\build-site.ps1') -Preview $page | Out-Null
    $html = [IO.File]::ReadAllText((Join-Path $page 'index.html'))
    $script = [IO.File]::ReadAllText((Join-Path $page 'assets\site.js'))
    # a retired tweak is only for who has it on, to undo it
    $tweaks = Get-ChildItem (Join-Path $RepoRoot 'OptiEleven\tools\tweaks') -Recurse -Filter '*.tweak.json' |
        ForEach-Object { [IO.File]::ReadAllText($_.FullName) | ConvertFrom-Json } | Where-Object { -not $_.retired }
    # only the functions of the command, without what it does
    $tree = [Management.Automation.Language.Parser]::ParseInput($run, [ref]$null, [ref]$null)
    $name = 'OptiEleven-Setup.exe'
    foreach ($f in $tree.FindAll({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] }, $true)) {
        if ($f.Name -in 'Get-Expected', 'Assert-Setup') { . ([scriptblock]::Create($f.Extent.Text)) }
    }
}

Describe 'The one-line command of 3.0' {
    It 'is plain ASCII, because it is read as text' { $run | Should -Not -Match '[^\x00-\x7F]' }

    It 'takes the hash of the installer and of nothing else' {
        $a = 'a' * 64; $b = 'b' * 64
        Get-Expected "$a  OptiEleven-v3.0.0.zip", "$b  OptiEleven-Setup.exe" | Should -Be $b
        { Get-Expected "$a  OptiEleven-v3.0.0.zip", "$b  Not-OptiEleven-Setup.exe" } | Should -Throw '*no line*'
    }

    It 'refuses an installer that is not the one of the release' {
        $file = Join-Path $TestDrive 'setup.txt'; Set-Content -LiteralPath $file 'one'
        $hash = (Get-FileHash -LiteralPath $file).Hash
        Mock Get-AuthenticodeSignature { [pscustomobject]@{ Status = 'NotSigned' } }
        { Assert-Setup $file $hash } | Should -Not -Throw
        { Assert-Setup $file ('0' * 64) } | Should -Throw '*does not match*'
        Mock Get-AuthenticodeSignature { [pscustomobject]@{ Status = 'HashMismatch' } }
        { Assert-Setup $file $hash } | Should -Throw '*signature*'
    }
}

Describe 'The page of 3.0' {
    It 'is a page and the command at once' {
        $errors = $null
        $tree = [Management.Automation.Language.Parser]::ParseInput($html, [ref]$null, [ref]$errors)
        $errors | Should -BeNullOrEmpty
        # to PowerShell it is only the command
        $tree.EndBlock.Statements.Count | Should -Be 1
        $tree.EndBlock.Statements[0].Extent.Text.Replace("`r`n", "`n") | Should -Be $run.Substring($run.IndexOf('& {')).TrimEnd().Replace("`r`n", "`n")
    }

    It 'has every file that it names, in both languages' {
        $names = [regex]::Matches($html, '(?:src|srcset|href)="((?!https?:|#|data:)[^"]+)"') | ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique
        $names += $names -like '*-en-*' -replace '-en-', '-es-'
        $names.Count | Should -BeGreaterThan 40
        $names | Where-Object { -not (Test-Path -LiteralPath (Join-Path $page $_)) } | Should -BeNullOrEmpty
    }

    It 'says everything in Spanish too' {
        $ids = [regex]::Matches($html, 'data-t(?:-alt|-label)?="(\w+)"') | ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique
        $ids | Where-Object { $script -notmatch "\b${_}: '" } | Should -BeNullOrEmpty
    }

    It 'says the numbers of the app' {
        $html | Should -Match "\b$($tweaks.Count) tweaks"
        $programs = [regex]::Matches([IO.File]::ReadAllText((Join-Path $RepoRoot 'rs\core\src\programs\list.rs')), '(?m)^\s+app\("').Count
        $html | Should -Match "Installs $programs programs"
    }

    It 'leaves the page of today as it is' {
        [IO.File]::ReadAllText((Join-Path $RepoRoot 'docs\index.html')) | Should -Not -Match 'site3\.css'
    }
}

Describe 'The README of 3.0' {
    It 'in <Name> names only what is there' -ForEach @(@{ Name = 'README.md'; Lang = 'en' }, @{ Name = 'README.es.md'; Lang = 'es' }) {
        $text = [IO.File]::ReadAllText((Join-Path $RepoRoot "site\repo\$Name"))
        $names = [regex]::Matches($text, '(?:\]\(|src="|srcset=")(?!https?:|\.\./)([^)"]+)') | ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique
        $names.Count | Should -BeGreaterThan 15
        # the places of the headings, as GitHub writes them
        $titles = [regex]::Matches($text, '(?m)^#+ (.+?)\r?$') | ForEach-Object { '#' + ($_.Groups[1].Value.ToLowerInvariant() -replace "[^\p{L}\p{N} -]" -replace ' ', '-') }
        $names | Where-Object { $_[0] -eq '#' -and $_ -notin $titles } | Should -BeNullOrEmpty
        # where each file will be on the day of the release
        $names | Where-Object { $_[0] -ne '#' } | Where-Object {
            $at = $_ -replace '^docs/screenshots/', 'site/screenshots/'
            -not (Test-Path -LiteralPath (Join-Path $RepoRoot $at))
        } | Should -BeNullOrEmpty
    }

    It 'in <Name> says the numbers and the names of the app' -ForEach @(@{ Name = 'README.md'; Lang = 'en' }, @{ Name = 'README.es.md'; Lang = 'es' }) {
        $text = [IO.File]::ReadAllText((Join-Path $RepoRoot "site\repo\$Name"))
        $text | Should -Match "\b$($tweaks.Count) (tweaks|ajustes)"
        $gone = @($tweaks | Where-Object { -not $_.reversible })
        $text | Should -Match "\*\*$($gone.Count) (tweaks|ajustes)\*\*"
        foreach ($t in $gone) { $text | Should -Match ([regex]::Escape($t.name.$Lang)) }
        $safe = @($tweaks | Where-Object { $_.presets -contains 'recommended' })
        $text | Should -Match "(the|los) $($safe.Count) "
        $safe | Where-Object { $_.risk -ne 'safe' } | Should -BeNullOrEmpty
        $programs = [regex]::Matches([IO.File]::ReadAllText((Join-Path $RepoRoot 'rs\core\src\programs\list.rs')), '(?m)^\s+app\("').Count
        $text | Should -Match "\b$programs (programs|programas)"
    }
}

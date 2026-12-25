# Every constant Spanish text the UI passes to T (directly, or through a helper that calls T) has an English
# translation in lang\en.json, either as an exact string or through a pattern. Editing a Spanish text without
# updating en.json makes this fail and lists the texts. The other languages (fr.json, ar.json) have the same texts and
# patterns as en.json, and also the Spanish texts of the tweaks and of the tools (*.json), which bring their own English.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')

    # commands whose first argument goes through T inside the core
    $script:TCommands = 'T', 'New-Text', 'New-Btn', 'Write-Log', 'New-Section', 'New-Chip'

    $lang = Read-CaseSensitiveJson $LangPath
    $script:Strings = New-Object 'System.Collections.Generic.Dictionary[string,string]' ([StringComparer]::Ordinal)
    foreach ($k in $lang['strings'].Keys) { $script:Strings[$k] = [string]$lang['strings'][$k] }
    $script:Patterns = @(foreach ($p in @($lang['patterns'])) { if ($p -and $p.Count -ge 2) { [regex]::new([string]$p[0]) } })
    $script:Icons = Get-IconNames

    # same lookup as T in OptiEleven.ps1: each line on its own, exact string first, then the patterns
    function Test-Translated([string]$Text) {
        foreach ($line in ($Text -split "`n")) {
            $line = $line.TrimEnd("`r")
            if (-not $line -or $script:Strings.ContainsKey($line)) { continue }
            if (-not @($script:Patterns | Where-Object { $_.IsMatch($line) }).Count) { return $false }
        }
        $true
    }

    $files = @(Get-Item -LiteralPath $CorePath) + @(Get-ChildItem -LiteralPath $ToolsDir -Filter '*.ps1' -Recurse)
    $script:Texts = foreach ($f in $files) {
        $tk = $null; $er = $null
        $ast = [Management.Automation.Language.Parser]::ParseFile($f.FullName, [ref]$tk, [ref]$er)
        $calls = $ast.FindAll({ param($a) $a -is [Management.Automation.Language.CommandAst] -and $script:TCommands -contains $a.GetCommandName() }, $true)
        foreach ($c in $calls) {
            if ($c.CommandElements.Count -lt 2) { continue }
            $arg = $c.CommandElements[1]
            if ($arg -isnot [Management.Automation.Language.StringConstantExpressionAst]) { continue }   # variables, "$x ..." and parameters are not checked
            if ($arg.StringConstantType -eq 'BareWord') { continue }
            $s = $arg.Value
            # no words to translate: only {0:N1} placeholders, units and symbols, or an icon name
            $words = ($s -replace '\{\d+(:[^}]*)?\}', '') -creplace '\b(KB|MB|GB|TB|ms|Hz|MHz|GHz|FPS)\b', ''
            if ($words -notmatch '\p{L}' -or $script:Icons -contains $s) { continue }
            [pscustomobject]@{ Text = $s; Where = "$($f.FullName.Substring($RepoRoot.Length + 1)):$($arg.Extent.StartLineNumber)" }
        }
    }
}

Describe 'English translation' {

    It 'finds the texts to check' {
        @($script:Texts).Count | Should -BeGreaterThan 100
        Test-Translated 'Historial' | Should -BeTrue
        Test-Translated 'historial' | Should -BeFalse   # keys are case-sensitive, like T
        Test-Translated 'Texto que nadie ha traducido' | Should -BeFalse
    }

    It 'no key has a line break: T translates line by line, so it would never be found' {
        $lang = [IO.File]::ReadAllText($LangPath, [Text.Encoding]::UTF8)
        @([regex]::Matches($lang, '(?m)^\s*"(?:[^"\\]|\\.)*?\\n(?:[^"\\]|\\.)*"\s*:') | ForEach-Object Value) | Should -BeNullOrEmpty
    }

    It 'every constant text passed to T, New-Text, New-Btn, New-Section, New-Chip or Write-Log is in en.json' {
        $missing = @($script:Texts | Where-Object { -not (Test-Translated $_.Text) } | Group-Object Text | ForEach-Object {
            "$($_.Name)   [$((@($_.Group | ForEach-Object Where) | Select-Object -First 3) -join ', ')]" })
        if ($missing.Count) { Write-Host "`n$($missing.Count) texts without English:`n  $($missing -join "`n  ")" -ForegroundColor Yellow }
        $missing | Should -BeNullOrEmpty
    }
}

Describe 'The other languages' {
    BeforeAll {
        # what is filled in later: {0:N1}, $1 and @1, and the filters of the file dialogs
        function Get-Holes([string]$Text) { @([regex]::Matches($Text, '\{\d+(:[^}]*)?\}|[$@]\d|\|[^|]*\*\.\w+') | ForEach-Object { $_.Value -replace '^\|[^|]*(?=\*)', '|' } | Sort-Object) -join ' ' }
        $script:ToolTexts = @(foreach ($f in Get-ChildItem -LiteralPath $AppDir -Filter '*.json' -Recurse | Where-Object { $_.Directory.Name -ne 'lang' }) {
            $walk = [Collections.Queue]::new(); $walk.Enqueue((Read-CaseSensitiveJson $f.FullName))
            while ($walk.Count) {
                $x = $walk.Dequeue()
                if ($x -is [Collections.IDictionary]) { foreach ($k in $x.Keys) { if ($k -eq 'es' -and $x[$k] -is [string]) { $x[$k] -split "`r?`n" } elseif ($null -ne $x[$k]) { $walk.Enqueue($x[$k]) } } }
                elseif ($x -is [Collections.IEnumerable] -and $x -isnot [string]) { foreach ($y in $x) { if ($null -ne $y) { $walk.Enqueue($y) } } }
            }
        }) | Where-Object { $_ -match '\p{L}' } | Select-Object -Unique
    }

    It 'has every text of the panel and of the tools: <Code>' -TestCases @{ Code = 'fr'; Name = 'Français' }, @{ Code = 'ar'; Name = 'العربية' } {
        param($Code, $Name)
        $d = Read-CaseSensitiveJson (Join-Path (Split-Path $LangPath) "$Code.json")
        $d['name'] | Should -Be $Name
        $has = New-Object 'System.Collections.Generic.HashSet[string]' ([StringComparer]::Ordinal); foreach ($k in $d['strings'].Keys) { [void]$has.Add($k) }
        $ToolTexts.Count | Should -BeGreaterThan 100
        @($script:Strings.Keys | Where-Object { -not $has.Contains($_) }) | Should -BeNullOrEmpty
        @($ToolTexts | Where-Object { -not $has.Contains($_) }) | Should -BeNullOrEmpty
        @($d['strings'].Keys | Where-Object { -not $d['strings'][$_] -or (Get-Holes $_) -ne (Get-Holes $d['strings'][$_]) }) | Should -BeNullOrEmpty
    }

    It 'has the same patterns, with the same pieces: <Code>' -TestCases @{ Code = 'fr' }, @{ Code = 'ar' } {
        param($Code)
        $en = @((Read-CaseSensitiveJson $LangPath)['patterns']); $d = @((Read-CaseSensitiveJson (Join-Path (Split-Path $LangPath) "$Code.json"))['patterns'])
        @($d | ForEach-Object { $_[0] }) | Should -Be @($en | ForEach-Object { $_[0] })
        for ($i = 0; $i -lt $en.Count; $i++) { Get-Holes $d[$i][1] | Should -Be (Get-Holes $en[$i][1]) -Because $en[$i][0] }
    }
}

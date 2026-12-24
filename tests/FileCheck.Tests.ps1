# "Check a file" tool: the pure helpers (VirusTotal URLs, Defender verdict) and a static safety check.
# Only reads tools/filecheck (tool.ps1 and engine.ps1): the helpers are extracted from their AST and dot-sourced, so no page,
# WPF, MpCmdRun or Defender cmdlet ever runs.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $script:FcPath = Join-Path $ToolsDir 'filecheck\tool.ps1'
    $tk = $null; $er = $null
    $script:FcAst = [Management.Automation.Language.Parser]::ParseFile($script:FcPath, [ref]$tk, [ref]$er)
    if ($er.Count) { throw "tool.ps1 does not parse: $($er[0].Message)" }
    $pure = 'Get-VtFileUrl', 'Get-VtSearchUrl', 'Get-DefenderVerdict', 'Get-DefenderThreatName'
    $engine = [Management.Automation.Language.Parser]::ParseFile((Join-Path $ToolsDir 'filecheck\engine.ps1'), [ref]$tk, [ref]$er)
    $code = @(@($script:FcAst.EndBlock.Statements) + @($engine.EndBlock.Statements) |
        Where-Object { $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $pure -contains $_.Name } |
        ForEach-Object { $_.Extent.Text })
    if ($code.Count -ne $pure.Count) { throw 'tool.ps1 is missing one of the pure helpers' }
    . ([scriptblock]::Create($code -join "`n`n"))

    $script:Hash = 'ab' * 32
    function New-Status([bool]$Enabled, $Mode) { [pscustomobject]@{ AntivirusEnabled = $Enabled; AMRunningMode = $Mode } }
}

Describe 'Get-VtFileUrl' {
    It 'builds the file page for a valid hash' {
        Get-VtFileUrl $Hash | Should -Be "https://www.virustotal.com/gui/file/$Hash"
    }
    It 'lowercases an uppercase hash' {
        Get-VtFileUrl $Hash.ToUpperInvariant() | Should -Be "https://www.virustotal.com/gui/file/$Hash"
    }
    It 'rejects <Name>' -TestCases @(
        @{ Name = '63 characters';     Value = ('a' * 63) }
        @{ Name = '65 characters';     Value = ('a' * 65) }
        @{ Name = 'a non-hex char';    Value = ('a' * 63 + 'g') }
        @{ Name = 'a trailing newline'; Value = ('a' * 64 + "`n") }
        @{ Name = 'a leading space';   Value = (' ' + 'a' * 64) }
        @{ Name = 'an empty string';   Value = '' }
        @{ Name = 'null';              Value = $null }
    ) {
        { Get-VtFileUrl $Value } | Should -Throw
    }
}

Describe 'Get-VtSearchUrl' {
    It 'escapes ? & and non-ASCII, and drops the #fragment' {
        Get-VtSearchUrl 'https://ejemplo.com/a?x=1&y=ñ#frag' |
            Should -Be 'https://www.virustotal.com/gui/search/https%3A%2F%2Fejemplo.com%2Fa%3Fx%3D1%26y%3D%C3%B1'
    }
    It 'drops everything from # on, token included' {
        Get-VtSearchUrl 'example.com/#access_token=secret' | Should -Be 'https://www.virustotal.com/gui/search/example.com%2F'
        Get-VtSearchUrl 'example.com #x y' | Should -Be 'https://www.virustotal.com/gui/search/example.com'
    }
    It 'trims the text' {
        Get-VtSearchUrl "  example.com`r`n" | Should -Be 'https://www.virustotal.com/gui/search/example.com'
    }
    It 'accepts 2048 characters' {
        Get-VtSearchUrl ('a' * 2048) | Should -Be ('https://www.virustotal.com/gui/search/' + 'a' * 2048)
    }
    It 'rejects <Name>' -TestCases @(
        @{ Name = 'an empty string';   Value = '' }
        @{ Name = 'only whitespace';   Value = " `t`n " }
        @{ Name = 'null';              Value = $null }
        @{ Name = '2049 characters';   Value = ('a' * 2049) }
        @{ Name = 'only a fragment';   Value = '#frag' }
        @{ Name = 'an inner space';    Value = 'https://ejemplo.com/a b' }
        @{ Name = 'an inner tab';      Value = "example.com`tother" }
        @{ Name = 'an inner newline';  Value = "example.com`nother.com" }
    ) {
        { Get-VtSearchUrl $Value } | Should -Throw
    }
}

Describe 'Get-DefenderThreatName' {
    It 'reads the threat name from MpCmdRun output' {
        $out = "Scan starting...`r`nScan finished.`r`n<===LIST OF DETECTED THREATS===>`r`n----- Threat information -----`r`nThreat                  : Virus:DOS/EICAR_Test_File`r`nResources               : 1 total`r`n"
        Get-DefenderThreatName $out | Should -Be 'Virus:DOS/EICAR_Test_File'
    }
    It 'returns null when there is no threat line' {
        Get-DefenderThreatName "Scan starting...`nScan finished." | Should -BeNullOrEmpty
        Get-DefenderThreatName $null | Should -BeNullOrEmpty
        Get-DefenderThreatName 'Threat information' | Should -BeNullOrEmpty
    }
}

Describe 'Get-DefenderVerdict' {
    It '<Name> -> <Expected>' -TestCases @(
        # TestCases are built at discovery, before BeforeAll: plain values here, the fake status is made in the It
        @{ Name = 'no status';                 Enabled = $null;  Mode = $null;            Code = 0;     Expected = 'off' }
        @{ Name = 'antivirus disabled';        Enabled = $false; Mode = 'Normal';         Code = 0;     Expected = 'off' }
        @{ Name = 'Passive Mode';              Enabled = $true;  Mode = 'Passive Mode';   Code = 0;     Expected = 'off' }
        @{ Name = 'EDR Block Mode';            Enabled = $true;  Mode = 'EDR Block Mode'; Code = 0;     Expected = 'off' }
        @{ Name = 'exit 0';                    Enabled = $true;  Mode = 'Normal';         Code = 0;     Expected = 'clean' }
        @{ Name = 'exit 0, no AMRunningMode';  Enabled = $true;  Mode = $null;            Code = 0;     Expected = 'clean' }
        @{ Name = 'exit 2';                    Enabled = $true;  Mode = 'Normal';         Code = 2;     Expected = 'threat' }
        @{ Name = 'null exit code';            Enabled = $true;  Mode = 'Normal';         Code = $null; Expected = 'error' }
        @{ Name = 'unknown exit code';         Enabled = $true;  Mode = 'Normal';         Code = 1;     Expected = 'error' }
        @{ Name = 'negative exit code';        Enabled = $true;  Mode = 'Normal';         Code = -2147024891; Expected = 'error' }
    ) {
        $status = if ($null -ne $Enabled) { New-Status $Enabled $Mode }
        Get-DefenderVerdict $status $Code | Should -Be $Expected
    }
    It 'exit 2 with "CmdTool: Failed with hr" and no threat name is an error, not a threat' {
        $out = "Scan starting...`r`nCmdTool: Failed with hr = 0x80508023. Check C:\Users\x\AppData\Local\Temp\MpCmdRun.log for more information`r`n"
        Get-DefenderVerdict (New-Status $true 'Normal') 2 $out | Should -Be 'error'
    }
    It 'exit 2 with a threat name is a threat even if a failure is also reported' {
        $out = "Threat                  : Virus:DOS/EICAR_Test_File`r`nCmdTool: Failed with hr = 0x80508023`r`n"
        Get-DefenderVerdict (New-Status $true 'Normal') 2 $out | Should -Be 'threat'
    }
    It 'German output: threat, with its name found by its shape' {
        $out = "Scan wird gestartet...`r`nScan beendet.`r`n<===LISTE DER ERKANNTEN BEDROHUNGEN===>`r`n----- Bedrohungsinformationen -----`r`nBedrohung               : Virus:DOS/EICAR_Test_File`r`nRessourcen              : 1 insgesamt`r`n    Datei               : C:\Users\Test\Downloads\eicar.com`r`n"
        Get-DefenderVerdict (New-Status $true 'Normal') 2 $out | Should -Be 'threat'
        Get-DefenderThreatName $out | Should -Be 'Virus:DOS/EICAR_Test_File'
    }
    It 'finds no threat name in a failure line, a path or a link' {
        Get-DefenderThreatName "CmdTool: Failed with hr = 0x80508023. Check C:\Users\x\MpCmdRun.log" | Should -BeNullOrEmpty
        Get-DefenderThreatName "Datei: C:/Users/x/a.exe https://example.com/a" | Should -BeNullOrEmpty
    }
}

Describe 'tool.ps1 static safety' {
    It 'every -Scan also passes -DisableRemediation' {
        $scans = @($FcAst.FindAll({ param($n)
            $n -is [Management.Automation.Language.CommandAst] -and
            @($n.CommandElements | Where-Object { $_ -is [Management.Automation.Language.CommandParameterAst] -and $_.ParameterName -eq 'Scan' }).Count
        }, $true))
        $scans.Count | Should -BeGreaterThan 0
        $bad = @($scans | Where-Object { -not @($_.CommandElements | Where-Object {
            $_ -is [Management.Automation.Language.CommandParameterAst] -and $_.ParameterName -eq 'DisableRemediation' }).Count })
        $bad.Extent.Text | Should -BeNullOrEmpty
    }
    It 'calls no Confirm-Admin and no Defender cmdlet that changes anything' {
        $names = @($FcAst.FindAll({ param($n) $n -is [Management.Automation.Language.CommandAst] }, $true) | ForEach-Object { $_.GetCommandName() })
        $names | Where-Object { $_ -in 'Confirm-Admin', 'Start-MpScan', 'Remove-MpThreat', 'Set-MpPreference', 'Add-MpPreference' } | Should -BeNullOrEmpty
    }
}

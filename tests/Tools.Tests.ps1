# Static checks of the booster, repair, network and home tools for the bug hunt findings (BH-6, 7, 12, 13, 21, 23).
# The files are only parsed: no window, no services, no network, nothing runs.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    function Get-ToolFunction([string]$Tool, [string]$Name, [string]$File = 'tool.ps1') {
        $tk = $null; $er = $null
        $ast = [Management.Automation.Language.Parser]::ParseFile((Join-Path $ToolsDir "$Tool\$File"), [ref]$tk, [ref]$er)
        if ($er.Count) { throw "$Tool\$File does not parse" }
        $f = $ast.Find({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq $Name }, $true)
        if (-not $f) { throw "$Tool\$File has no $Name" }
        $f
    }
    $lang = Read-CaseSensitiveJson $LangPath
    $script:Strings = $lang['strings']
}

Describe 'Booster' {

    It 'Start-BoostSession writes boost.json before stopping anything and again in a finally (BH-7)' {
        $f = Get-ToolFunction 'booster' 'Start-BoostSession' 'engine.ps1'
        $text = $f.Extent.Text
        $text.IndexOf('Save-BoostState') | Should -BeLessThan $text.IndexOf('Stop-Process')
        $text.IndexOf('Save-BoostState $closed @($paused') | Should -BeLessThan $text.IndexOf('Stop-Service')
        $try = $f.Find({ param($a) $a -is [Management.Automation.Language.TryStatementAst] -and $a.Finally }, $true)
        $try.Finally.Extent.Text | Should -Match 'Save-BoostState'
        $try.Body.Extent.Text | Should -Match '\$overlay = Get-OverlayGuid'   # inside the try, not before it
    }

    It 'Stop-BoostSession reports what it could not restore, keeps it in boost.json and does not say "como estaba" (BH-6)' {
        $f = Get-ToolFunction 'booster' 'Stop-BoostSession' 'engine.ps1'
        $f.Extent.Text | Should -Not -Match 'Start-Service[^\r\n;]*-ErrorAction SilentlyContinue'
        @($f.FindAll({ param($a) $a -is [Management.Automation.Language.CatchClauseAst] -and $a.Body.Statements.Count -eq 0 }, $true)).Count | Should -Be 0
        $f.Extent.Text | Should -Match 'if \(\$left -or \$ovLeft\) \{\s*\r?\n\s*Save-BoostState'
    }
}

Describe 'Repair' {

    BeforeAll {
        $script:RepairText = [IO.File]::ReadAllText((Join-Path $ToolsDir 'repair\tool.ps1'), [Text.Encoding]::UTF8)
    }

    It 'the Windows Update reset never renames in silence, and says "Listo" only if it worked (BH-13)' {
        $script:RepairText | Should -Not -Match 'Rename-Item[^\r\n"]*SilentlyContinue'
        $script:RepairText | Should -Not -Match 'Remove-Item[^\r\n]*SoftwareDistribution\.old'
        $script:RepairText | Should -Match "if \(``\`$ok\) \{ Write-Host 'Listo\."
    }

    It 'the console texts are in English too: every Write-Host text of the repairs is in en.json (BH-23)' {
        $defs = $script:RepairText.Substring(0, $script:RepairText.IndexOf('# What the console runs'))   # the $RepairDefs table
        $texts = @([regex]::Matches($defs,"Write-Host '((?:[^'>]|'')+)'") | ForEach-Object { $_.Groups[1].Value -replace "''", "'" } | Where-Object { $_ -match '\p{L}' } | Select-Object -Unique)
        $texts.Count | Should -BeGreaterThan 2
        @($texts | Where-Object { -not $script:Strings.ContainsKey($_) }) | Should -BeNullOrEmpty
        (Get-ToolFunction 'repair' 'Get-ConsoleScript').Extent.Text | Should -Match '\(T \$Title\)'
    }

    Context 'administrator rights of the console' {
        BeforeAll {
            function T($x) { $x }
            . ([scriptblock]::Create((Get-ToolFunction 'repair' 'Get-ConsoleScript').Extent.Text))
            . ([scriptblock]::Create($script:RepairText.Substring(0, $script:RepairText.IndexOf('# What the console runs'))))   # $RepairDefs: a table, nothing runs
            $script:Elevated = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
        }
        It 'every repair of the system opens an elevated console; the ones of the user do not' {
            @($RepairDefs | Where-Object { -not $_.Admin } | ForEach-Object { $_.Name }) | Should -Be @('Reparar la Microsoft Store', 'Reconstruir la caché de iconos', 'Informe de la batería')
            $sys = 'DISM|sfc |chkdsk|netsh|Stop-Service|Start-Service'
            foreach ($d in $RepairDefs) { [bool]$d.Admin | Should -Be ([bool]("$($d.Run)" -match $sys)) -Because $d.Name }
            $f = (Get-ToolFunction 'repair' 'Start-ConsoleTask').Extent.Text
            $f | Should -Match "if \(\`$Admin\) \{ \`$verb\.Verb = 'RunAs' \}"
            $f | Should -Match '1223'
        }
        It 'the console of every repair parses, and Explorer is never left elevated' {
            foreach ($d in $RepairDefs) {
                $tk = $null; $er = $null
                [void][Management.Automation.Language.Parser]::ParseInput((Get-ConsoleScript $d.Name $d.Run $d.Admin), [ref]$tk, [ref]$er)
                $er.Count | Should -Be 0 -Because $d.Name
            }
            "$(($RepairDefs | Where-Object { $_.Name -like '*iconos*' }).Run)" | Should -Match 'runas /trustlevel:0x20000 explorer\.exe'
        }
        It 'a console that needs administrator rights and lacks them runs nothing and says so' {
            $run = { param($Admin) $x = (Get-ConsoleScript 'Test' @("Write-Output 'RAN'") $Admin) -replace 'Read-Host \| Out-Null', ''
                     (& "$PSHOME\powershell.exe" -NoProfile -OutputFormat Text -EncodedCommand ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($x))) 2>$null) -join "`n" }
            $out = & $run $true
            if ($script:Elevated) { $out | Should -Match '(?m)^RAN' } else { $out | Should -Not -Match '(?m)^RAN'; $out | Should -Match 'no se ha hecho nada' }
            & $run $false | Should -Match '(?m)^RAN'
        }
    }
}

Describe 'Network and Home' {

    It 'flushing the DNS cache looks at ipconfig''s exit code before saying it worked (BH-21)' {
        $net = [IO.File]::ReadAllText((Join-Path $ToolsDir 'network\tool.ps1'), [Text.Encoding]::UTF8)
        $net | Should -Match "ipconfig /flushdns 2>&1\s*\r?\n[^\r\n]*\r?\n\s*if \(\`$LASTEXITCODE -eq 0\) \{ Write-Log 'Caché DNS vaciada\.' 'OK' \}"
        (Get-ToolFunction 'booster' 'Invoke-FreeMemory' 'engine.ps1').Extent.Text | Should -Match '\$dnsOk = \(\$LASTEXITCODE -eq 0\)'
    }

    It 'changing the DNS keeps the servers it had in the log and the history (BH-12)' {
        $f = (Get-ToolFunction 'network' 'Set-DnsServers' 'engine.ps1').Extent.Text
        $f | Should -Match 'Write-Log "DNS anterior en'
        $f | Should -Match "Add-History 'network' 'dns' [^\r\n]*-Changes \`$chg"
    }
}

Describe 'Tools do not step on each other' {
    It 'no two tools write the same $script: variable, except the ones made to be shared' {
        # all the tools run in one scope: with the same name, the page opened last would take over the button of the other
        $shared = 'PageSearch', 'CleanPending', 'CrPrefill', 'UnShowCopies'
        $owner = @{}
        foreach ($f in Get-ChildItem $ToolsDir -Recurse -Filter *.ps1) {
            $tool = $f.Directory.Name
            foreach ($m in [regex]::Matches([IO.File]::ReadAllText($f.FullName), '\$script:(\w+)\s*\+?=')) {
                $n = $m.Groups[1].Value.ToLowerInvariant()
                if (-not $owner[$n]) { $owner[$n] = @{} }; $owner[$n][$tool] = 1
            }
        }
        $both = @($owner.Keys | Where-Object { $owner[$_].Count -gt 1 -and $shared -notcontains $_ } | ForEach-Object { "$_ ($($owner[$_].Keys -join ', '))" })
        $both | Should -BeNullOrEmpty
        $owner.Count | Should -BeGreaterThan 50
    }
}

Describe 'Lag test' {
    BeforeAll {
        function T([string]$Text) { $Text }
        foreach ($f in 'Get-LagStats', 'Get-LagVerdict', 'Get-LagLine') { . ([scriptblock]::Create((Get-ToolFunction 'network' $f).Extent.Text)) }
        function New-Times([int]$Good, [int]$Lost, [double]$Ms = 10) { [double[]](@(1..$Good | ForEach-Object { $Ms }) + @(for ($i = 0; $i -lt $Lost; $i++) { -1 })) }
        $script:Fine = Get-LagStats (New-Times 100 0); $script:Cut = Get-LagStats (New-Times 95 5); $script:Mute = Get-LagStats ([double[]](@(-1) * 20))
    }
    It 'counts what was lost, and one in a hundred is chance' {
        $script:Cut.Loss | Should -Be 5; $script:Cut.Bad | Should -BeTrue
        (Get-LagStats (New-Times 99 1)).Bad | Should -BeFalse
        $script:Fine.Ping | Should -Be 10; $script:Fine.Bad | Should -BeFalse
    }
    It 'a tenth of slow pings is bad, a single one is not' {
        (Get-LagStats ([double[]](@(10) * 90 + @(80) * 10))).Bad | Should -BeTrue
        (Get-LagStats ([double[]](@(10) * 99 + @(400)))).Bad | Should -BeFalse
    }
    It 'nothing answers, or nothing was sent' {
        $script:Mute.Answers | Should -Be 0; $script:Mute.Loss | Should -Be 100
        (Get-LagStats @()).Sent | Should -Be 0
        Get-LagLine 'Router' $script:Mute | Should -Be 'Router: sin respuesta'
    }
    It 'says where: <Case>' -ForEach @(
        @{ Case = 'all fine'; R = 'Fine'; N = 'Fine'; Wifi = $true; Say = 'estable' }
        @{ Case = 'a router slow to answer pings, with the internet fine, is not a problem'; R = 'Cut'; N = 'Fine'; Wifi = $true; Say = 'estable' }
        @{ Case = 'home, Wi-Fi'; R = 'Cut'; N = 'Cut'; Wifi = $true; Say = 'Wi-Fi' }
        @{ Case = 'home, cable'; R = 'Cut'; N = 'Cut'; Wifi = $false; Say = 'otro cable' }
        @{ Case = 'the provider'; R = 'Fine'; N = 'Cut'; Wifi = $true; Say = 'operador' }
        @{ Case = 'a router that never answers'; R = 'Mute'; N = 'Cut'; Wifi = $true; Say = 'no se puede saber' }
        @{ Case = 'no internet'; R = 'Fine'; N = 'Mute'; Wifi = $true; Say = 'internet no' }
        @{ Case = 'no connection'; R = 'Mute'; N = 'Mute'; Wifi = $true; Say = 'No responde nadie' }
    ) { (Get-LagVerdict (Get-Variable $R -Scope Script -ValueOnly) (Get-Variable $N -Scope Script -ValueOnly) $Wifi).Text | Should -Match $Say }
}

Describe 'Home: tweaks undone by Windows' {
    It 'marks only the ones that were applied with the panel and are off now' {
        . ([scriptblock]::Create((Get-ToolFunction 'home' 'Select-OutsideTweaks').Extent.Text))
        function Get-Backup($Id) { if ($Id -ne 'never') { @{ Time = 'x' } } }
        function Update-Pending { }
        function Select-NavKey($Key) { $script:Went = $Key }
        $script:Rows = @{}
        foreach ($x in @(@('undone', $false), @('on', $true), @('never', $false), @('unknown', $null))) { $script:Rows[$x[0]] = [pscustomobject]@{ Applied = $x[1]; Tweak = [pscustomobject]@{ Id = $x[0] }; Switch = [pscustomobject]@{ IsChecked = [bool]$x[1] } } }
        Select-OutsideTweaks
        (@($script:Rows.Keys | Where-Object { $script:Rows[$_].Switch.IsChecked } | Sort-Object) -join ',') | Should -Be 'on,undone'
        $script:Went | Should -Be 'all'
    }
}

Describe 'Speed test: ping while the connection is busy' {
    BeforeAll {
        function T($s) { $s }
        . ([scriptblock]::Create((Get-ToolFunction 'network' 'Get-BusyPingText').Extent.Text))
    }
    It 'says nothing without a measurement' { Get-BusyPingText 10 $null | Should -Be ''; Get-BusyPingText $null 10 | Should -Be '' }
    It 'compares with the idle ping' {
        Get-BusyPingText 20 15 | Should -Match '15 ms \(\+0\)\. Bien'
        Get-BusyPingText 20 50 | Should -Match '\(\+30\)\. Sube un poco'
        Get-BusyPingText 20 80 | Should -Match '\(\+60\)\. Sube mucho'
    }
}

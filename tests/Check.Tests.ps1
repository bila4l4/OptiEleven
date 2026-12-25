# Check my PC: the limits (a plan can only carry what is in the closed list, checked again before it is used), what is found from made-up
# data, and the optional AI against a server of this PC. No Defender command, no cleaning and no change of the real startup ever runs.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    foreach ($f in 'filecheck\engine.ps1', 'check\engine.ps1', 'check\ai.ps1') { . (Join-Path $ToolsDir $f) }
    function T([string]$x) { $x }
    function Format-Size([double]$b) { '{0:N0} MB' -f ($b / 1MB) }
    function Set-JobStage([string]$Text, [double]$Fraction) {}
    function Write-Log([string]$Msg, [string]$Level) { $script:Log += "$Level $Msg" }
    function Add-History { $script:Hist += , $args }
    # everything that would touch the PC, replaced
    function Get-StartupEntries { $script:Entries }
    function Set-StartupApproved($Key, $Name, $On) { $script:Did += "startup $Key $Name $On" }
    function Set-MpPreference { $script:Did += 'preference' }
    function Update-MpSignature { $script:Did += 'signature' }
    function Start-MpScan { $script:Did += 'scan' }
    function Remove-MpThreat { $script:Did += 'remove' }
    function Get-MpThreat { }
    function Get-MpComputerStatus { [pscustomobject]@{ AntivirusEnabled = $true; AMRunningMode = 'Normal'; RealTimeProtectionEnabled = $true } }
    function Get-CleanWork { $script:Did += 'clean'; @{ A = 0; P = @{ Bytes = [double]5MB; Notes = @() } } }
    function Invoke-TweakChanges($Apply, $Revert) { $script:Did += "tweaks $($Apply -join '+') / $($Revert -join '+')"; [pscustomobject]@{ Reboot = $true; Fails = 0 } }
    $script:CleanJobWork = {}; $script:CleanItems = @(@{ Id = 'a'; On = $true })
    $script:Tweaks = @([pscustomobject]@{ Id = 'good'; Presets = @('R'); Irreversible = $false }, [pscustomobject]@{ Id = 'risky'; Presets = @('A'); Irreversible = $false }, [pscustomobject]@{ Id = 'forever'; Presets = @('R'); Irreversible = $true })
    function New-Scan { @{ Failed = @(); Defender = @{ On = $true; RealTime = $true; Signatures = 0; Scan = 0; Threats = @(); Other = '' }; Odd = @(); Startup = @(); Junk = 1MB; Crashes = [pscustomobject]@{ Events = @() }; Free = 200GB; Size = 400GB; Disks = @(); Days = 1 } }
}

Describe 'The limits of a plan' {
    BeforeEach { $script:Did = @(); $script:Log = @(); $script:Hist = @(); $script:Entries = @([pscustomobject]@{ Name = 'Player'; Command = 'C:\p\p.exe'; Approved = 'HKCU:\ok'; Enabled = $true }) }
    It 'does nothing that is not in the list, whatever the plan says' {
        $bad = @(@{ Id = 'run'; Command = 'calc.exe' }, @{ Id = 'CLEAN' }, @{ Id = 'defender-off' }, @{ Id = '' }, 'Remove-Item C:\', $null)
        @(Invoke-CheckPlan $bad).Count | Should -Be 0
        $script:Did.Count | Should -Be 0
        ($script:Log -match 'defender-off').Count | Should -Be 1
    }
    It 'turns off only a startup program that Windows has now, and only that one' {
        $r = @(Invoke-CheckPlan @(@{ Id = 'startup'; Approved = 'HKLM:\SYSTEM\other'; Name = 'Player' }, @{ Id = 'startup'; Approved = 'HKCU:\ok'; Name = 'Nothing' }, @{ Id = 'startup'; Approved = 'HKCU:\ok'; Name = 'Player' }))
        @($r | ForEach-Object Ok) | Should -Be @($false, $false, $true)
        $script:Did | Should -Be @('startup HKCU:\ok Player False')
        $script:Hist.Count | Should -Be 1
    }
    It 'applies only recommended tweaks that have undo' {
        $r = @(Invoke-CheckPlan @(@{ Id = 'tweaks'; Tweaks = @('good', 'risky', 'forever', 'made-up') }))
        $script:Did | Should -Be @('tweaks good / '); $r[0].Value | Should -Be 1; $r[0].Reboot | Should -BeTrue
    }
    It 'runs in its own order, with the long scan last, and goes on after a failure' {
        function Update-MpSignature { throw 'no internet' }
        $r = (Invoke-CheckAll @(@{ Id = 'defender-scan' }, @{ Id = 'clean' }, @{ Id = 'defender-update' })).Steps
        @($r | ForEach-Object Id) | Should -Be @('defender-update', 'clean', 'defender-scan')
        @($r | ForEach-Object Ok) | Should -Be @($false, $true, $true); $r[0].Error | Should -Match 'no internet'
        $script:Did | Should -Be @('clean', 'scan')
    }
    It 'has no command that turns a protection off or deletes a file by itself' {
        $code = [IO.File]::ReadAllText((Join-Path $ToolsDir 'check\engine.ps1'))
        $code | Should -Not -Match 'DisableRealtimeMonitoring \$true|Add-MpPreference|ExclusionPath|Remove-Item|\]::Delete|Invoke-Expression|\biex\b|Start-Process'
        [IO.File]::ReadAllText((Join-Path $ToolsDir 'check\ai.ps1')) | Should -Not -Match 'Invoke-CheckPlan|Start-PanelJob|Invoke-Expression|\biex\b|Start-Process|tools\s*='
    }
}

Describe 'What is found' {
    It 'a healthy PC has nothing marked' {
        $f = @(Get-CheckFindings (New-Scan) @() @())
        @($f | Where-Object On).Count | Should -Be 0
        @($f | Where-Object Kind -eq 'ok' | ForEach-Object Key) | Should -Be @('no-threats', 'no-odd', 'no-junk', 'no-crashes')
    }
    It 'a virus, protection off, old definitions and junk are marked; startup programs are not' {
        $s = New-Scan; $s.Defender.Threats = @('Virus:Test'); $s.Defender.Signatures = 9; $s.Junk = 3GB; Set-Content -LiteralPath "$TestDrive\player.exe" -Value x
        $s.Startup = @([pscustomobject]@{ Name = 'Player'; Command = "$TestDrive\player.exe"; Approved = 'k'; Enabled = $true }, [pscustomobject]@{ Name = 'Gone'; Command = "$env:SystemRoot\..\nothing-here\p.exe"; Approved = 'k'; Enabled = $true }, [pscustomobject]@{ Name = 'Security'; Command = '%windir%\system32\SecurityHealthSystray.exe'; Approved = 'k'; Enabled = $true }, [pscustomobject]@{ Name = 'Shell'; Command = '"C:\Program Files\PowerShell\x" -a'; Approved = 'k'; Enabled = $false })
        $f = @(Get-CheckFindings $s @([pscustomobject]@{ Id = 'good'; Name = 'Good' }) @())
        @($f | Where-Object On | ForEach-Object Key) | Should -Be @('threats', 'defender-update', 'junk', 'tweaks', 'startup:Gone')   # a program that is no longer there is marked
        @($f | Where-Object Key -like 'startup:*' | ForEach-Object Key) | Should -Be @('startup:Player', 'startup:Gone')   # a part of Windows is not offered
        $s.Defender.Threats = @(); $s.Defender.RealTime = $false
        @(Get-CheckFindings $s @() @() | Where-Object Level -eq 'bad' | ForEach-Object Key) | Should -Be @('defender-on')
        $s.Defender.Other = 'Other AV'; @(Get-CheckFindings $s @() @() | Where-Object Key -like 'defender*').Count | Should -Be 0
    }
    It 'says whether memory integrity is on, never offers to change it, and says nothing when Windows does not' {
        $s = New-Scan; $s.Integrity = $true; (Get-CheckFindings $s @() @() | Where-Object Key -eq 'memory-integrity').Kind | Should -Be 'ok'
        $s.Integrity = $false; $f = Get-CheckFindings $s @() @() | Where-Object Key -eq 'memory-integrity'; $f.Kind | Should -Be 'info'; $f.Plan | Should -BeNullOrEmpty; $f.Text | Should -Match 'Aislamiento del núcleo'
        $CheckActions -match 'integrity' | Should -BeNullOrEmpty
    }
    It 'reads the program out of a startup command' {
        Get-CommandPath '"C:\a b\c.exe" -x' | Should -Be 'C:\a b\c.exe'
        Get-CommandPath 'C:\a b\c.exe -x "y.exe"' | Should -Be 'C:\a b\c.exe'
        Get-CommandPath '%SystemRoot%\x.exe' | Should -Be "$env:SystemRoot\x.exe"
        Get-CommandPath 'something' | Should -Be ''
    }
    It 'tells odd files by name and place, and leaves the normal ones alone' {
        $d = Join-Path $TestDrive 'odd'; foreach ($x in 'down', 'temp', 'loose', 'desk') { New-Item -ItemType Directory -Path "$d\$x" -Force | Out-Null }
        foreach ($x in 'down\bill.pdf.exe', 'down\setup.exe', 'desk\photo.jpg   .scr', 'desk\notes.txt', 'loose\helper.exe', 'loose\data.json', 'temp\svchost.exe', 'temp\old.exe', 'temp\run.exe') { Set-Content -LiteralPath "$d\$x" -Value x }
        $in = @{ Temp = @("$d\temp"); Downloads = "$d\down"; Loose = @("$d\loose"); Shown = @("$d\desk"); Windows = $env:SystemRoot }
        $r = @{}; foreach ($o in Get-OddFiles @([pscustomobject]@{ Command = "`"$d\temp\old.exe`" -q"; Enabled = $true }) @("$d\temp\svchost.exe", "$d\temp\run.exe", "$env:SystemRoot\System32\svchost.exe") $in) { $r[[IO.Path]::GetFileName($o.Path)] = $o.Why }
        $r.Count | Should -Be 6
        $r['bill.pdf.exe'] | Should -Be 'fake'; $r['photo.jpg   .scr'] | Should -Be 'fake'; $r['helper.exe'] | Should -Be 'loose'
        $r['svchost.exe'] | Should -Be 'system'; $r['old.exe'] | Should -Be 'start'; $r['run.exe'] | Should -Be 'running'
    }
}

Describe 'The optional AI' {
    BeforeAll {
        $script:Port = 20000 + (Get-Random -Maximum 20000)
        # answers what the test asks for and keeps what it got
        $script:Srv = [powershell]::Create().AddScript({
            param($Port, $Box)
            $l = [Net.HttpListener]::new(); $l.Prefixes.Add("http://127.0.0.1:$Port/"); $l.Start(); $Box.Up = $true
            while ($true) {
                $c = $l.GetContext(); $rd = [IO.StreamReader]::new($c.Request.InputStream, [Text.Encoding]::UTF8)
                $Box.Body = $rd.ReadToEnd(); $Box.Key = $c.Request.Headers['x-api-key']; $Box.Version = $c.Request.Headers['anthropic-version']; $Box.Beta = $c.Request.Headers['anthropic-beta']; $Box.Hits++
                $c.Response.StatusCode = $Box.Code; if ($Box.Code -eq 302) { $c.Response.RedirectLocation = "http://127.0.0.1:$Port/elsewhere" }
                $c.Response.ContentType = 'application/json'; $b = [Text.Encoding]::UTF8.GetBytes($Box.Reply); $c.Response.OutputStream.Write($b, 0, $b.Length); $c.Response.Close()
                if ($Box.Stop) { $l.Stop(); return }
            }
        })
        $script:Box = [hashtable]::Synchronized(@{ Code = 200; Reply = '{}'; Hits = 0; Stop = $false; Up = $false })
        [void]$script:Srv.AddArgument($script:Port).AddArgument($script:Box); $script:Run = $script:Srv.BeginInvoke()
        for ($i = 0; $i -lt 100 -and -not $script:Box.Up; $i++) { Start-Sleep -Milliseconds 50 }
        $script:Key = ConvertTo-SecureString 'test-key-0123456789' -AsPlainText -Force
        $script:Found = @([pscustomobject]@{ Key = 'junk'; Kind = 'fix'; Level = ''; Title = 'Basura'; Text = 'x'; On = $true }, [pscustomobject]@{ Key = 'space'; Kind = 'info'; Level = 'warn'; Title = "C:\Users\$env:USERNAME\cosas"; Text = $env:COMPUTERNAME; On = $false })
        function Ask([int]$Code, [string]$Reply, [string]$Model = 'claude-opus-5-6') {
            $script:Box.Code = $Code; $script:Box.Reply = $Reply
            & $AiAsk @{ Url = "http://127.0.0.1:$($script:Port)/v1/messages"; Key = $script:Key; Body = (Get-AiBody $Model (Get-AiReport $script:Found @() '¿Qué pasa?' 'Spanish')) }
        }
    }
    AfterAll { $script:Box.Stop = $true; try { [void](Ask 200 '{}') } catch {}; $script:Srv.Dispose() }
    It 'keeps the key encrypted and reads it back; a damaged file counts as no key' {
        $f = Join-Path $TestDrive 'k\ai.key'; Save-AiKey $script:Key $f
        [IO.File]::ReadAllText($f) | Should -Not -Match 'test-key'
        [Net.NetworkCredential]::new('', (Get-AiKey $f)).Password | Should -Be 'test-key-0123456789'
        Set-Content -LiteralPath $f -Value 'zz'; Get-AiKey $f | Should -BeNullOrEmpty
    }
    It 'sends the report without the name of the user or of the PC, and takes the text of the answer' {
        $r = Ask 200 '{"stop_reason":"end_turn","content":[{"type":"thinking","thinking":""},{"type":"text","text":"Está bien, ñ"}]}'
        $r.Ok | Should -BeTrue; $r.Text | Should -Be 'Está bien, ñ'
        $script:Box.Key | Should -Be 'test-key-0123456789'; $script:Box.Version | Should -Be '2026-10-21'; $script:Box.Beta | Should -Match 'fallback'
        $b = $script:Box.Body | ConvertFrom-Json; $b.model | Should -Be 'claude-opus-5-6'; $b.fallbacks | Should -Be 'default'; $b.tools | Should -BeNullOrEmpty
        $sent = $b.messages[0].content; $sent | Should -Match 'Qué pasa'
        foreach ($n in $env:USERNAME, $env:COMPUTERNAME) { ($sent | ConvertFrom-Json).findings | ConvertTo-Json | Should -Not -Match "(?<!\w)$([regex]::Escape($n))(?!\w)" }
        [void](Ask 200 '{}' 'claude-haiku-5-5'); $script:Box.Beta | Should -BeNullOrEmpty; $script:Box.Body | Should -Not -Match '"fallbacks"'
    }
    It 'says why it failed and does not take the key anywhere else' {
        (Ask 401 '{"error":{"message":"invalid x-api-key"}}').Why | Should -Be 'key'
        (Ask 400 '{"error":{"message":"Your credit balance is too low"}}').Why | Should -Be 'credit'
        (Ask 529 '{}').Why | Should -Be 'busy'
        (Ask 200 '{"stop_reason":"refusal","content":[]}').Why | Should -Be 'refusal'
        (Ask 200 '{"stop_reason":"max_tokens","content":[{"type":"text","text":"{"}]}').Ok | Should -BeFalse
        $n = $script:Box.Hits; (Ask 302 '').Ok | Should -BeFalse; $script:Box.Hits | Should -Be ($n + 1)
        (& $AiAsk @{ Url = 'http://127.0.0.1:1/'; Key = $script:Key; Body = '{}' }).Why | Should -Be 'network'
    }
    It 'can only mark a fix that is on the page' {
        $a = Read-AiAnswer '{"summary":"s","answer":"","items":[{"key":"junk","apply":false,"why":"w"},{"key":"space","apply":true,"why":""},{"key":"rm -rf","apply":true,"why":""},{"key":"JUNK","apply":true,"why":""}]}' $script:Found
        @($a.Items.Keys) | Should -Be @('junk'); $a.Items['junk'].Apply | Should -BeFalse
        Read-AiAnswer 'Sure! Here you go' $script:Found | Should -BeNullOrEmpty
        Read-AiAnswer '{"items":[]}' $script:Found | Should -BeNullOrEmpty
    }
}

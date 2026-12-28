# The new engine (rs\core) against the one of 2.9, on a real Windows: what one applies, the other undoes, and both leave the same.
# It changes services, tasks and the registry, so it only runs on a GitHub runner, from .github\workflows\rust.yml, which builds the
# program and gives its path in OE_PARITY. Anywhere else everything here is skipped.

BeforeDiscovery {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $script:Run = $env:GITHUB_ACTIONS -eq 'true' -and [bool]$env:OE_PARITY
    $script:Ids = @(Get-ChildItem $TweaksDir -Recurse -Filter '*.tweak.json' | ForEach-Object { Read-JsonFile $_.FullName } |
        Where-Object { $_.reversible -and -not $_.retired } | ForEach-Object { @{ Id = $_.id } })
}

Describe 'The new engine and the one of 2.9' -Skip:(-not $script:Run) {
    BeforeAll {
        if ($env:GITHUB_ACTIONS -ne 'true' -or -not $env:OE_PARITY) { throw 'changes Windows: only on GitHub runners' }
        . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
        . ([scriptblock]::Create((Get-EngineCode)))
        $core = [IO.File]::ReadAllText($CorePath, [Text.Encoding]::UTF8)
        if (-not ('GP.PowerOverlay' -as [type])) { Add-Type -TypeDefinition ([regex]::Match($core, "(?s)\`$GpSource = @'\r?\n(.+?)\r?\n'@").Groups[1].Value) }
        foreach ($v in 'DebloatApps', 'PhoneApps', 'XboxApps') {   # the lists that the scripts of the apps read
            $ast = [Management.Automation.Language.Parser]::ParseInput($core, [ref]$null, [ref]$null)
            . ([scriptblock]::Create($ast.Find({ param($x) $x -is [Management.Automation.Language.AssignmentStatementAst] -and $x.Left.Extent.Text -eq "`$$v" }, $true).Extent.Text))
        }
        $script:Temp = Join-Path $env:RUNNER_TEMP ('parity-' + [guid]::NewGuid().ToString('N'))
        New-Item -ItemType Directory -Path $script:Temp | Out-Null
        $script:Root = $script:Temp; $script:Secure = $script:Temp
        $script:BackupFile = Join-Path $script:Temp 'backup.json'
        $script:Store = [pscustomobject]@{}
        $script:LangCode = 'es'; $script:LangStrings = $null; $script:LangPatterns = @()
        function Write-Log([string]$Msg, [string]$Level = 'INFO') { }
        $Tweaks = Import-Tweaks $TweaksDir

        # stderr goes to the log of the run; what the program prints is one JSON object
        function New-Engine([string]$Verb, [string[]]$Id) {
            $out = & $env:OE_PARITY $TweaksDir $script:BackupFile $Verb @Id
            if ($LASTEXITCODE -ne 0) { throw "engine $Verb ended with $LASTEXITCODE" }
            $out | ConvertFrom-Json
        }
        # everything the tweak can change, as 2.9 reads it
        function Get-State($t) {
            $s = [ordered]@{
                Reg  = @($t.Reg | Where-Object { $_ } | ForEach-Object { Get-RegState $_ })
                # Windows drops the mark of delayed start when a service stops being automatic, and without that it means nothing
                Svc  = @($t.Svc | Where-Object { $_ } | ForEach-Object { Get-SvcState $_.Name } | Where-Object { $_ } |
                        ForEach-Object { if ($_.Start -ne 2) { $_.Delayed = $false }; $_ })
                Task = @($t.Task | Where-Object { $_ } | ForEach-Object { Get-TaskState $_ })
                More = $(if ($t.Custom -and $t.Custom.Backup) { & $t.Custom.Backup })
                On   = $(if ($t.Custom) { & $t.Custom.Test $null })
            }
            $s | ConvertTo-Json -Depth 8
        }
        function Clear-Copies {
            Remove-Item "$($script:BackupFile)*" -Force -ErrorAction SilentlyContinue
            $script:Store = [pscustomobject]@{}
        }
    }
    AfterAll { if ($script:Temp -and (Test-Path $script:Temp)) { Remove-Item -LiteralPath $script:Temp -Recurse -Force } }
    BeforeEach { Clear-Copies }

    It 'both see the same in every tweak' {
        $new = New-Engine 'check'
        # these two differ on purpose: the new one leaves out the apps that Windows does not let anyone remove
        foreach ($t in $Tweaks | Where-Object { $_.Id -notin 'app-xbox', 'app-debloat' }) {
            $old = try { Test-Tweak $t } catch { 'error' }
            "$($t.Id): $($new.($t.Id))" | Should -Be "$($t.Id): $old"
        }
    }

    It '<Id>: one applies, the other undoes' -ForEach $script:Ids {
        $t = $Tweaks | Where-Object Id -eq $Id
        $before = Get-State $t

        $failed = $null
        try { Invoke-ApplyTweak $t } catch { $failed = "$_" }
        if ($failed) {
            # for example hibernation, which a virtual machine does not have: then the new one must say so too
            try { Invoke-RevertTweak $t } catch { }
            Clear-Copies
            (New-Engine 'apply' $Id).$Id.error | Should -Not -BeNullOrEmpty -Because "2.9 said: $failed"
            Set-ItResult -Skipped -Because "neither can apply it here: $failed"
            return
        }
        $applied = Get-State $t
        (New-Engine 'check' $Id).$Id | Should -Be (Test-Tweak $t)
        $undone = (New-Engine 'undo' $Id).$Id
        if ($undone) {
            # hibernation again: a virtual machine turns it off but not on. Then 2.9 must fail with the same copy
            $script:Store = Read-Store
            { Invoke-RevertTweak $t } | Should -Throw -Because "the new one said: $($undone.error)"
            Clear-Copies
            (New-Engine 'apply' $Id).$Id | Should -BeNullOrEmpty
            Get-State $t | Should -Be $applied
            Set-ItResult -Skipped -Because "neither can undo it here: $($undone.error)"
            return
        }
        Get-State $t | Should -Be $before

        Clear-Copies
        (New-Engine 'apply' $Id).$Id | Should -BeNullOrEmpty
        Get-State $t | Should -Be $applied
        $script:Store = Read-Store
        Get-Backup $Id | Should -Not -BeNullOrEmpty
        Invoke-RevertTweak $t
        Get-State $t | Should -Be $before
    }
}

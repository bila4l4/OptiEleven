# Without administrator rights the panel only shows things: every action that changes the PC must call Confirm-Admin first.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    # commands that change the PC, as the window code calls them
    $script:Changers = 'Invoke-Tweaks', 'Start-ProgramUninstaller', 'Remove-Leftovers', 'Restore-Leftovers', 'Remove-LeftoverBackup', 'Start-CleanJob', 'Set-StartupApproved', 'Set-GameGpu', 'Set-GameFso', 'Set-GamePrio', 'Invoke-GameSetting',
        'Set-DnsClientServerAddress', 'Install-WingetApps', 'Update-WingetAll', 'Stop-Process', 'Stop-Service', 'Start-DiskJob', 'Invoke-TrimWorkingSets', 'Invoke-StandbyPurge', 'ipconfig', 'Clear-RecycleBin', 'Remove-DiskItem', 'Start-PanelJob', 'Start-TweakChanges'
    # where the change itself is written: their callers are the ones that ask
    $script:Inner = 'Start-CleanJob', 'Install-WingetApps', 'Save-AppInstallerExe', 'Update-WingetAll', 'Invoke-TrimWorkingSets', 'Invoke-StandbyPurge', 'Start-DiskJob', 'Set-GamePrio', 'Invoke-GameSetting', 'Invoke-Tweaks', 'Invoke-CleanScan', 'Set-SvcStart', 'Remove-DiskItem', 'Invoke-TweakChanges', 'Restart-Explorer'
    $script:Files = @(Get-Item $CorePath) + @(Get-ChildItem $ToolsDir -Filter tool.ps1 -Recurse)
    function Get-Outer($node) {   # the click handler or the function that contains it
        for ($p = $node.Parent; $p; $p = $p.Parent) {
            if ($p -is [Management.Automation.Language.FunctionDefinitionAst]) { return $p }
            if ($p -is [Management.Automation.Language.InvokeMemberExpressionAst] -and $p.Member.Value -like 'Add_*') { return $p }
        }
    }
}

Describe 'Read-only without administrator rights' {
    It 'every action that changes the PC asks for administrator rights before' {
        $n = 0
        $bad = foreach ($file in $script:Files) {
            $tk = $null; $er = $null
            $ast = [Management.Automation.Language.Parser]::ParseFile($file.FullName, [ref]$tk, [ref]$er)
            foreach ($c in $ast.FindAll({ param($a) $a -is [Management.Automation.Language.CommandAst] -and $script:Changers -contains $a.GetCommandName() }, $true)) {
                if ("$c" -match 'Install-WingetApps|Update-WingetAll' -and $file.Directory.Name -ne 'install') { continue }
                $o = Get-Outer $c
                if (-not $o) { continue }   # tables of definitions (tweaks, repairs, cleanup): checked below and by the buttons that run them
                if ($o -is [Management.Automation.Language.FunctionDefinitionAst] -and $script:Inner -contains $o.Name) { continue }
                if ("$c" -match '^Start-DiskJob .*''rescan''') { continue }   # only measures again
                $n++
                $gate = $o.Find({ param($a) $a -is [Management.Automation.Language.CommandAst] -and $a.GetCommandName() -eq 'Confirm-Admin' }, $true)
                if (-not $gate -or $gate.Extent.StartOffset -gt $c.Extent.StartOffset) { "$($file.Directory.Name)\$($file.Name):$($c.Extent.StartLineNumber) $($c.GetCommandName())" }
            }
        }
        $bad | Should -BeNullOrEmpty
        $n | Should -BeGreaterThan 15
    }
    It 'the buttons that run a table of actions respect its Admin mark, and only harmless ones lack it' {
        [IO.File]::ReadAllText($CorePath) | Should -Match 'if \(\$def\.Admin -and -not \(Confirm-Admin\)\) \{ return \}'
        # the repairs ask Windows itself: their console opens elevated (Tools.Tests.ps1)
        [IO.File]::ReadAllText((Join-Path $ToolsDir 'repair\tool.ps1')) | Should -Match 'Start-ConsoleTask \$def\.Name \$def\.Run \$def\.Admin'
        $free = foreach ($f in $CorePath, (Join-Path $ToolsDir 'repair\tool.ps1')) { [regex]::Matches([IO.File]::ReadAllText($f, [Text.Encoding]::UTF8), "Name = '([^']+)';[^\r\n]*Admin = \`$false") | ForEach-Object { $_.Groups[1].Value } }
        @($free | Sort-Object) -join '|' | Should -Be 'Copias de seguridad|Exportar perfil|Importar perfil|Informe de la batería|Reconstruir la caché de iconos|Reparar la Microsoft Store'
    }
}
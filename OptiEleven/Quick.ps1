# What the window of the icon next to the clock (launcher\TrayWindow.cs, TrayViews.cs) asks for: OptiEleven.ps1 -QuickBoost <mode>, as
# administrator and without a window. It uses the engines of the panel, and what it returns goes to quickboost.json.
# Any program of the user can ask for these (launcher\Admin.cs), so each one does only what is in our own tables and can be put back,
# except the clean, which only deletes what Cleanup lists.

$QuickTools = Join-Path $PSScriptRoot 'tools'

function Get-QuickSizes {
    @(foreach ($it in $CleanItems) {
        $n = [double]0
        try { if ($it.Size) { $n = [double](& $it.Size) } else { foreach ($p in @(if ($it.Paths) { & $it.Paths }) + @(if ($it.Files) { & $it.Files })) { if ($p) { $n += Get-PathBytes $p -Old:([bool]$it.Old) } } } } catch {}
        @{ Id = $it.Id; Icon = $it.Icon; Name = (T $it.Name); Text = (T $it.Desc); On = [bool]$it.On; Bytes = $n }
    })
}

function Invoke-QuickClean([string[]]$Ids) {
    $items = @($CleanItems | Where-Object { $Ids -contains $_.Id })
    if (-not $items) { return @{ Disk = 0 } }
    $w = Get-CleanWork $items
    & $CleanJobWork $w.A $w.P
    foreach ($n in @($w.P.Notes)) { Write-Log $n[0] $n[1] }
    $msg = "Limpieza terminada: $(Format-Size $w.P.Bytes) liberados (lo que estaba en uso se queda)."
    Write-Log $msg 'OK'; Add-History 'cleanup' 'clean' $msg
    @{ Disk = $w.P.Bytes }
}

# what is worth telling, the worst first. Nothing is fixed from here: the page of the panel shows the plan and asks once
function Get-QuickCheck {
    $steps = 'Buscando virus con Defender', 'Buscando archivos raros', 'Midiendo la basura', 'Leyendo los fallos de Windows', 'Mirando el disco'
    $r = Invoke-PcScan @{ Step = 0; Say = { param($i) Set-JobStage $steps[$i] ($i / 5) } }
    $script:AppxNames = @(Get-AppxPackage -ErrorAction SilentlyContinue | ForEach-Object Name)
    $rec = @($Tweaks | Where-Object { $_.Presets -contains 'R' -and -not $_.Irreversible } | Where-Object { $(try { Test-Tweak $_ } catch { $null }) -eq $false })
    $rows = @(if ($r.Crashes) { Get-CrashReport $r.Crashes.Events })
    $order = @{ bad = 0; warn = 1 }
    @(Get-CheckFindings $r $rec $rows | Where-Object { $_.Key -notlike 'startup:*' -and ($_.Key -ne 'defender-scan' -or $_.Level) } |
        Sort-Object { if ($_.Kind -eq 'ok') { 3 } elseif ($order.ContainsKey([string]$_.Level)) { $order[[string]$_.Level] } else { 2 } } |
        ForEach-Object { @{ Key = $_.Key; Kind = $_.Kind; Level = [string]$_.Level; Icon = $_.Icon; Name = $_.Title; Text = $_.Text; Page = [string]$_.Page } })
}

function Invoke-QuickFps {
    $script:FpsFile = Join-Path $script:Secure 'fps.json'
    $r = Invoke-FpsCapture @{ Exe = (Join-Path $script:Secure $FpsPm.File); Url = $FpsPm.Url; Hash = $FpsPm.Hash; Csv = (Join-Path $script:Secure 'fps.csv'); Delay = $FpsDelay; Seconds = $FpsSeconds; Own = $PID } @{ Stage = ''; Left = 0; Cancel = $false }
    if ($r.Error) { if ($r.Detail) { Write-Log $r.Detail 'WARN' }; return @{ Error = (T (Get-FpsError $r.Error)) } }
    $script:AppliedCount = @($Tweaks | Where-Object { $(try { Test-Tweak $_ } catch { $null }) -eq $true }).Count
    $m = Add-FpsResult $r
    @{ Items = @(@{ Name = $m.Game; Fps = $m.Fps; Low = $m.Low; Text = (Get-FpsLimitText $m.Limit $m.Gpu -Tip) }) }
}

function Invoke-Quick([string]$Mode, [string[]]$Apps, [string[]]$Ids) {
    switch ($Mode) {
        'undo' { Set-JobStage 'Devolviendo todo a como estaba' 0.3; Stop-BoostSession; @{ Left = [bool](Get-BoostState) } }
        'memory' { $m = Invoke-FreeMemory; Write-Log "Memoria casi llena: $(Format-Size $m.Ram) más de RAM libre." 'OK'; @{ Ram = $m.Ram } }   # the icon by itself, if the user turned it on
        'run' { Invoke-QuickBoost $Apps }
        # the same as Boost FPS in the panel, with what the user marked there
        'game' {
            $mine = Get-BoostChoice
            $svc = @($BoostServices | Where-Object { if ($mine.ContainsKey($_.Name)) { $mine[$_.Name] } else { $_.On } } | ForEach-Object { $_.Name })
            $b = Invoke-Boost $Apps $svc $true; @{ Ram = $b.Ram; Apps = $b.Apps }
        }
        'sizes' { @{ Items = @(Get-QuickSizes) } }
        'clean' { Set-JobStage 'Limpiando el disco...' 0.3; Invoke-QuickClean $Ids }
        'check' { @{ Items = @(Get-QuickCheck) } }
        'fps' { Invoke-QuickFps }
    }
}
# the engines each mode needs. tool.ps1 only where the functions live next to their page
$QuickEngines = @{
    undo = @('booster\engine'); memory = @('booster\engine'); run = @('booster\engine', 'cleanup\engine'); game = @('booster\tool')
    sizes = @('cleanup\engine'); clean = @('cleanup\engine'); check = @('cleanup\engine', 'startup\engine', 'crashes\tool', 'check\engine')
    fps = @('booster\engine', 'hardware\tool', 'fps\tool')
}

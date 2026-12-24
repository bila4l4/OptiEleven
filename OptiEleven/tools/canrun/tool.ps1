# "Can my PC run it?" tool: a game's system requirements (from the Steam store or pasted) next to this PC.
# Read-only: nothing here changes the PC, so nothing asks for admin. The only network use is the Steam store,
# and only after the user presses Search and allowed it once; the PC's hardware is never sent.

# ---------- pure helpers (no WPF, no globals: the tests load them on their own)
function ConvertFrom-ReqHtml([string]$Html) {
    if (-not $Html) { return '' }
    # remote text: capped before any regex, and every step below is linear (no backtracking over the rest of the text)
    if ($Html.Length -gt 65536) { $Html = $Html.Substring(0, 65536) }
    # drop <script>/<style> blocks with forward-only searches; an unclosed one drops the rest
    $low = $Html.ToLowerInvariant(); $sb = [Text.StringBuilder]::new(); $i = 0; $js = -1; $ss = -1
    while ($i -lt $Html.Length) {
        if ($js -lt $i -and $js -ne -2) { $js = $low.IndexOf('<script', $i, [StringComparison]::Ordinal); if ($js -lt 0) { $js = -2 } }
        if ($ss -lt $i -and $ss -ne -2) { $ss = $low.IndexOf('<style', $i, [StringComparison]::Ordinal); if ($ss -lt 0) { $ss = -2 } }
        $j = @($js, $ss | Where-Object { $_ -ge 0 } | Sort-Object)[0]
        if ($null -eq $j) { [void]$sb.Append($Html, $i, $Html.Length - $i); break }
        [void]$sb.Append($Html, $i, $j - $i).Append(' ')
        $end = $low.IndexOf($(if ($j -eq $js) { '</script' } else { '</style' }), $j, [StringComparison]::Ordinal)
        $gt = if ($end -ge 0) { $low.IndexOf('>', $end, [StringComparison]::Ordinal) } else { -1 }
        if ($gt -lt 0) { break }
        $i = $gt + 1
    }
    $t = $sb.ToString()
    $t = [regex]::Replace($t, '(?i)<br\s*/?>|</li\s*>|</p\s*>', "`n")
    $t = [regex]::Replace($t, '<[^<>]*>', ' ')
    $t = [Net.WebUtility]::HtmlDecode($t)
    $t = [regex]::Replace($t, '\p{Cf}', '')   # invisible and direction marks (U+202E...)
    $t = [regex]::Replace($t, '[\x00-\x09\x0B-\x1F\x7F]', ' ')   # control characters, all but \n
    $t = [regex]::Replace($t, '[ \u00A0]+', ' ')
    $lines = @($t -split "`n" | ForEach-Object { $_.Trim() } | Where-Object { $_ })
    $t = $lines -join "`n"
    if ($t.Length -gt 4000) { $t = $t.Substring(0, 4000) }
    $t
}

function Split-ReqText([string]$Text) {
    $min = [Collections.Generic.List[string]]::new(); $rec = [Collections.Generic.List[string]]::new()
    $cur = $null; $seen = $false
    $titleMin = '(?i)^\s*(Minimum(\s+(System\s+)?Requirements)?|M[ií]nimos?|Requisitos\s+m[ií]nimos)\s*(:\s*(.*))?$'
    $titleRec = '(?i)^\s*(Recommended(\s+(System\s+)?Requirements)?|Recomendados?|Requisitos\s+recomendados)\s*(:\s*(.*))?$'
    foreach ($line in ("$Text" -split "`r?`n")) {
        $m = [regex]::Match($line, $titleMin)
        if ($m.Success) { $cur = $min; $seen = $true; if ($m.Groups[5].Value.Trim()) { $cur.Add($m.Groups[5].Value.Trim()) }; continue }
        $m = [regex]::Match($line, $titleRec)
        if ($m.Success) { $cur = $rec; $seen = $true; if ($m.Groups[5].Value.Trim()) { $cur.Add($m.Groups[5].Value.Trim()) }; continue }
        if ($null -eq $cur) { $cur = $min }   # text before any title belongs to the minimum
        $cur.Add($line)
    }
    if (-not $seen) { return @{ Min = "$Text".Trim(); Rec = '' } }
    @{ Min = ($min -join "`n").Trim(); Rec = ($rec -join "`n").Trim() }
}

function Read-ReqText([string]$Text) {
    $r = [pscustomobject]@{ RamBytes = $null; DiskBytes = $null; VramBytes = $null; WinMin = $null; Needs64 = $null
                            DirectX = $null; Cpu = $null; Gpu = $null; Found = 0 }
    # stores also write the drive type inside the size: "60 SSD GB available space"
    $num = '(\d+(?:[.,]\d+)?)[ \t]*(?:SSD[ \t]*|HDD[ \t]*)?(GB|MB|TB)\b\+?'
    # "4 GB VRAM", "(4GB+ of VRAM)"; the word first only right before the number: "VRAM 6 GB"
    $vramRx = "(?i)$num\+?[ \t]*(?:of[ \t]+|de[ \t]+)?(?:VRAM|video[ \t]+memory|memoria[ \t]+de[ \t]+v[ií]deo)|\bVRAM[ \t]+$num"
    $labels = [ordered]@{
        vram = 'VRAM|Dedicated\s+Video\s+Memory|Video\s+Memory|Memoria\s+de\s+v[ií]deo'
        disk = 'Hard\s+Disk\s+Space|Hard\s+Drive|Disk\s+Space|Storage|Almacenamiento|Disco\s+duro|Espacio\s+en\s+disco'
        ram  = 'Memory|Memoria|RAM'
        os   = 'Sistema\s+operativo|OS|SO'
        cpu  = 'Processor|Procesador|CPU'
        gpu  = 'Video\s+Card|Tarjeta\s+gr[aá]fica|Graphics|Gr[aá]ficos|Video'
        dx   = 'DirectX'
    }
    # comma or dot as decimal mark, but followed by exactly 3 digits it is a thousands separator ("2,048 MB", "1.024 MB");
    # binary units (1 GB = 1024^3)
    $bytes = { param($Num, $Unit)
        if ($Num -match '\A[0-9]{1,3}[.,][0-9]{3}\z') { $Num = $Num -replace '[.,]', '' }
        $n = [double]::Parse(($Num -replace ',', '.'), [Globalization.CultureInfo]::InvariantCulture)
        $mul = switch ($Unit.ToUpperInvariant()) { 'TB' { [math]::Pow(1024, 4) } 'GB' { [math]::Pow(1024, 3) } default { [math]::Pow(1024, 2) } }
        [long]($n * $mul) }
    $cut = { param($s) $s = "$s".Trim(); if ($s.Length -gt 200) { $s.Substring(0, 200) } else { $s } }
    $osText = $null
    foreach ($line in ("$Text" -split "`r?`n")) {
        foreach ($k in $labels.Keys) {
            $m = [regex]::Match($line, "(?i)^\s*(?:$($labels[$k]))[\s®\*]*:\s*(.*)$")
            if (-not $m.Success) { continue }
            $val = $m.Groups[1].Value
            $n = [regex]::Match($val, "(?i)$num")
            switch ($k) {
                'vram' { if ($n.Success -and $null -eq $r.VramBytes) { $r.VramBytes = & $bytes $n.Groups[1].Value $n.Groups[2].Value } }
                'disk' { if ($n.Success -and $null -eq $r.DiskBytes) { $r.DiskBytes = & $bytes $n.Groups[1].Value $n.Groups[2].Value } }
                'ram'  { if ($n.Success -and $null -eq $r.RamBytes) { $r.RamBytes = & $bytes $n.Groups[1].Value $n.Groups[2].Value } }
                'os'   { if ($null -eq $osText) { $osText = $val } }
                'cpu'  { if ($null -eq $r.Cpu) { $r.Cpu = & $cut $val } }
                'gpu'  { if ($null -eq $r.Gpu) { $r.Gpu = & $cut $val } }
                'dx'   { if ($null -eq $r.DirectX) { $r.DirectX = & $cut $val } }
            }
            break
        }
    }

    # VRAM only when the number says so: "GTX 1060 6GB" is a card name, not a VRAM requirement
    if ($null -eq $r.VramBytes) {
        $m = [regex]::Match("$Text", $vramRx)
        $g = if ($m.Groups[1].Success) { 1 } else { 3 }   # groups 3 and 4: the "VRAM 6 GB" form
        if ($m.Success) { $r.VramBytes = & $bytes $m.Groups[$g].Value $m.Groups[$g + 1].Value }
    }
    # no label (one paragraph, or a bare value): "8 GB RAM", "16 GB de memoria", "50 GB available space"
    if ($null -eq $r.RamBytes) {
        # "2 GB de memoria de vídeo" is VRAM, not RAM
        $m = [regex]::Match("$Text", "(?i)$num[ \t]*(?:de[ \t]+|of[ \t]+)?(?:RAM|memor(?:y|ia))\b(?![ \t]+(?:de[ \t]+v[ií]deo|video|gr[aá]fica))")
        if ($m.Success) { $r.RamBytes = & $bytes $m.Groups[1].Value $m.Groups[2].Value }
    }
    if ($null -eq $r.DiskBytes) {
        $m = [regex]::Match("$Text", "(?i)$num[ \t]*(?:of[ \t]+|de[ \t]+)?(?:available[ \t]+(?:disk[ \t]+|hard[ \t]+drive[ \t]+)?space|espacio[ \t]+(?:libre|disponible))")
        if ($m.Success) { $r.DiskBytes = & $bytes $m.Groups[1].Value $m.Groups[2].Value }
    }
    if ($null -eq $osText) {
        # only the versions right after "Windows": the rest of a paragraph has other numbers ("Windows 10, 8 GB RAM")
        $m = [regex]::Match("$Text", '(?i)Windows[\s®]*(XP|Vista|8\.1|7|8|10|11)(\s*(/|,|or|o)\s*(XP|Vista|8\.1|7|8|10|11)(?![\w.]|\s*[GMT]B))*(\s*\(?(64[- ]?bits?|x64)\)?)?')
        if ($m.Success) { $osText = $m.Value }
    }

    # Windows: the lowest version named; XP=5, Vista=6, 8.1 counts as 8
    if ($osText) {
        $vers = foreach ($v in [regex]::Matches($osText, '(?i)(?<![\w.])(XP|Vista|8\.1|7|8|10|11)(?![\w]|\.\d)')) {
            switch ($v.Groups[1].Value.ToLowerInvariant()) { 'xp' { 5 } 'vista' { 6 } '8.1' { 8 } default { [int]$v.Groups[1].Value } }
        }
        if ($vers) { $r.WinMin = [int](@($vers) | Measure-Object -Minimum).Minimum }
        # "32/64-bit" or "32-bit" also accepts 32 bits; a "32" elsewhere ("build 19032") does not
        if ($osText -match '(?i)64[- ]?bits?|x64' -and $osText -notmatch '(?i)\b32[- ]?bits?\b|\bx86\b|\b32\s*/\s*64') { $r.Needs64 = $true }
    }
    if ($null -eq $r.Needs64 -and "$Text" -match '(?im)^.*\b(requires?|requiere)\b.*64[- ]?bits?') { $r.Needs64 = $true }

    $r.Found = @($r.RamBytes, $r.DiskBytes, $r.VramBytes, $r.WinMin, $r.Needs64, $r.DirectX, $r.Cpu, $r.Gpu | Where-Object { $null -ne $_ }).Count
    $r
}

function Select-CanRunGpu([object[]]$Adapters) {
    # VEN_1414 is Microsoft (Basic Display, Remote Desktop): not a real graphics card.
    # A discrete card wins over an integrated one, whatever their VRAM (an APU can reserve more than the card has).
    $best = $null
    $pool = @(@($Adapters) | Where-Object { $_ -and "$($_.PnpId)" -notmatch 'VEN_1414' })
    $disc = @($pool | Where-Object { -not $_.Integrated })
    if ($disc.Count) { $pool = $disc }
    foreach ($a in $pool) {
        $v = if ($null -eq $a.VramBytes) { 0 } else { [double]$a.VramBytes }
        $bv = if ($null -eq $best -or $null -eq $best.VramBytes) { 0 } else { [double]$best.VramBytes }
        if ($null -eq $best -or $v -gt $bv) { $best = $a }
    }
    $best
}

function Compare-ReqBytes($Need, $Have, [double]$Slack) {
    if ($null -eq $Need -or $null -eq $Have -or [double]$Have -le 0) { return 'unknown' }   # 0: the PC value could not be read
    if ([double]$Have -ge [double]$Need * (1 - $Slack)) { 'yes' } else { 'no' }
}

function Compare-ReqOs($WinMin, [int]$Build) {
    if ($null -eq $WinMin -or $Build -le 0) { return 'unknown' }
    $need = if ([int]$WinMin -ge 11) { 22000 } else { 10240 }   # this tool only runs on 10 or 11
    if ($Build -ge $need) { 'yes' } else { 'no' }
}

function Compare-Req64($Needs64, [bool]$Is64, [bool]$IsArm) {
    if ($IsArm) { return 'unknown' }   # x64 games run emulated on ARM: neither yes nor no
    if (-not $Needs64) { return 'yes' }
    if ($Is64) { 'yes' } else { 'no' }
}

function Get-RowState([string]$MinV, [string]$RecV) {
    if ($RecV -eq 'yes') { return 'rec' }
    switch ($MinV) { 'no' { 'no' } 'yes' { 'min' } default { 'unknown' } }
}

function Get-CanRunRows($Min, $Rec, $Spec, $Drive) {
    $gb = { param($b) if ($null -eq $b) { '' } elseif ($b -ge 1GB) { '{0:0.#} GB' -f ($b / 1GB) } else { '{0:0} MB' -f ($b / 1MB) } }
    $win = { param($v) switch ($v) { $null { '' } 5 { 'Windows XP' } 6 { 'Windows Vista' } default { "Windows $v" } } }
    $x64 = { param($v) if ($v) { '64 bits' } else { '' } }
    $free = if ($Drive) { $Drive.FreeBytes } else { $null }
    $defs = @(
        @{ Key = 'os';   Show = $win; Field = 'WinMin';    Pc = $(if ($Spec.Build) { "$(if ($Spec.Build -ge 22000) { 'Windows 11' } else { 'Windows 10' }) (build $($Spec.Build))" } else { '' })
           Cmp = { param($r) Compare-ReqOs $r.WinMin $Spec.Build } }
        @{ Key = 'x64';  Show = $x64; Field = 'Needs64';   Pc = $(if ($Spec.IsArm) { 'ARM64' } elseif ($Spec.Is64) { '64 bits' } else { '32 bits' })
           Cmp = { param($r) Compare-Req64 $r.Needs64 $Spec.Is64 $Spec.IsArm } }
        @{ Key = 'ram';  Show = $gb;  Field = 'RamBytes';  Pc = (& $gb $Spec.RamBytes)
           Cmp = { param($r) Compare-ReqBytes $r.RamBytes $Spec.RamBytes 0.05 } }
        @{ Key = 'disk'; Show = $gb;  Field = 'DiskBytes'; Pc = $(if ($Drive) { "$($Drive.Name) $(& $gb $Drive.FreeBytes)" } else { '' })
           Cmp = { param($r) Compare-ReqBytes $r.DiskBytes $free 0 } }
        @{ Key = 'vram'; Show = $gb;  Field = 'VramBytes'; Pc = (& $gb $Spec.GpuVramBytes)
           Cmp = { param($r) if ($Spec.GpuIntegrated) { 'unknown' } else { Compare-ReqBytes $r.VramBytes $Spec.GpuVramBytes 0.05 } } }   # integrated: shared memory
        @{ Key = 'dx';   Field = 'DirectX'; Pc = '' }
        @{ Key = 'cpu';  Field = 'Cpu'; Pc = "$($Spec.Cpu)" }
        @{ Key = 'gpu';  Field = 'Gpu'; Pc = "$($Spec.Gpu)" }
    )
    foreach ($d in $defs) {
        $show = if ($d.Show) { $d.Show } else { { param($v) "$v" } }
        $minV = $null; $recV = $null
        if ($d.Cmp) {
            $minV = if ($Min) { & $d.Cmp $Min } else { 'unknown' }
            if ($Rec) { $recV = & $d.Cmp $Rec }
        }
        [pscustomobject]@{
            Key = $d.Key; PcText = $d.Pc; MinV = $minV; RecV = $recV
            MinText = $(if ($Min) { & $show $Min.($d.Field) } else { '' })
            RecText = $(if ($Rec) { & $show $Rec.($d.Field) } else { '' })
            State   = $(if ($d.Cmp) { Get-RowState $minV $recV } else { 'check' })   # CPU, GPU and DirectX: the user compares them
        }
    }
}

function Get-CanRunVerdict($Rows) {
    # the answer to the tool's question, from the rows that can be measured; 'unknown' rows (and CPU, GPU, DirectX) don't count
    # Kind: 'no' (Keys = the rows below the minimum), 'rec', 'min', or 'none' when nothing could be compared
    $meas = @(@($Rows) | Where-Object { $_ -and @('os', 'x64', 'ram', 'disk', 'vram') -contains $_.Key -and @('rec', 'min', 'no') -contains $_.State })
    $no = @($meas | Where-Object { $_.State -eq 'no' } | ForEach-Object { $_.Key })
    if ($no.Count) { return [pscustomobject]@{ Kind = 'no'; Keys = $no } }
    if (-not $meas.Count) { return [pscustomobject]@{ Kind = 'none'; Keys = @() } }
    if (@($meas | Where-Object { $_.State -ne 'rec' }).Count) { [pscustomobject]@{ Kind = 'min'; Keys = @() } }
    else { [pscustomobject]@{ Kind = 'rec'; Keys = @() } }
}

function Test-SteamUrl([string]$Url) {
    [bool]($Url -and $Url.StartsWith('https://store.steampowered.com/api/', [StringComparison]::Ordinal) -and $Url -notmatch '[\s"''@]')
}

function Get-SteamSearchUrl([string]$Term) {
    $t = "$Term".Trim()
    if ($t.Length -lt 1 -or $t.Length -gt 100) { throw 'Search text must be 1 to 100 characters' }
    'https://store.steampowered.com/api/storesearch/?term=' + [Uri]::EscapeDataString($t) + '&l=english&cc=US'
}

function Get-SteamDetailsUrl([string]$AppId) {
    # \A...\z and not ^...$: $ would also accept a trailing newline
    if ($AppId -notmatch '\A[0-9]{1,10}\z') { throw "Not a Steam app id: '$AppId'" }
    # cc=US like the search: fixed, so a game sold in the US is found from any country and no locale is sent
    "https://store.steampowered.com/api/appdetails?appids=$AppId&l=english&cc=US&filters=basic"
}

function Get-SteamStoreUrl([string]$AppId) {
    if ($AppId -notmatch '\A[0-9]{1,10}\z') { throw "Not a Steam app id: '$AppId'" }
    "https://store.steampowered.com/app/$AppId/"
}

function Read-SteamSearch($Obj) {
    $out = @()
    foreach ($it in @($Obj.items)) {
        if ($out.Count -ge 8) { break }
        $id = 0
        if (-not $it -or "$($it.id)" -notmatch '\A[0-9]{1,10}\z' -or -not [int]::TryParse("$($it.id)", [ref]$id)) { continue }
        $name = ("$($it.name)" -replace '[\p{Cc}\p{Cf}]', '').Trim()   # no control, invisible or direction characters
        if (-not $name) { continue }
        if ($name.Length -gt 120) { $name = $name.Substring(0, 120) }
        $out += @{ Id = $id; Name = $name }
    }
    , $out
}

function Read-SteamDetails($Obj, [string]$AppId) {
    $e = if ($Obj -and $AppId) { $Obj.$AppId } else { $null }
    if (-not $e -or $e.success -ne $true) { return @{ Ok = $false; Name = ''; MinText = ''; RecText = '' } }
    $name = ("$($e.data.name)" -replace '[\p{Cc}\p{Cf}]', '').Trim(); if ($name.Length -gt 120) { $name = $name.Substring(0, 120) }
    $pc = $e.data.pc_requirements
    # games without requirements send "pc_requirements": [] instead of an object
    $isObj = $pc -is [Management.Automation.PSCustomObject]
    @{ Ok = $true; Name = $name
       MinText = $(if ($isObj) { ConvertFrom-ReqHtml ([string]$pc.minimum) } else { '' })
       RecText = $(if ($isObj) { ConvertFrom-ReqHtml ([string]$pc.recommended) } else { '' }) }
}

function Get-SteamReqBlocks($Details) {
    # Steam sends "<strong>Minimum:</strong>..." and "<strong>Recommended:</strong>...": each block starts with its own title,
    # so the recommended text ends up in .Rec of its split. The minimum block sometimes holds both.
    $m = Split-ReqText $Details.MinText
    $r = Split-ReqText $Details.RecText
    $rec = if ($Details.RecText) { (@($r.Min, $r.Rec) | Where-Object { $_ }) -join "`n" } else { $m.Rec }
    @{ Min = $m.Min; Rec = $rec }
}

# ---------- consent to ask Steam (per user, never in ProgramData: that one is shared and unprotected)
function Get-CanRunConsentPath { Join-Path $env:LOCALAPPDATA 'OptiEleven\canrun.txt' }

function Get-CanRunConsent {
    # 'allow' | 'never' | 'ask' (missing file or any other value); a choice made in this session wins, even if it could not be saved
    if ($script:CrChoice) { return $script:CrChoice }
    $v = try { ([IO.File]::ReadAllText((Get-CanRunConsentPath))).Trim() } catch { '' }
    if ($v -ceq 'allow' -or $v -ceq 'never') { $v } else { 'ask' }
}

function Set-CanRunConsent([ValidateSet('allow', 'never')][string]$Value) {
    $p = Get-CanRunConsentPath
    $dir = Split-Path $p
    [void][IO.Directory]::CreateDirectory($dir)
    # the panel may run as administrator: never write through a junction or link that another program planted here
    foreach ($x in $dir, $p) {
        if ([IO.File]::Exists($x) -or [IO.Directory]::Exists($x)) {
            if (([IO.File]::GetAttributes($x) -band [IO.FileAttributes]::ReparsePoint)) { throw "Refused: $x is a link" }
        }
    }
    [IO.File]::WriteAllText($p, $Value)
}

# ---------- background (Start-Bg): this PC and the Steam store
function Get-CanRunSpec {
    # one try per block: a part that fails is left as "?" and named in Err, the rest is still used
    $s = [pscustomobject]@{ RamBytes = $null; Build = 0; Is64 = [Environment]::Is64BitOperatingSystem; IsArm = $false; Cpu = ''
                            Gpu = $null; GpuVramBytes = $null; GpuIntegrated = $false; GpuCount = 0; Drives = @(); Err = $null }
    $errs = @()
    $q = { param($c) try { @(Get-CimInstance $c -ErrorAction Stop) } catch { @() } }
    try {
        $ram = [long](@(& $q Win32_PhysicalMemory) | Measure-Object Capacity -Sum).Sum
        if (-not $ram) { $ram = [long](@(& $q Win32_ComputerSystem)[0].TotalPhysicalMemory) }
        if ($ram -gt 0) { $s.RamBytes = $ram }   # 0 means unread: left $null so it shows "?" and not "below minimum"
    } catch { $errs += 'ram' }
    try { $s.Build = [int](Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion' -ErrorAction Stop).CurrentBuild } catch { $errs += 'build' }
    try {
        $cpu = @(try { Get-CimInstance Win32_Processor -Property Name, Architecture -ErrorAction Stop } catch { })[0]   # only what is read: the full query takes ~1 s
        if ($cpu) { $s.Cpu = "$($cpu.Name)".Trim(); $s.IsArm = $cpu.Architecture -eq 12 }
    } catch { $errs += 'cpu' }
    # the machine's own architecture from the registry (read only): unlike $env:PROCESSOR_ARCHITECTURE it doesn't depend on emulation
    try {
        $arch = (Get-ItemProperty -LiteralPath 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Environment' -Name PROCESSOR_ARCHITECTURE -ErrorAction Stop).PROCESSOR_ARCHITECTURE
        if ("$arch" -eq 'ARM64') { $s.IsArm = $true }
    } catch {}

    try {
        # registry sizes can be REG_QWORD, REG_DWORD (read signed by PowerShell: 3 GB comes out negative) or REG_BINARY
        $size = { param($x)
            $v = $null
            if ($x -is [byte[]]) { if ($x.Length -ge 8) { $v = [long][BitConverter]::ToUInt64($x, 0) } elseif ($x.Length -ge 4) { $v = [long][BitConverter]::ToUInt32($x, 0) } }
            elseif ($x -is [int]) { $v = [long]$x -band 0xFFFFFFFFL }
            elseif ($null -ne $x) { $v = [long]$x }
            # under 1 MB is a value in MB or junk: not guessed
            if ($v -ge 1MB) { $v } else { $null } }
        $vcs = @(& $q Win32_VideoController)
        $amd = @($vcs | Where-Object { "$($_.PNPDeviceID)" -match 'VEN_1002' }).Count
        # not real cards: Microsoft adapters (VEN_1414), Hyper-V (VMBUS), software devices, VMware (VEN_15AD), the basic display driver
        $adapters = foreach ($v in $vcs) {
            $pnp = "$($v.PNPDeviceID)"; $name = "$($v.Name)".Trim()
            if ($pnp -match 'VEN_1414|VEN_15AD|\A(VMBUS|ROOT|SWD)\\' -or "$($v.InfFilename)" -eq 'display.inf') { continue }
            $vram = $null; $cls = $null
            try {
                $drv = (Get-ItemProperty -LiteralPath "HKLM:\SYSTEM\CurrentControlSet\Enum\$pnp" -Name Driver -ErrorAction Stop).Driver
                $cls = Get-ItemProperty -LiteralPath "HKLM:\SYSTEM\CurrentControlSet\Control\Class\$drv" -ErrorAction Stop
            } catch {}
            if ($cls) {
                try { $vram = & $size $cls.'HardwareInformation.qwMemorySize' } catch {}
                if (-not $vram) { try { $vram = & $size $cls.'HardwareInformation.MemorySize' } catch {} }
            }
            if (-not $vram -and $v.AdapterRAM -and [long]$v.AdapterRAM -lt (4GB - 1MB)) { $vram = & $size ([long]$v.AdapterRAM) }
            # integrated GPUs use shared memory, so their VRAM says little: Intel except Arc, the only AMD one next to a Radeon APU,
            # or Qualcomm Adreno on Windows on ARM (ACPI\QCOM...)
            $igpu = ($pnp -match 'VEN_8086' -and $name -notmatch '\bArc\b') -or ($pnp -match 'VEN_1002' -and $s.Cpu -match 'Radeon' -and $amd -eq 1) -or ($pnp -match 'QCOM')
            @{ Name = $name; PnpId = $pnp; VramBytes = $vram; Integrated = [bool]$igpu }
        }
        $real = @($adapters | Where-Object { $_ })
        $s.GpuCount = $real.Count
        $g = Select-CanRunGpu $real
        if ($g) { $s.Gpu = $g.Name; $s.GpuVramBytes = $g.VramBytes; $s.GpuIntegrated = [bool]$g.Integrated }
    } catch { $errs += 'gpu' }

    # fixed drives; Steam = holds a Steam library (same regex as the games tool)
    $roots = @()
    try {
        $steam = (Get-ItemProperty 'HKCU:\Software\Valve\Steam' -ErrorAction Stop).SteamPath -replace '/', '\'
        $libs = @($steam)
        $vdf = Join-Path $steam 'steamapps\libraryfolders.vdf'
        if (Test-Path -LiteralPath $vdf) { $libs += [regex]::Matches((Get-Content -LiteralPath $vdf -Raw -Encoding UTF8), '"path"\s+"([^"]+)"') | ForEach-Object { $_.Groups[1].Value -replace '\\\\', '\' } }
        $roots = @(foreach ($l in $libs) { try { ([IO.Path]::GetPathRoot($l)).TrimEnd('\').ToUpperInvariant() } catch {} })
    } catch {}
    try {
        $s.Drives = @(foreach ($d in [IO.DriveInfo]::GetDrives()) {
            try {
                if ($d.DriveType -ne 'Fixed' -or -not $d.IsReady) { continue }
                $n = $d.Name.TrimEnd('\').ToUpperInvariant()
                @{ Name = $n; FreeBytes = [long]$d.AvailableFreeSpace; Steam = $roots -contains $n }
            } catch {}
        })
    } catch { $errs += 'disk' }
    if ($errs) { $s.Err = $errs -join ', ' }
    $s
}

function Invoke-SteamGet([string]$Url) {
    if (-not (Test-SteamUrl $Url)) { return @{ Obj = $null; Err = 'bad' } }
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    $max = 2MB; $rs = $null
    try {
        $rq = [Net.HttpWebRequest]::Create($Url)
        $rq.Method = 'GET'; $rq.AllowAutoRedirect = $false; $rq.Timeout = 10000; $rq.ReadWriteTimeout = 10000
        $rq.UserAgent = 'OptiEleven'   # fixed: nothing about the user or the PC; no CookieContainer, so no cookies
        try { $rs = $rq.GetResponse() } catch [Net.WebException] {
            $ex = $_.Exception
            if ($ex.Status -eq 'Timeout') { return @{ Obj = $null; Err = 'timeout' } }
            # closed at once: .NET allows 2 connections per host, and an open error response holds one
            if ($ex.Response) { try { $code = [int]$ex.Response.StatusCode } finally { $ex.Response.Close() }; return @{ Obj = $null; Err = "http:$code" } }
            return @{ Obj = $null; Err = 'offline' }
        }
        if ([int]$rs.StatusCode -ne 200) { return @{ Obj = $null; Err = "http:$([int]$rs.StatusCode)" } }
        if ("$($rs.ContentType)" -notmatch 'json') { return @{ Obj = $null; Err = 'bad' } }
        # read at most 2 MB, checked before ConvertFrom-Json, and in 20 s at most (the timeouts above count per read)
        $st = $rs.GetResponseStream(); $ms = [IO.MemoryStream]::new(); $buf = [byte[]]::new(65536); $sw = [Diagnostics.Stopwatch]::StartNew()
        while (($n = $st.Read($buf, 0, $buf.Length)) -gt 0) {
            if ($ms.Length + $n -gt $max) { return @{ Obj = $null; Err = 'toobig' } }
            if ($sw.ElapsedMilliseconds -gt 20000) { return @{ Obj = $null; Err = 'timeout' } }
            $ms.Write($buf, 0, $n)
        }
        $txt = [Text.Encoding]::UTF8.GetString($ms.ToArray())
        try { @{ Obj = ($txt | ConvertFrom-Json); Err = $null } } catch { @{ Obj = $null; Err = 'bad' } }
    } catch [IO.IOException] { @{ Obj = $null; Err = 'timeout' } }
    catch { @{ Obj = $null; Err = 'offline' } }
    finally { if ($rs) { $rs.Close() } }
}

# ---------- page
function New-CanRunPage {
    # CrSeq is never reset: a page rebuilt while a search is on its way must still drop that old answer
    if ($null -eq $script:CrSeq) { $script:CrSeq = 0 }
    $script:CrSpec = $null; $script:CrMin = $null; $script:CrRec = $null; $script:CrDrive = $null; $script:CrPending = $null
    $root = [Windows.Controls.StackPanel]::new()
    $intro = New-Text 'Compara los requisitos de un juego con tu equipo. Solo consulta: no cambia nada.' 14 'Muted'
    $intro.Margin = '0,0,0,12'
    [void]$root.Children.Add($intro)
    [void]$root.Children.Add((New-Ruled))

    # this PC, read once in the background
    [void]$root.Children.Add((New-Section 'Tu PC'))
    $script:CrPc = [Windows.Controls.StackPanel]::new()
    [void]$script:CrPc.Children.Add((New-Loader 'Leyendo el equipo...'))
    [void]$root.Children.Add($script:CrPc)
    $work = [scriptblock]::Create("function Select-CanRunGpu {`n${function:Select-CanRunGpu}`n}`nfunction Get-CanRunSpec {`n${function:Get-CanRunSpec}`n}`nGet-CanRunSpec")
    Start-Bg $work @() { param($r) Show-CanRunSpec @($r)[0] }

    # Steam: nothing goes out while typing or when the page opens, only on Search
    [void]$root.Children.Add((New-Section 'Buscar en Steam'))
    $sp = [Windows.Controls.StackPanel]::new(); $sp.Orientation = 'Horizontal'
    $script:CrBox = [Windows.Controls.TextBox]::new(); $script:CrBox.Style = $window.FindResource('Field'); $script:CrBox.Height = 36; $script:CrBox.Width = 320
    $script:CrBox.Margin = '0,0,8,0'; $script:CrBox.MaxLength = 100
    $script:CrBox.ToolTip = (T 'Nombre del juego'); [Windows.Automation.AutomationProperties]::SetName($script:CrBox, (T 'Nombre del juego'))
    $script:CrBox.Add_KeyDown({ param($s, $e) if ($e.Key -eq 'Return') { Start-CanRunSearch } })
    $script:CrFind = New-Btn 'Buscar' -Primary
    $script:CrFind.Add_Click({ Start-CanRunSearch })
    [void]$sp.Children.Add($script:CrBox); [void]$sp.Children.Add($script:CrFind)
    [void]$root.Children.Add($sp)
    $script:PageSearch = $script:CrBox   # Ctrl+F focuses it, Esc empties it (OptiEleven.ps1 keeps it for later visits)
    $priv = New-Text 'Se conecta a store.steampowered.com solo al pulsar Buscar. Envía lo que buscas; tu hardware no se envía.' 13 'Muted'; $priv.Margin = '0,6,0,0'
    [void]$root.Children.Add($priv)
    $script:CrChange = New-Btn 'Desactivar la búsqueda en Steam'; $script:CrChange.Margin = '0,6,0,0'; $script:CrChange.HorizontalAlignment = 'Left'
    $script:CrChange.Add_Click({ Set-CanRunChoice 'never' })
    [void]$root.Children.Add($script:CrChange)

    # first search: ask once (Glass panel inside the page, not another window)
    $script:CrAsk = [Windows.Controls.Border]::new(); $script:CrAsk.CornerRadius = 8; $script:CrAsk.Padding = '16'; $script:CrAsk.Margin = '0,10,0,0'; $script:CrAsk.BorderThickness = 1
    $script:CrAsk.SetResourceReference([Windows.Controls.Border]::BackgroundProperty, 'Glass'); $script:CrAsk.SetResourceReference([Windows.Controls.Border]::BorderBrushProperty, 'GlassEdge')
    $ag = New-Cols @('40', '*')
    [void](Add-At $ag (New-Icon 'globe' 22 'Ink2') 0)
    $as = [Windows.Controls.StackPanel]::new()
    [void]$as.Children.Add((New-Text 'OptiEleven pregunta a la tienda de Steam (Valve) por el juego. Valve verá tu IP, lo que buscas y el juego que elijas. Tu hardware no se envía. Tu elección se recuerda y puedes cambiarla en esta página.' 14 'Ink'))
    $ab = [Windows.Controls.StackPanel]::new(); $ab.Orientation = 'Horizontal'; $ab.Margin = '0,10,0,0'
    $b1 = New-Btn 'Permitir' -Primary; $b1.Add_Click({ Set-CanRunChoice 'allow' })
    $script:CrAllow = $b1   # gets the keyboard focus when the panel appears
    # "not now" is only for this time; "turn off" is the same choice as the button above, with the same words
    $b2 = New-Btn 'Ahora no'; $b2.Margin = '8,0,0,0'
    $b2.Add_Click({ $script:CrAsk.Visibility = 'Collapsed'; $script:CrPending = $null; Set-CanRunStatus (T 'No se ha conectado con Steam.') })
    $b3 = New-Btn 'Desactivar la búsqueda en Steam'; $b3.Margin = '8,0,0,0'; $b3.Add_Click({ Set-CanRunChoice 'never' })
    foreach ($b in $b1, $b2, $b3) { [void]$ab.Children.Add($b) }
    [void]$as.Children.Add($ab)
    [void](Add-At $ag $as 1)
    $script:CrAsk.Child = $ag; $script:CrAsk.Visibility = 'Collapsed'
    [void]$root.Children.Add($script:CrAsk)

    # "never": search off, paste still works, and it can be turned back on here
    $script:CrNever = [Windows.Controls.StackPanel]::new(); $script:CrNever.Orientation = 'Horizontal'; $script:CrNever.Margin = '0,10,0,0'
    $nt = New-Text 'Conexión con Steam desactivada.' 14 'Muted'; $nt.VerticalAlignment = 'Center'; $nt.Margin = '0,0,12,0'
    $bOn = New-Btn 'Activar la búsqueda en Steam'; $bOn.Add_Click({ Set-CanRunChoice 'allow' })
    [void]$script:CrNever.Children.Add($nt); [void]$script:CrNever.Children.Add($bOn)
    [void]$root.Children.Add($script:CrNever)

    # status line, read aloud by screen readers when it changes; a DockPanel so long messages wrap instead of being cut
    $st = [Windows.Controls.DockPanel]::new(); $st.Margin = '0,10,0,0'; $st.LastChildFill = $true
    $script:CrStatusIcon = New-Icon 'wifi-x' 16 'Muted'; $script:CrStatusIcon.Margin = '0,0,8,0'; $script:CrStatusIcon.Visibility = 'Collapsed'
    [Windows.Controls.DockPanel]::SetDock($script:CrStatusIcon, 'Left')
    $script:CrStatus = New-Text '' 14 'Muted'; $script:CrStatus.TextWrapping = 'Wrap'
    try { [Windows.Automation.AutomationProperties]::SetLiveSetting($script:CrStatus, 'Polite') } catch {}   # .NET 4.7.1 and later
    [void]$st.Children.Add($script:CrStatusIcon); [void]$st.Children.Add($script:CrStatus)
    [void]$root.Children.Add($st)
    $script:CrResults = [Windows.Controls.WrapPanel]::new(); $script:CrResults.Margin = '0,8,0,0'
    [void]$root.Children.Add($script:CrResults)
    $script:CrOpen = New-Btn 'Abrir en Steam'; $script:CrOpen.HorizontalAlignment = 'Left'; $script:CrOpen.Margin = '0,8,0,0'; $script:CrOpen.Visibility = 'Collapsed'
    $script:CrOpen.Add_Click({ try { Open-CanRunUrl (Get-SteamStoreUrl "$($script:CrOpen.Tag)") } catch { Write-Log 'No se pudo abrir el navegador.' 'WARN'; Set-CanRunStatus (T 'No se pudo abrir el navegador.') 'Red' } })
    [void]$root.Children.Add($script:CrOpen)

    # result, right under the Steam search that fills it (not below the paste box, where it looked as if nothing happened)
    $script:CrResult = [Windows.Controls.StackPanel]::new(); $script:CrResult.Margin = '0,14,0,0'
    [void]$root.Children.Add($script:CrResult)

    # paste: no network, no background work
    [void]$root.Children.Add((New-Section 'O pega los requisitos'))
    $script:CrPaste = [Windows.Controls.TextBox]::new(); $script:CrPaste.Style = $window.FindResource('Field')
    $script:CrPaste.AcceptsReturn = $true; $script:CrPaste.TextWrapping = 'Wrap'; $script:CrPaste.MaxLength = 8000; $script:CrPaste.Height = 140
    $script:CrPaste.VerticalContentAlignment = 'Top'; $script:CrPaste.VerticalScrollBarVisibility = 'Auto'
    $script:CrPaste.ToolTip = (T 'Pega aquí los requisitos mínimos y recomendados'); [Windows.Automation.AutomationProperties]::SetName($script:CrPaste, (T 'Pega aquí los requisitos mínimos y recomendados'))
    [void]$root.Children.Add($script:CrPaste)
    $bCmp = New-Btn 'Comprobar'; $bCmp.HorizontalAlignment = 'Left'; $bCmp.Margin = '0,8,0,0'
    $bCmp.Add_Click({
        $t = ConvertFrom-ReqHtml $script:CrPaste.Text
        if (-not $t) { Set-CanRunStatus (T 'Pega primero los requisitos del juego.'); return }
        $script:CrSeq++   # a Steam answer still on its way must not overwrite this
        $s = Split-ReqText $t
        Set-CanRunReq '' $s.Min $s.Rec $null
    })
    [void]$root.Children.Add($bCmp)

    $foot = New-Text "Los requisitos los escribe el estudio del juego. El rendimiento real depende de la resolución, los ajustes y los drivers.`nOptiEleven no está afiliado a Valve ni a Steam." 13 'Muted'
    $foot.Margin = '0,16,0,0'
    [void]$root.Children.Add($foot)
    Update-CanRunConsentUi
    # the page is built once and cached: a game name sent from My games ($script:CrPrefill) is picked up each time it is shown
    $root.Add_IsVisibleChanged({ param($s, $e) if ($e.NewValue) { Use-CanRunPrefill } })
    $root
}

function Use-CanRunPrefill {
    # read once and cleared, so a later visit from the menu doesn't fill it again
    $p = "$($script:CrPrefill)".Trim(); $script:CrPrefill = $null
    if (-not $p) { return }
    if ($p.Length -gt $script:CrBox.MaxLength) { $p = $p.Substring(0, $script:CrBox.MaxLength) }
    # the old game's answer no longer applies: dropped, and a search still on its way is ignored
    $script:CrSeq++; $script:CrPending = $null; $script:CrAsk.Visibility = 'Collapsed'
    $script:CrResults.Children.Clear(); $script:CrOpen.Visibility = 'Collapsed'
    $script:CrResult.Children.Clear(); $script:CrMin = $null; $script:CrRec = $null; $script:CrName = $null
    $script:CrBox.Text = $p; $script:CrBox.CaretIndex = $p.Length
    # only filled in, never searched: nothing goes to Steam until the user presses Search (and has allowed it)
    if ($script:CrBox.IsEnabled) { [void]$script:CrBox.Focus(); Set-CanRunStatus (T 'Pulsa Buscar para ver los requisitos de este juego en Steam.') }
    else { Set-CanRunStatus (T 'La búsqueda en Steam está desactivada: pega los requisitos abajo.') }
}

function Open-CanRunUrl([string]$Url) {
    # only a Steam store page built from a numeric app id by Get-SteamStoreUrl
    if ($Url -notmatch '\Ahttps://store\.steampowered\.com/app/[0-9]{1,10}/\z') { throw "Refused URL: $Url" }
    # through Explorer so the browser doesn't inherit administrator rights (same as filecheck and the battery report in repair)
    # shortcut: relies on Explorer running unelevated and opening URLs, the repo's usual pattern; upgrade with the rest of the repo if that changes
    Start-Process explorer.exe -ArgumentList "`"$Url`""
}

function Set-CanRunStatus([string]$Text, [string]$Brush = 'Muted', [switch]$Offline) {
    # $Text comes already translated (and filled in) by the caller; $Offline shows the wifi-x icon
    $script:CrStatus.Text = $Text
    $script:CrStatus.SetResourceReference($FgProp, $Brush)
    $script:CrStatusIcon.Visibility = if ($Offline) { 'Visible' } else { 'Collapsed' }
    Set-IconBrush $script:CrStatusIcon $Brush
    # LiveSetting alone is silent in WPF: the change has to be raised (.NET 4.7.1 and later)
    if ($Text) { try { ([Windows.Automation.Peers.UIElementAutomationPeer]::CreatePeerForElement($script:CrStatus)).RaiseAutomationEvent([Windows.Automation.Peers.AutomationEvents]::LiveRegionChanged) } catch {} }
}

function Update-CanRunConsentUi {
    $c = Get-CanRunConsent
    $on = $c -ne 'never'
    $script:CrBox.IsEnabled = $on; $script:CrFind.IsEnabled = $on
    $script:CrNever.Visibility = if ($on) { 'Collapsed' } else { 'Visible' }
    $script:CrChange.Visibility = if ($c -eq 'allow') { 'Visible' } else { 'Collapsed' }
}

function Set-CanRunChoice([string]$Value) {
    # kept in memory first: if saving fails (read-only folder, a link in the way), "never" still holds until OptiEleven closes
    $script:CrChoice = $Value
    $saved = $true
    try { Set-CanRunConsent $Value } catch { $saved = $false; Write-Log 'No se pudo guardar tu elección.' 'WARN' }
    $script:CrAsk.Visibility = 'Collapsed'
    Update-CanRunConsentUi
    $note = if ($saved) { '' } else { ' ' + (T 'No se pudo guardar tu elección: vale hasta que cierres OptiEleven.') }
    if ($Value -eq 'never') { $script:CrPending = $null; $script:CrSeq++; $script:CrResults.Children.Clear(); Set-CanRunStatus ((T 'Conexión con Steam desactivada.') + $note) $(if ($saved) { 'Muted' } else { 'Red' }); return }
    if (-not $saved) { Set-CanRunStatus $note.Trim() 'Red' }
    if ($script:CrPending) { $t = $script:CrPending; $script:CrPending = $null; Invoke-CanRunSearch $t }
    elseif ($saved) { Set-CanRunStatus '' }
}

function Show-CanRunSpec($s) {
    $script:CrPc.Children.Clear()
    # never stuck on the loader: with nothing read, an empty spec still lets the table (and pasting) work with "?"
    if (-not $s) {
        $s = [pscustomobject]@{ RamBytes = $null; Build = 0; Is64 = [Environment]::Is64BitOperatingSystem; IsArm = $false; Cpu = ''
                                Gpu = $null; GpuVramBytes = $null; GpuIntegrated = $false; GpuCount = 0; Drives = @(); Err = 'all' }
    }
    if ($s.Err) { $w = New-Text 'Parte del equipo no se pudo leer: sale como «?».' 13 'Red'; $w.Margin = '0,0,0,4'; [void]$script:CrPc.Children.Add($w) }
    $script:CrSpec = $s
    $gb = { param($b) if ($b) { '{0:0.#} GB' -f ($b / 1GB) } else { '?' } }
    $parts = @($s.Cpu, "$(& $gb $s.RamBytes) RAM")
    if ($s.Gpu) { $parts += "$($s.Gpu) ($(& $gb $s.GpuVramBytes))" }
    if ($s.Build) { $parts += "Windows $(if ($s.Build -ge 22000) { '11' } else { '10' }) (build $($s.Build))" }
    $line = [Windows.Controls.TextBlock]::new(); $line.TextWrapping = 'Wrap'; $line.FontSize = 14; $line.SetResourceReference($FgProp, 'Ink')
    $line.Text = (@($parts | Where-Object { $_ }) -join ' · ')
    [void]$script:CrPc.Children.Add($line)
    if ($s.Gpu) { $g = New-Text '' 13 'Muted'; $g.Text = (T 'Comparado con: {0}') -f $s.Gpu; $g.Margin = '0,4,0,0'; [void]$script:CrPc.Children.Add($g) }
    if (-not $s.Gpu) { $g = New-Text 'No se encontró una tarjeta gráfica: la memoria de vídeo sale como «?».' 13 'Muted'; $g.Margin = '0,4,0,0'; [void]$script:CrPc.Children.Add($g) }
    if ($s.GpuIntegrated) { $g = New-Text 'Gráfica integrada: usa memoria compartida, así que la memoria de vídeo sale como «?».' 13 'Muted'; $g.Margin = '0,4,0,0'; [void]$script:CrPc.Children.Add($g) }
    if ($s.IsArm) { $a = New-Text 'Windows en ARM: los juegos x64 van emulados y muchos antitrampas no funcionan.' 13 'Red'; $a.Margin = '0,4,0,0'; [void]$script:CrPc.Children.Add($a) }
    # default drive for the disk row: the Steam library with most free space, else the system drive
    $drives = @($s.Drives)
    $pick = @($drives | Where-Object { $_.Steam } | Sort-Object { $_.FreeBytes } -Descending)[0]
    if (-not $pick) { $pick = @($drives | Where-Object { $_.Name -eq "$env:SystemDrive".ToUpperInvariant() })[0] }
    if (-not $pick) { $pick = $drives[0] }
    $script:CrDrive = $pick
    if ($script:CrMin) { Show-CanRunTable }
}

function Start-CanRunSearch {
    $t = "$($script:CrBox.Text)".Trim()
    if (-not $t) { Set-CanRunStatus (T 'Escribe el nombre de un juego.'); return }
    switch (Get-CanRunConsent) {
        'never' { Update-CanRunConsentUi; return }
        'ask'   {
            # keyboard and screen reader users are told there is a choice to make, and land on it
            $script:CrPending = $t; $script:CrAsk.Visibility = 'Visible'
            Set-CanRunStatus (T 'Elige si OptiEleven puede preguntar a Steam.')
            [void]$script:CrAllow.Focus(); return
        }
    }
    Invoke-CanRunSearch $t
}

function New-CanRunNetWork([string]$Tail) {
    # the background runspace sees none of the panel's functions: the ones it needs travel as text. The remote JSON is read and
    # cleaned there too, so a slow or hostile answer never runs on the window's thread.
    $fns = 'Test-SteamUrl', 'Invoke-SteamGet', 'ConvertFrom-ReqHtml', 'Split-ReqText', 'Read-SteamSearch', 'Read-SteamDetails', 'Get-SteamReqBlocks'
    $code = ($fns | ForEach-Object { "function $_ {`n$((Get-Item "function:$_").ScriptBlock)`n}" }) -join "`n"
    [scriptblock]::Create("param(`$A)`n$code`n$Tail")
}

function Invoke-CanRunSearch([string]$Term) {
    try { $url = Get-SteamSearchUrl $Term } catch { Set-CanRunStatus (T 'Escribe entre 1 y 100 caracteres.'); return }
    $seq = ++$script:CrSeq
    $script:CrResults.Children.Clear(); $script:CrOpen.Visibility = 'Collapsed'
    Set-CanRunStatus (T 'Buscando en Steam...')
    $work = New-CanRunNetWork '$res = Invoke-SteamGet $A.Url; @{ Seq = $A.Seq; Err = $res.Err; Items = $(if (-not $res.Err) { Read-SteamSearch $res.Obj } else { @() }) }'
    Start-Bg $work @(@{ Url = $url; Seq = $seq }) { param($r) Show-CanRunSearch @($r)[0] }
}

function Show-CanRunErr([string]$Err) {
    switch -Regex ($Err) {
        '^offline$' { Set-CanRunStatus (T 'Sin conexión con Steam. Comprueba tu conexión a Internet.') 'Red' -Offline }
        '^timeout$' { Set-CanRunStatus (T 'Steam tardó demasiado en responder. Inténtalo de nuevo.') 'Red' }
        # 407: a company proxy that wants a login; 429 and 5xx: Steam is busy or rate-limiting, waiting helps
        '^http:407$' { Set-CanRunStatus (T 'El proxy de tu red bloquea la conexión con Steam (HTTP 407). Pega los requisitos abajo.') 'Red' }
        '^http:(429|5\d\d)$' { Set-CanRunStatus ((T 'Steam no responde ahora (HTTP {0}). Espera unos minutos o pega los requisitos abajo.') -f ($Err -replace '^http:', '')) 'Red' }
        '^http:'    { Set-CanRunStatus ((T 'Steam respondió con un error (HTTP {0}).') -f ($Err -replace '^http:', '')) 'Red' }
        default     { Set-CanRunStatus (T 'Steam devolvió una respuesta no válida.') 'Red' }
    }
}

function Show-CanRunSearch($r) {
    if ($r -and $r.Seq -ne $script:CrSeq) { return }   # an older search, or the user pasted meanwhile
    if (-not $r) { Show-CanRunErr 'bad'; return }
    if ($r.Err) { Show-CanRunErr $r.Err; return }
    $items = @($r.Items)
    if (-not $items.Count) { Set-CanRunStatus (T 'No se encontró ningún juego con ese nombre.'); return }
    Set-CanRunStatus (T 'Elige el juego:')
    foreach ($it in $items) {
        $b = [Windows.Controls.Button]::new(); $b.Style = $window.FindResource('Btn'); $b.Margin = '0,0,8,8'; $b.Tag = $it.Id
        $tb = [Windows.Controls.TextBlock]::new(); $tb.Text = $it.Name   # remote text: only ever into .Text
        $b.Content = $tb; Set-BtnLabel $b $tb
        $b.Add_Click({ param($src) Start-CanRunDetails $src.Tag })
        [void]$script:CrResults.Children.Add($b)
    }
}

function Start-CanRunDetails($AppId) {
    try { $url = Get-SteamDetailsUrl "$AppId" } catch { Show-CanRunErr 'bad'; return }
    if ((Get-CanRunConsent) -ne 'allow') { Update-CanRunConsentUi; return }
    $seq = ++$script:CrSeq
    $script:CrOpen.Visibility = 'Collapsed'
    Set-CanRunStatus (T 'Leyendo los requisitos en Steam...')
    $work = New-CanRunNetWork @'
$res = Invoke-SteamGet $A.Url
$d = if (-not $res.Err) { Read-SteamDetails $res.Obj $A.Id } else { $null }
@{ Seq = $A.Seq; Id = $A.Id; Err = $res.Err; Det = $d; Blocks = $(if ($d -and $d.Ok) { Get-SteamReqBlocks $d } else { $null }) }
'@
    Start-Bg $work @(@{ Url = $url; Seq = $seq; Id = "$AppId" }) { param($r) Show-CanRunDetails @($r)[0] }
}

function Show-CanRunDetails($r) {
    if ($r -and $r.Seq -ne $script:CrSeq) { return }
    if (-not $r) { Show-CanRunErr 'bad'; return }
    if ($r.Err) { Show-CanRunErr $r.Err; return }
    $d = $r.Det
    if (-not $d -or -not $d.Ok) { Show-CanRunErr 'bad'; return }
    $script:CrOpen.Tag = $r.Id; $script:CrOpen.Visibility = 'Visible'
    if (-not $d.MinText -and -not $d.RecText) {
        $script:CrResult.Children.Clear(); $script:CrMin = $null
        Set-CanRunStatus (T 'Steam no publica los requisitos de este juego. Búscalos en su página y pégalos abajo.')
        return
    }
    Set-CanRunReq $d.Name $r.Blocks.Min $r.Blocks.Rec $r.Id
}

function Set-CanRunReq([string]$Name, [string]$MinText, [string]$RecText, $AppId) {
    $script:CrName = $Name; $script:CrRaw = (@($MinText, $RecText) | Where-Object { $_ }) -join "`n`n"
    $script:CrMin = Read-ReqText $MinText
    $script:CrRec = if ($RecText) { Read-ReqText $RecText } else { $null }
    if (-not $AppId) { $script:CrOpen.Visibility = 'Collapsed'; $script:CrResults.Children.Clear() }
    if ($script:CrMin.Found -eq 0 -and (-not $script:CrRec -or $script:CrRec.Found -eq 0)) { Set-CanRunStatus (T 'No se entendió ningún requisito. Compáralo tú con el texto de abajo.') }
    elseif (-not $script:CrRec) { Set-CanRunStatus (T 'Solo hay requisitos mínimos: el recomendado no está publicado.') }
    else { Set-CanRunStatus '' }
    Show-CanRunTable
}

function Show-CanRunTable {
    $box = $script:CrResult; $box.Children.Clear()
    if (-not $script:CrMin) { return }
    if ($script:CrName) {
        $h = New-Text '' 19 'Ink' 'SemiBold'; $h.FontFamily = $window.FindResource('Display'); $h.Text = $script:CrName; $h.Margin = '0,0,0,8'   # remote text
        [void]$box.Children.Add($h)
    }
    if (-not $script:CrSpec) { [void]$box.Children.Add((New-Loader 'Leyendo el equipo...')); return }

    # disk: which drive to compare with; changing it recalculates
    $drives = @($script:CrSpec.Drives)
    if ($drives.Count) {
        $dr = New-Cols @('Auto', 'Auto'); $dr.Margin = '0,0,0,8'
        $dl = New-Text 'Unidad para el espacio en disco:' 13.5 'Muted'; $dl.VerticalAlignment = 'Center'; $dl.Margin = '0,0,10,0'; [void](Add-At $dr $dl 0)
        $cb = [Windows.Controls.ComboBox]::new(); $cb.MinWidth = 160
        [Windows.Automation.AutomationProperties]::SetName($cb, (T 'Unidad para el espacio en disco:'))
        foreach ($d in $drives) {
            $ci = [Windows.Controls.ComboBoxItem]::new(); $ci.Content = "$($d.Name) $('{0:0.#} GB' -f ($d.FreeBytes / 1GB))"; $ci.Tag = $d
            [void]$cb.Items.Add($ci)
            if ($script:CrDrive -and $d.Name -eq $script:CrDrive.Name) { $cb.SelectedItem = $ci }
        }
        # only the rows are redrawn: the combo stays, so keyboard focus stays on it
        $cb.Add_SelectionChanged({ param($src) if ($src.SelectedItem) { $script:CrDrive = $src.SelectedItem.Tag; Show-CanRunRows } })
        [void](Add-At $dr $cb 1)
        [void]$box.Children.Add($dr)
    }
    $script:CrRows = [Windows.Controls.StackPanel]::new()
    [void]$box.Children.Add($script:CrRows)
    Show-CanRunRows
    # the result is above the paste box: brought into view so a check from the paste box isn't missed
    try { $box.UpdateLayout(); $box.BringIntoView() } catch {}
}

function Show-CanRunRows {
    $box = $script:CrRows; $box.Children.Clear()
    $names = @{ os = 'Windows'; x64 = '64 bits'; ram = 'Memoria RAM'; disk = 'Espacio en disco'; vram = 'Memoria de vídeo'; dx = 'DirectX'; cpu = 'Procesador'; gpu = 'Tarjeta gráfica' }
    $states = @{
        rec     = @('check', 'Green', 'Cumple el recomendado')
        min     = @('check', 'Green', 'Cumple el mínimo')
        no      = @('x-circle', 'Red', 'No cumple el mínimo')
        unknown = @($null, 'Muted', 'No se sabe')
        check   = @($null, 'Muted', 'Compruébalo tú')
    }
    $cell = { param($text, $brush, $weight)
        $t = [Windows.Controls.TextBlock]::new(); $t.Text = $text; $t.TextWrapping = 'Wrap'; $t.FontSize = 13.5; $t.Margin = '0,0,12,0'; $t.VerticalAlignment = 'Center'
        $t.SetResourceReference($FgProp, $brush); if ($weight) { $t.FontWeight = $weight }
        $t }
    $rows = @(Get-CanRunRows $script:CrMin $script:CrRec $script:CrSpec $script:CrDrive)
    # the answer first, in one line; the table below shows why
    $v = Get-CanRunVerdict $rows
    $vt = switch ($v.Kind) {
        'no'    { (T 'Tu PC no llega al mínimo en: {0}.') -f (@($v.Keys | ForEach-Object { T $names[$_] }) -join ', ') }
        'rec'   { T 'Tu PC cumple el recomendado.' }
        'min'   { T 'Tu PC cumple el mínimo.' }
        default { T 'No se pudo comparar: mira la tabla.' }
    }
    $vb = switch ($v.Kind) { 'no' { 'Red' } 'none' { 'Muted' } default { 'Green' } }
    $vl = New-Text '' 16 $vb 'SemiBold'; $vl.Text = $vt; $vl.TextWrapping = 'Wrap'
    [void]$box.Children.Add($vl)
    $vn = New-Text 'El procesador y la gráfica compáralos tú.' 13 'Muted'; $vn.Margin = '0,2,0,10'
    [void]$box.Children.Add($vn)

    # 190: icon + "Cumple el recomendado" no longer cut
    $hdr = New-Cols @('120', '*', '*', '*', '190'); $hdr.Margin = '0,0,0,6'
    $i = 0
    foreach ($c in 'Requisito', 'Mínimo', 'Recomendado', 'Tu PC', 'Estado') { [void](Add-At $hdr (& $cell (T $c) 'Muted' 'SemiBold') $i); $i++ }
    [void]$box.Children.Add($hdr)
    [void]$box.Children.Add((New-Ruled))

    foreach ($row in $rows) {
        $b = [Windows.Controls.Border]::new(); $b.SetResourceReference([Windows.Controls.Border]::BorderBrushProperty, 'Rule'); $b.BorderThickness = '0,0,0,1'; $b.Padding = '0,8'
        $g = New-Cols @('120', '*', '*', '*', '190')
        [void](Add-At $g (& $cell (T $names[$row.Key]) 'Ink' 'SemiBold') 0)
        # the requirement texts come from Steam or the paste: straight into .Text, never through T or a format string
        [void](Add-At $g (& $cell $(if ($row.MinText) { $row.MinText } else { '?' }) 'Ink2') 1)
        $rt = if (-not $script:CrRec) { T 'No publicado' } elseif ($row.RecText) { $row.RecText } else { '?' }
        [void](Add-At $g (& $cell $rt 'Ink2') 2)
        [void](Add-At $g (& $cell $(if ($row.PcText) { $row.PcText } else { '?' }) 'Ink2') 3)
        $sd = $states[$row.State]
        # a grid and not a horizontal StackPanel: inside a StackPanel the text never wraps and gets cut
        $sp = New-Cols @('Auto', '*'); $sp.VerticalAlignment = 'Center'
        if ($sd[0]) { $ic = New-Icon $sd[0] 15 $sd[1] } else { $ic = & $cell '?' 'Muted' 'Bold' }
        $ic.Margin = '0,0,6,0'; [void](Add-At $sp $ic 0)
        [void](Add-At $sp (& $cell (T $sd[2]) $sd[1]) 1)
        [void](Add-At $g $sp 4)
        $b.Child = $g
        [void]$box.Children.Add($b)
    }

    if ($script:CrMin.Found -eq 0 -and $script:CrRaw) {
        # nothing understood: show the cleaned text so the user can compare by hand
        $raw = [Windows.Controls.TextBlock]::new(); $raw.Text = $script:CrRaw; $raw.TextWrapping = 'Wrap'; $raw.FontSize = 13; $raw.Margin = '0,10,0,0'
        $raw.SetResourceReference($FgProp, 'Muted')
        [void]$box.Children.Add($raw)
    }
}

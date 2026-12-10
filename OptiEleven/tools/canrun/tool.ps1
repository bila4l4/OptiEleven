# "Can my PC run it?" tool: a game's system requirements (from the Steam store or pasted) next to this PC.
# Read-only: nothing here changes the PC, so nothing asks for admin. The only network use is the Steam store,
# and only after the user presses Search and allowed it once; the PC's hardware is never sent.

# ---------- pure helpers (no WPF, no globals: the tests load them on their own)
function ConvertFrom-ReqHtml([string]$Html) {
    if (-not $Html) { return '' }
    $t = [regex]::Replace($Html, '(?is)<(script|style)\b.*?</\1\s*>', ' ')
    $t = [regex]::Replace($t, '(?i)<br\s*/?>|</li\s*>|</p\s*>', "`n")
    $t = [regex]::Replace($t, '<[^>]*>', ' ')
    $t = [Net.WebUtility]::HtmlDecode($t)
    $t = [regex]::Replace($t, '[\x00-\x09\x0B-\x1F\x7F]', ' ')   # control characters, all but \n
    $t = [regex]::Replace($t, '[  ]+', ' ')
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
    $num = '(\d+(?:[.,]\d+)?)\s*(GB|MB|TB)\b'
    $vramRx = "(?i)$num\s*(?:of\s+|de\s+)?(?:VRAM|video\s+memory|memoria\s+de\s+v[ií]deo)"
    $labels = [ordered]@{
        vram = 'VRAM'
        disk = 'Hard\s+Disk\s+Space|Hard\s+Drive|Disk\s+Space|Storage|Almacenamiento|Disco\s+duro|Espacio\s+en\s+disco'
        ram  = 'Memory|Memoria|RAM'
        os   = 'Sistema\s+operativo|OS|SO'
        cpu  = 'Processor|Procesador|CPU'
        gpu  = 'Video\s+Card|Tarjeta\s+gr[aá]fica|Graphics|Gr[aá]ficos|Video'
        dx   = 'DirectX'
    }
    # comma or dot as decimal mark; binary units (1 GB = 1024^3)
    $bytes = { param($Num, $Unit)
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
        if ($m.Success) { $r.VramBytes = & $bytes $m.Groups[1].Value $m.Groups[2].Value }
    }
    # no label (one paragraph, or a bare value): "8 GB RAM", "16 GB de memoria", "50 GB available space"
    if ($null -eq $r.RamBytes) {
        $m = [regex]::Match("$Text", "(?i)$num\s*(?:de\s+)?(?:RAM|memor(?:y|ia))\b")
        if ($m.Success) { $r.RamBytes = & $bytes $m.Groups[1].Value $m.Groups[2].Value }
    }
    if ($null -eq $r.DiskBytes) {
        $m = [regex]::Match("$Text", "(?i)$num\s*(?:of\s+|de\s+)?(?:available\s+(?:disk\s+|hard\s+drive\s+)?space|espacio\s+(?:libre|disponible))")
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
        # "32/64-bit" accepts both, so it doesn't require 64 bits
        if ($osText -match '(?i)64[- ]?bits?|x64' -and $osText -notmatch '(?i)32') { $r.Needs64 = $true }
    }
    if ($null -eq $r.Needs64 -and "$Text" -match '(?im)^.*\b(requires?|requiere)\b.*64[- ]?bits?') { $r.Needs64 = $true }

    $r.Found = @($r.RamBytes, $r.DiskBytes, $r.VramBytes, $r.WinMin, $r.Needs64, $r.DirectX, $r.Cpu, $r.Gpu | Where-Object { $null -ne $_ }).Count
    $r
}

function Select-CanRunGpu([object[]]$Adapters) {
    # VEN_1414 is Microsoft (Basic Display, Remote Desktop): not a real graphics card
    $best = $null
    foreach ($a in @($Adapters)) {
        if (-not $a -or "$($a.PnpId)" -match 'VEN_1414') { continue }
        $v = if ($null -eq $a.VramBytes) { 0 } else { [double]$a.VramBytes }
        $bv = if ($null -eq $best -or $null -eq $best.VramBytes) { 0 } else { [double]$best.VramBytes }
        if ($null -eq $best -or $v -gt $bv) { $best = $a }
    }
    $best
}

function Compare-ReqBytes($Need, $Have, [double]$Slack) {
    if ($null -eq $Need -or $null -eq $Have) { return 'unknown' }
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
           Cmp = { param($r) Compare-ReqBytes $r.VramBytes $Spec.GpuVramBytes 0.05 } }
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
    if ($AppId -notmatch '\A\d{1,10}\z') { throw "Not a Steam app id: '$AppId'" }
    "https://store.steampowered.com/api/appdetails?appids=$AppId&l=english&filters=basic"
}

function Get-SteamStoreUrl([string]$AppId) {
    if ($AppId -notmatch '\A\d{1,10}\z') { throw "Not a Steam app id: '$AppId'" }
    "https://store.steampowered.com/app/$AppId/"
}

function Read-SteamSearch($Obj) {
    $out = @()
    foreach ($it in @($Obj.items)) {
        if ($out.Count -ge 8) { break }
        $id = 0
        if (-not $it -or "$($it.id)" -notmatch '\A\d{1,10}\z' -or -not [int]::TryParse("$($it.id)", [ref]$id)) { continue }
        $name = "$($it.name)".Trim()
        if (-not $name) { continue }
        if ($name.Length -gt 120) { $name = $name.Substring(0, 120) }
        $out += @{ Id = $id; Name = $name }
    }
    , $out
}

function Read-SteamDetails($Obj, [string]$AppId) {
    $e = if ($Obj -and $AppId) { $Obj.$AppId } else { $null }
    if (-not $e -or $e.success -ne $true) { return @{ Ok = $false; Name = ''; MinText = ''; RecText = '' } }
    $name = "$($e.data.name)".Trim(); if ($name.Length -gt 120) { $name = $name.Substring(0, 120) }
    $pc = $e.data.pc_requirements
    # games without requirements send "pc_requirements": [] instead of an object
    $isObj = $pc -is [Management.Automation.PSCustomObject]
    @{ Ok = $true; Name = $name
       MinText = $(if ($isObj) { ConvertFrom-ReqHtml ([string]$pc.minimum) } else { '' })
       RecText = $(if ($isObj) { ConvertFrom-ReqHtml ([string]$pc.recommended) } else { '' }) }
}

# ---------- consent to ask Steam (per user, never in ProgramData: that one is shared and unprotected)
function Get-CanRunConsentPath { Join-Path $env:LOCALAPPDATA 'OptiEleven\canrun.txt' }

function Get-CanRunConsent {
    # 'allow' | 'never' | 'ask' (missing file or any other value)
    $v = try { ([IO.File]::ReadAllText((Get-CanRunConsentPath))).Trim() } catch { '' }
    if ($v -ceq 'allow' -or $v -ceq 'never') { $v } else { 'ask' }
}

function Set-CanRunConsent([ValidateSet('allow', 'never')][string]$Value) {
    $p = Get-CanRunConsentPath
    [void][IO.Directory]::CreateDirectory((Split-Path $p))
    [IO.File]::WriteAllText($p, $Value)
}

# ---------- background (Start-Bg): this PC and the Steam store
function Get-CanRunSpec {
    $s = [pscustomobject]@{ RamBytes = [long]0; Build = 0; Is64 = [Environment]::Is64BitOperatingSystem; IsArm = $false; Cpu = ''
                            Gpu = $null; GpuVramBytes = $null; GpuCount = 0; Drives = @(); Err = $null }
    try {
        $q = { param($c) try { @(Get-CimInstance $c -ErrorAction Stop) } catch { @() } }
        $s.RamBytes = [long](@(& $q Win32_PhysicalMemory) | Measure-Object Capacity -Sum).Sum
        if (-not $s.RamBytes) { $s.RamBytes = [long](@(& $q Win32_ComputerSystem)[0].TotalPhysicalMemory) }
        $cv = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion' -ErrorAction SilentlyContinue
        $s.Build = [int]$cv.CurrentBuild
        $cpu = @(& $q Win32_Processor)[0]
        if ($cpu) { $s.Cpu = "$($cpu.Name)".Trim(); $s.IsArm = $cpu.Architecture -eq 12 }

        # VRAM from the driver's class key: AdapterRAM is a 32-bit value and stops at 4 GB
        $adapters = foreach ($v in & $q Win32_VideoController) {
            $vram = $null
            try {
                $drv = (Get-ItemProperty -LiteralPath "HKLM:\SYSTEM\CurrentControlSet\Enum\$($v.PNPDeviceID)" -Name Driver -ErrorAction Stop).Driver
                $cls = Get-ItemProperty -LiteralPath "HKLM:\SYSTEM\CurrentControlSet\Control\Class\$drv" -ErrorAction Stop
                $qw = $cls.'HardwareInformation.qwMemorySize'; $dw = $cls.'HardwareInformation.MemorySize'
                if ($qw) { $vram = [long]$qw }
                elseif ($dw -is [byte[]] -and $dw.Length -ge 4) { $vram = [long][BitConverter]::ToUInt32($dw, 0) }
                elseif ($dw) { $vram = [long]$dw }
            } catch {}
            if (-not $vram -and $v.AdapterRAM -and [long]$v.AdapterRAM -lt (4GB - 1MB)) { $vram = [long]$v.AdapterRAM }
            @{ Name = "$($v.Name)".Trim(); PnpId = "$($v.PNPDeviceID)"; VramBytes = $vram }
        }
        $real = @(@($adapters) | Where-Object { $_ -and $_.PnpId -notmatch 'VEN_1414' })
        $s.GpuCount = $real.Count
        $g = Select-CanRunGpu $real
        if ($g) { $s.Gpu = $g.Name; $s.GpuVramBytes = $g.VramBytes }

        # fixed drives; Steam = holds a Steam library (same regex as the games tool)
        $libs = @()
        try {
            $steam = (Get-ItemProperty 'HKCU:\Software\Valve\Steam' -ErrorAction Stop).SteamPath -replace '/', '\'
            $libs = @($steam)
            $vdf = Join-Path $steam 'steamapps\libraryfolders.vdf'
            if (Test-Path -LiteralPath $vdf) { $libs += [regex]::Matches((Get-Content -LiteralPath $vdf -Raw), '"path"\s+"([^"]+)"') | ForEach-Object { $_.Groups[1].Value -replace '\\\\', '\' } }
        } catch {}
        $roots = @($libs | Where-Object { $_ } | ForEach-Object { ([IO.Path]::GetPathRoot($_)).TrimEnd('\').ToUpperInvariant() })
        $s.Drives = @(foreach ($d in [IO.DriveInfo]::GetDrives()) {
            if ($d.DriveType -ne 'Fixed' -or -not $d.IsReady) { continue }
            $n = $d.Name.TrimEnd('\').ToUpperInvariant()
            @{ Name = $n; FreeBytes = [long]$d.AvailableFreeSpace; Steam = $roots -contains $n }
        })
    } catch { $s.Err = $_.Exception.Message }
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
            if ($ex.Response) { return @{ Obj = $null; Err = "http:$([int]$ex.Response.StatusCode)" } }
            return @{ Obj = $null; Err = 'offline' }
        }
        if ([int]$rs.StatusCode -ne 200) { return @{ Obj = $null; Err = "http:$([int]$rs.StatusCode)" } }
        if ("$($rs.ContentType)" -notmatch 'json') { return @{ Obj = $null; Err = 'bad' } }
        # read at most 2 MB, checked before ConvertFrom-Json
        $st = $rs.GetResponseStream(); $ms = [IO.MemoryStream]::new(); $buf = [byte[]]::new(65536)
        while (($n = $st.Read($buf, 0, $buf.Length)) -gt 0) {
            if ($ms.Length + $n -gt $max) { return @{ Obj = $null; Err = 'toobig' } }
            $ms.Write($buf, 0, $n)
        }
        $txt = [Text.Encoding]::UTF8.GetString($ms.ToArray())
        try { @{ Obj = ($txt | ConvertFrom-Json); Err = $null } } catch { @{ Obj = $null; Err = 'bad' } }
    } catch [IO.IOException] { @{ Obj = $null; Err = 'timeout' } }
    catch { @{ Obj = $null; Err = 'offline' } }
    finally { if ($rs) { $rs.Close() } }
}

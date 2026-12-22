#Requires -Version 5.1
<#
  OptiEleven automatic updates. Dot-sourced by OptiEleven.ps1 (functions only, nothing runs); run as a script with
  -OEUpdateAction it is the helper process that swaps the folders once the panel has closed.

  - Once a day at most (and never if "Check for updates automatically" is off) the panel asks github.com for the
    newest release, the same way as run.ps1 (the installer at optieleven.app): the redirect of
    github.com/<repo>/releases/latest names the tag. No API, no account, nothing sent but a normal HTTPS request.
  - A newer release is downloaded (OptiEleven.zip + SHA256SUMS.txt of that release), checked like run.ps1 does
    (the zip must match SHA256SUMS.txt; if any script is signed, all must have a valid signature) and stricter:
    a release without SHA256SUMS.txt is refused, and if this copy is signed the new one must be signed by the same
    signer. It is unpacked next to the install and waits for the next start.
  - Only a folder the user can write is updated in place (never Program Files, Windows or ProgramData). Otherwise
    the panel only shows a notice with the link to the release.

  Folders, for an install in <parent>\<name> (run.ps1: %LOCALAPPDATA%\OptiEleven\app; a zip copy: any folder):
    <parent>\<name>.next      the verified new version, waiting for the next start
    <parent>\<name>.prev      the previous version, kept until the new one has opened its window once
    <name>\.update-trial      written by the swap; removed once the new version's window has opened
    <name>\.update-skip       a version that failed to open and was rolled back: it is not downloaded again
    <name>\.update-helper     when the helper last started here: a swap that can't be done is not tried again and again
  Settings and the time of the last check: %LOCALAPPDATA%\OptiEleven\update.json. Helper log: update.log there.
#>
param(
    [string]$OEUpdateAction = '',   # 'swap' or 'rollback': run as the helper. Empty when dot-sourced.
    [string]$OEUpdateApp = '',
    [int]$OEUpdatePid = 0,
    [string]$OEUpdatePage = 'home'
)

$script:OERepo        = 'bila4l4/OptiEleven'
$script:OEMaxZipBytes = 200MB    # a release is a few MB; anything this big is not one
$script:OEMaxUnpacked = 1GB
$script:OEDataDir     = Join-Path $env:LOCALAPPDATA 'OptiEleven'
$script:OESettingsFile = Join-Path $script:OEDataDir 'update.json'
$script:OELogFile     = Join-Path $script:OEDataDir 'update.log'

# ---------- versions and release addresses

# 'v2.3.0' or '2.3' -> [version]; anything else (pre-releases, names, paths) -> $null
function ConvertTo-OEVersion([string]$Tag) {
    if ($Tag -cmatch '^v?(\d{1,5})\.(\d{1,5})(?:\.(\d{1,5}))?(?:\.(\d{1,5}))?$') {
        $n = @($Matches[1], $Matches[2], $Matches[3], $Matches[4]) | ForEach-Object { if ($_) { [int]$_ } else { 0 } }
        return [version]::new($n[0], $n[1], $n[2], $n[3])
    }
    $null
}

# $true only when both are versions and $Latest is higher: never a downgrade, never an unknown version
function Test-OENewer([string]$Latest, [string]$Current) {
    $l = ConvertTo-OEVersion $Latest; $c = ConvertTo-OEVersion $Current
    [bool]($l -and $c -and $l -gt $c)
}

function Test-OESameVersion([string]$A, [string]$B) {
    $x = ConvertTo-OEVersion $A; $y = ConvertTo-OEVersion $B
    [bool]($x -and $y -and $x -eq $y)
}

# Location header of github.com/<repo>/releases/latest -> tag, or $null if it is not exactly that repo's release page
function Get-OETagFromLocation([string]$Location, [string]$Repo = $script:OERepo) {
    if (-not $Location) { return $null }
    if ($Location -notmatch ('^https://github\.com/' + [regex]::Escape($Repo) + '/releases/tag/([^/?#]+)$')) { return $null }
    $tag = [Uri]::UnescapeDataString($Matches[1])
    if (-not (ConvertTo-OEVersion $tag)) { return $null }   # only plain version tags: nothing else ends up in a URL or a path
    $tag
}

function Get-OEReleaseInfo([string]$Tag, [string]$Repo = $script:OERepo) {
    if (-not (ConvertTo-OEVersion $Tag)) { throw "not a version tag: $Tag" }
    $base = "https://github.com/$Repo/releases/download/$Tag"
    [pscustomobject]@{ Tag = $Tag; Url = "$base/OptiEleven.zip"; Sums = "$base/SHA256SUMS.txt"; Page = "https://github.com/$Repo/releases/tag/$Tag" }
}

# The newest release, from the redirect of the releases/latest page (no rate limit, unlike api.github.com). Throws on failure.
function Get-OELatestRelease([int]$TimeoutSec = 8, [string]$Repo = $script:OERepo) {
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    $rq = [Net.HttpWebRequest]::Create("https://github.com/$Repo/releases/latest")
    $rq.AllowAutoRedirect = $false; $rq.Method = 'HEAD'; $rq.UserAgent = 'OptiEleven-updater'
    $rq.Timeout = $TimeoutSec * 1000; $rq.ReadWriteTimeout = $TimeoutSec * 1000
    $rs = $rq.GetResponse()
    try { $loc = $rs.Headers['Location'] } finally { $rs.Close() }
    $tag = Get-OETagFromLocation $loc $Repo
    if (-not $tag) { throw "GitHub did not name a valid latest version ($loc)" }
    Get-OEReleaseInfo $tag $Repo
}

function Invoke-OEDownload([string]$Url, [string]$OutFile, [int]$TimeoutSec = 120) {
    if ($Url -notlike 'https://github.com/*') { throw "refusing to download from $Url" }
    $pp = $ProgressPreference; $ProgressPreference = 'SilentlyContinue'   # the progress bar makes PS 5.1 downloads very slow
    try { Invoke-WebRequest -Uri $Url -OutFile $OutFile -UseBasicParsing -TimeoutSec $TimeoutSec -UserAgent 'OptiEleven-updater' -ErrorAction Stop }
    finally { $ProgressPreference = $pp }
}

# ---------- checks (the same rules as run.ps1, a little stricter)

# lines of SHA256SUMS.txt -> the hash of $Name, or $null if there is none or more than one different one
function Get-OEExpectedHash([string[]]$Lines, [string]$Name = 'OptiEleven.zip') {
    $rx = '^([0-9a-fA-F]{64}) [ *]?' + [regex]::Escape($Name) + '\s*$'
    $found = @(foreach ($line in $Lines) { if ($line -match $rx) { $Matches[1].ToLowerInvariant() } }) | Select-Object -Unique
    if (@($found).Count -eq 1) { return @($found)[0] }
    $null
}

# throws unless the zip matches its line in SHA256SUMS.txt; returns the hash
function Assert-OEZipHash([string]$Zip, [string]$SumsFile) {
    if (-not (Test-Path -LiteralPath $SumsFile)) { throw 'SHA256SUMS.txt is missing: the download cannot be checked' }
    $want = Get-OEExpectedHash @(Get-Content -LiteralPath $SumsFile -ErrorAction Stop)
    if (-not $want) { throw 'SHA256SUMS.txt has no single line for OptiEleven.zip' }
    $got = (Get-FileHash -LiteralPath $Zip -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($got -ne $want) { throw "OptiEleven.zip does not match SHA256SUMS.txt (expected $want, got $got): the download may be damaged or altered" }
    $got
}

# Subject of the certificate that signed this folder's scripts, or $null when they are not signed (or not validly)
function Get-OESigner([string]$Dir) {
    if (-not $Dir -or -not (Test-Path -LiteralPath (Join-Path $Dir 'OptiEleven.ps1'))) { return $null }
    $s = Get-AuthenticodeSignature -LiteralPath (Join-Path $Dir 'OptiEleven.ps1')
    if ($s.Status -eq 'Valid' -and $s.SignerCertificate) { return $s.SignerCertificate.Subject }
    $null
}

# If any script is signed, all must have a valid signature (as run.ps1). If $RequiredSigner is given (this copy is
# signed), the new one must be signed by the same subject: an unsigned or differently signed update is refused.
function Assert-OESignatures([string]$Dir, [string]$RequiredSigner) {
    $sigs = @(Get-ChildItem -LiteralPath $Dir -Recurse -File | Where-Object { $_.Extension -in '.ps1', '.psm1' } | Get-AuthenticodeSignature)
    $signed = @($sigs | Where-Object { $_.SignerCertificate })
    if (-not $signed) {
        if ($RequiredSigner) { throw "this copy is signed by $RequiredSigner but the update is not signed" }
        return 'unsigned'
    }
    $bad = @($sigs | Where-Object { $_.Status -ne 'Valid' })
    if ($bad) { throw "$($bad.Count) script(s) without a valid signature, e.g. $($bad[0].Path) ($($bad[0].Status))" }
    $other = @($signed | Where-Object { $_.SignerCertificate.Subject -ne $signed[0].SignerCertificate.Subject })
    if ($other) { throw "the scripts are signed by more than one signer" }
    if ($RequiredSigner -and $signed[0].SignerCertificate.Subject -ne $RequiredSigner) { throw "signed by $($signed[0].SignerCertificate.Subject), expected $RequiredSigner" }
    "signed: $($signed[0].SignerCertificate.Subject)"
}

# Unpacks a zip refusing any entry that would land outside $Dest (../ or absolute paths) and oversized contents
function Expand-OEZip([string]$Zip, [string]$Dest) {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $root = [IO.Path]::GetFullPath($Dest).TrimEnd('\') + '\'
    $z = [IO.Compression.ZipFile]::OpenRead($Zip)
    try {
        $total = 0L
        foreach ($e in $z.Entries) { $total += $e.Length }
        if ($total -gt $script:OEMaxUnpacked) { throw 'the zip unpacks to more than 1 GB: not an OptiEleven release' }
        foreach ($e in $z.Entries) {
            $target = [IO.Path]::GetFullPath([IO.Path]::Combine($root, $e.FullName))
            if (-not $target.StartsWith($root, [StringComparison]::OrdinalIgnoreCase)) { throw "unsafe path in the zip: $($e.FullName)" }
            if ($e.FullName -match '[\\/]$') { [void][IO.Directory]::CreateDirectory($target); continue }
            [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($target))
            [IO.Compression.ZipFileExtensions]::ExtractToFile($e, $target, $false)
        }
    }
    finally { $z.Dispose() }
}

# ---------- where things are

function Get-OEPaths([string]$AppDir) {
    $full = [IO.Path]::GetFullPath($AppDir).TrimEnd('\')
    $parent = Split-Path -Parent $full
    $leaf = Split-Path -Leaf $full
    [pscustomobject]@{
        App = $full; Parent = $parent; Leaf = $leaf
        Next = if ($parent) { Join-Path $parent "$leaf.next" } else { $null }
        Prev = if ($parent) { Join-Path $parent "$leaf.prev" } else { $null }
        Failed = if ($parent) { Join-Path $parent "$leaf.failed" } else { $null }
        Trial = Join-Path $full '.update-trial'
        Skip = Join-Path $full '.update-skip'
        Helper = Join-Path $full '.update-helper'
        # run.ps1 keeps a copy of the version next to the app folder and compares it with GitHub
        RootVersion = if ($parent -and $leaf -eq 'app' -and (Test-Path -LiteralPath (Join-Path $parent 'version.txt'))) { Join-Path $parent 'version.txt' } else { $null }
    }
}

# the version in <dir>\version.txt (written by run.ps1, the build and every update), or $null
function Get-OEVersionAt([string]$Dir) {
    $f = Join-Path $Dir 'version.txt'
    if (-not (Test-Path -LiteralPath $f)) { return $null }
    try { $v = ([IO.File]::ReadAllText($f)).Trim() } catch { return $null }
    if (ConvertTo-OEVersion $v) { $v } else { $null }
}

function Read-OEJson([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path)) { return $null }
    try { [IO.File]::ReadAllText($Path, [Text.Encoding]::UTF8) | ConvertFrom-Json } catch { $null }
}

function Write-OEJson([string]$Path, $Object) {
    $dir = Split-Path -Parent $Path
    if (-not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
    [IO.File]::WriteAllText($Path, ($Object | ConvertTo-Json -Depth 4), (New-Object Text.UTF8Encoding $false))
}

function Write-OELog([string]$Text) {
    try {
        if (-not (Test-Path -LiteralPath $script:OEDataDir)) { New-Item -ItemType Directory -Path $script:OEDataDir -Force | Out-Null }
        if ((Test-Path -LiteralPath $script:OELogFile) -and (Get-Item -LiteralPath $script:OELogFile).Length -gt 64KB) { Remove-Item -LiteralPath $script:OELogFile -Force }
        Add-Content -LiteralPath $script:OELogFile -Value ("{0}  {1}" -f (Get-Date -Format s), $Text) -Encoding UTF8
    }
    catch {}
}

# Program Files, Windows and ProgramData are only for administrators: never updated from here
function Test-OEProtectedPath([string]$Path) {
    $full = [IO.Path]::GetFullPath($Path).TrimEnd('\') + '\'
    $roots = @($env:ProgramFiles, ${env:ProgramFiles(x86)}, $env:ProgramW6432, $env:windir, $env:ProgramData) | Where-Object { $_ }
    foreach ($r in $roots) { if ($full.StartsWith(([IO.Path]::GetFullPath($r).TrimEnd('\') + '\'), [StringComparison]::OrdinalIgnoreCase)) { return $true } }
    $false
}

# Can the signed-in user (not only an administrator) create, rename and delete in this folder? Read from its
# permissions, so the answer is the same in the elevated panel, which could write almost anywhere.
function Test-OEUserCanWrite([string]$Dir) {
    try { $acl = Get-Acl -LiteralPath $Dir -ErrorAction Stop } catch { return $false }
    $me = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    $who = @($me, 'S-1-1-0', 'S-1-5-11', 'S-1-5-32-545', 'S-1-5-4')   # the user, Everyone, Authenticated Users, Users, Interactive
    $need = [Security.AccessControl.FileSystemRights]'Modify'
    $allow = $false
    foreach ($r in $acl.GetAccessRules($true, $true, [Security.Principal.SecurityIdentifier])) {
        if ($who -notcontains $r.IdentityReference.Value) { continue }
        if ($r.PropagationFlags -band [Security.AccessControl.PropagationFlags]::InheritOnly) { continue }   # applies to children only
        $hasWrite = ($r.FileSystemRights -band [Security.AccessControl.FileSystemRights]'Write, Delete, DeleteSubdirectoriesAndFiles') -ne 0
        if ($r.AccessControlType -eq 'Deny' -and $hasWrite) { return $false }
        if ($r.AccessControlType -eq 'Allow' -and ($r.FileSystemRights -band $need) -eq $need) { $allow = $true }
    }
    $allow
}

# Can this copy update itself in place? Returns Ok and, when not, the reason.
function Test-OEUpdatable([string]$AppDir) {
    $p = Get-OEPaths $AppDir
    $no = { param($why) [pscustomobject]@{ Ok = $false; Reason = $why } }
    if (-not $p.Parent) { return (& $no 'nofolder') }
    if (Test-OEProtectedPath $p.App) { return (& $no 'protected') }
    if ((Test-Path -LiteralPath (Join-Path $p.App '.git')) -or (Test-Path -LiteralPath (Join-Path $p.Parent '.git'))) { return (& $no 'dev') }   # a git checkout
    if (-not (Get-OEVersionAt $p.App)) { return (& $no 'noversion') }
    if (-not ((Test-OEUserCanWrite $p.App) -and (Test-OEUserCanWrite $p.Parent))) { return (& $no 'protected') }
    $probe = Join-Path $p.Parent ('.optieleven-write-' + [guid]::NewGuid().ToString('N'))
    try { [IO.File]::WriteAllText($probe, ''); Remove-Item -LiteralPath $probe -Force } catch { return (& $no 'readonly') }
    [pscustomobject]@{ Ok = $true; Reason = '' }
}

# ---------- settings (per user)

function Get-OESettings([string]$Path = $script:OESettingsFile) {
    $j = Read-OEJson $Path
    $enabled = $true
    if ($j -and $null -ne $j.Enabled) { $enabled = [bool]$j.Enabled }
    [pscustomobject]@{ Enabled = $enabled; LastCheck = $(if ($j) { [string]$j.LastCheck } else { '' }) }
}

function Set-OESettings([string]$Path = $script:OESettingsFile, $Enabled = $null, [switch]$Checked) {
    $s = Get-OESettings $Path
    if ($null -ne $Enabled) { $s.Enabled = [bool]$Enabled }
    if ($Checked) { $s.LastCheck = (Get-Date).ToUniversalTime().ToString('o') }
    Write-OEJson $Path $s
}

# due when never checked, more than $Hours ago, or the clock went backwards
function Test-OECheckDue([string]$LastCheck, [double]$Hours = 24, [datetime]$Now = (Get-Date).ToUniversalTime()) {
    if (-not $LastCheck) { return $true }
    $t = [datetime]::MinValue
    if (-not [datetime]::TryParse($LastCheck, [Globalization.CultureInfo]::InvariantCulture, [Globalization.DateTimeStyles]::RoundtripKind, [ref]$t)) { return $true }
    $age = $Now - $t.ToUniversalTime()
    ($age.TotalHours -ge $Hours) -or ($age.TotalHours -lt -1)
}

# ---------- staging, swap and rollback

# the version waiting in <name>.next if it is newer than this copy and not a rolled-back one; a stale one is removed
function Get-OEStaged([string]$AppDir) {
    $p = Get-OEPaths $AppDir
    if (-not $p.Next -or -not (Test-Path -LiteralPath $p.Next)) { return $null }
    $v = Get-OEVersionAt $p.Next
    if ($v -and (Test-Path -LiteralPath (Join-Path $p.Next 'OptiEleven.ps1')) -and (Test-OENewer $v (Get-OEVersionAt $p.App)) -and -not (Test-OESameVersion $v (Get-OESkip $AppDir))) { return $v }
    [void](Remove-OEOwnDir $p.Next)
    $null
}

# Downloads, checks and unpacks $Release into <name>.next. Throws (and leaves nothing behind) if any check fails.
function Save-OEUpdate($Release, [string]$AppDir, [int]$TimeoutSec = 300) {
    $p = Get-OEPaths $AppDir
    $work = "$($p.Next).part"   # beside the install, so the last step is a rename on the same disk
    if (-not (Remove-OEOwnDir $work)) { throw "can't use $work" }
    New-Item -ItemType Directory -Path $work -Force | Out-Null
    try {
        $zip = Join-Path $work 'OptiEleven.zip'; $sums = Join-Path $work 'SHA256SUMS.txt'
        try { Invoke-OEDownload $Release.Sums $sums 60 } catch { throw "couldn't download SHA256SUMS.txt, so the update can't be checked: $($_.Exception.Message)" }
        Invoke-OEDownload $Release.Url $zip $TimeoutSec
        if ((Get-Item -LiteralPath $zip).Length -gt $script:OEMaxZipBytes) { throw 'the download is far bigger than a release' }
        [void](Assert-OEZipHash $zip $sums)
        $x = Join-Path $work 'x'
        Expand-OEZip $zip $x
        $src = Join-Path $x 'OptiEleven'
        if (-not (Test-Path -LiteralPath (Join-Path $src 'OptiEleven.ps1'))) { throw 'the download does not look like an OptiEleven release' }
        $inZip = Get-OEVersionAt $src
        if ($inZip -and -not (Test-OESameVersion $inZip $Release.Tag)) { throw "the zip says it is $inZip, not $($Release.Tag)" }
        $sig = Assert-OESignatures $src (Get-OESigner $p.App)
        Get-ChildItem -LiteralPath $src -Recurse -File | Unblock-File
        [IO.File]::WriteAllText((Join-Path $src 'version.txt'), $Release.Tag)
        if (-not (Remove-OEOwnDir $p.Next)) { throw "can't replace $($p.Next)" }
        [IO.Directory]::Move($src, $p.Next)
        $sig
    }
    finally { [void](Remove-OEOwnDir $work) }
}

# Deletes one of the folders this file makes (<name>.next, .prev, .failed, .next.part) only if it is really ours: an
# OptiEleven copy, or a half download. A folder of the user that happens to have the same name is left alone.
function Remove-OEOwnDir([string]$Dir) {
    if (-not $Dir -or -not (Test-Path -LiteralPath $Dir)) { return $true }
    if ((Get-Item -LiteralPath $Dir -Force).LinkType) { Write-OELog "left alone, it is a link to another folder: $Dir"; return $false }
    $ours = Test-Path -LiteralPath (Join-Path $Dir 'OptiEleven.ps1')
    if (-not $ours -and $Dir -like '*.part') { $ours = -not @(Get-ChildItem -LiteralPath $Dir -Force | Where-Object { $_.Name -notin 'OptiEleven.zip', 'SHA256SUMS.txt', 'x' }) }
    if (-not $ours) { Write-OELog "left alone, not an OptiEleven folder: $Dir"; return $false }
    Remove-Item -LiteralPath $Dir -Recurse -Force -ErrorAction SilentlyContinue
    -not (Test-Path -LiteralPath $Dir)
}

function Rename-OEDir([string]$From, [string]$To, [int]$Retries = 20) {
    for ($i = 0; $i -le $Retries; $i++) {
        try { [IO.Directory]::Move($From, $To); return $true } catch { if ($i -lt $Retries) { Start-Sleep -Milliseconds 250 } }
    }
    $false
}

function Sync-OERootVersion($Paths) {
    if ($Paths.RootVersion) { try { Copy-Item -LiteralPath (Join-Path $Paths.App 'version.txt') -Destination $Paths.RootVersion -Force } catch {} }
}

function Get-OESkip([string]$AppDir) { $j = Read-OEJson (Get-OEPaths $AppDir).Skip; if ($j) { [string]$j.Version } else { $null } }

# Swaps <name>.next in: <name> becomes <name>.prev, <name>.next becomes <name>. The whole folder is renamed, so a
# locked file leaves everything as it was instead of half replaced. Returns swapped, nothing, busy, locked or failed.
function Invoke-OESwap([string]$AppDir, [int]$Retries = 20) {
    $p = Get-OEPaths $AppDir
    $new = Get-OEStaged $AppDir
    if (-not $new) { return 'nothing' }
    $old = Get-OEVersionAt $p.App
    if (-not (Remove-OEOwnDir $p.Prev)) { return 'busy' }
    if (-not (Rename-OEDir $p.App $p.Prev $Retries)) { return 'locked' }
    if (-not (Rename-OEDir $p.Next $p.App $Retries)) {
        [void](Rename-OEDir $p.Prev $p.App $Retries)
        return 'failed'
    }
    Write-OEJson $p.Trial ([pscustomobject]@{ From = $old; To = $new; Attempts = 0; Time = (Get-Date -Format s) })
    Sync-OERootVersion $p
    'swapped'
}

# Puts <name>.prev back and remembers the version that failed, so it is not downloaded again.
# Returns rolledback, noprev, locked or failed.
function Invoke-OERollback([string]$AppDir, [int]$Retries = 20) {
    $p = Get-OEPaths $AppDir
    if (-not $p.Prev -or -not (Test-Path -LiteralPath (Join-Path $p.Prev 'OptiEleven.ps1'))) { return 'noprev' }
    $bad = Get-OEVersionAt $p.App
    if (-not (Remove-OEOwnDir $p.Failed)) { return 'locked' }
    if (-not (Rename-OEDir $p.App $p.Failed $Retries)) { return 'locked' }
    if (-not (Rename-OEDir $p.Prev $p.App $Retries)) {
        [void](Rename-OEDir $p.Failed $p.App $Retries)
        return 'failed'
    }
    if (Test-Path -LiteralPath $p.Trial) { Remove-Item -LiteralPath $p.Trial -Force -ErrorAction SilentlyContinue }
    if ($bad) { Write-OEJson $p.Skip ([pscustomobject]@{ Version = $bad; Noticed = $false }) }
    [void](Remove-OEOwnDir $p.Failed)
    Sync-OERootVersion $p
    'rolledback'
}

# At every start of the panel: counts the starts of a new version that has not opened its window yet.
# Returns normal, trial or rollback (the third start without a window).
function Register-OEStart([string]$AppDir, [int]$MaxStarts = 3) {
    $p = Get-OEPaths $AppDir
    if (-not (Test-Path -LiteralPath $p.Trial)) { return 'normal' }
    $t = Read-OEJson $p.Trial
    if (-not $t -or -not (Test-OESameVersion $t.To (Get-OEVersionAt $p.App))) {
        # the folder was changed by something else (run.ps1, a copy by hand): nothing to watch
        Remove-Item -LiteralPath $p.Trial -Force -ErrorAction SilentlyContinue
        return 'normal'
    }
    $n = [int]$t.Attempts + 1
    if ($n -ge $MaxStarts -and (Test-Path -LiteralPath (Join-Path $p.Prev 'OptiEleven.ps1'))) { return 'rollback' }
    Write-OEJson $p.Trial ([pscustomobject]@{ From = $t.From; To = $t.To; Attempts = $n; Time = $t.Time })
    'trial'
}

# Once the new version's window is on screen: it works, the previous one is no longer needed. $true if it was an update.
function Confirm-OEStart([string]$AppDir) {
    $p = Get-OEPaths $AppDir
    if (-not (Test-Path -LiteralPath $p.Trial)) { return $false }
    Remove-Item -LiteralPath $p.Trial -Force -ErrorAction SilentlyContinue
    [void](Remove-OEOwnDir $p.Prev)
    $true
}

# the version that was rolled back, the first time it is asked (for a one-time notice)
function Get-OERollbackNotice([string]$AppDir) {
    $p = Get-OEPaths $AppDir
    $j = Read-OEJson $p.Skip
    if (-not $j -or $j.Noticed) { return $null }
    Write-OEJson $p.Skip ([pscustomobject]@{ Version = $j.Version; Noticed = $true })
    [string]$j.Version
}

# leftovers of interrupted runs: a half download, a failed folder, a previous version that is no longer on trial
function Clear-OELeftovers([string]$AppDir) {
    $p = Get-OEPaths $AppDir
    if (-not $p.Parent) { return }
    foreach ($d in @("$($p.Next).part", $p.Failed)) { [void](Remove-OEOwnDir $d) }
    if (-not (Test-Path -LiteralPath $p.Trial)) { [void](Remove-OEOwnDir $p.Prev) }
}

# ---------- what the panel calls

# The whole check, for the panel's background job. Returns one object: State = off, notdue, noversion, uptodate,
# skipped, ready (Tag: restart to update), manual (Tag, Page, Reason: this folder can't update itself) or error (Error).
function Invoke-OEUpdateCheck([string]$AppDir, [switch]$Force, [string]$SettingsPath = $script:OESettingsFile) {
    $r = { param($state, $more) $o = [ordered]@{ State = $state; Tag = ''; Page = ''; Reason = ''; Error = ''; Current = '' }; if ($more) { foreach ($k in $more.Keys) { $o[$k] = $more[$k] } }; [pscustomobject]$o }
    $s = Get-OESettings $SettingsPath
    if (-not $Force -and -not $s.Enabled) { return (& $r 'off') }
    $staged = Get-OEStaged $AppDir
    if ($staged) { return (& $r 'ready' @{ Tag = $staged }) }
    if (-not $Force -and -not (Test-OECheckDue $s.LastCheck)) { return (& $r 'notdue') }
    $cur = Get-OEVersionAt $AppDir
    if (-not $cur) { return (& $r 'noversion') }
    try { Clear-OELeftovers $AppDir } catch {}
    try { Set-OESettings $SettingsPath -Checked } catch {}   # before the network: a failed check waits a day too
    try { $rel = Get-OELatestRelease 8 } catch { return (& $r 'error' @{ Error = $_.Exception.Message; Current = $cur }) }
    if (-not (Test-OENewer $rel.Tag $cur)) { return (& $r 'uptodate' @{ Tag = $rel.Tag; Current = $cur }) }
    if (Test-OESameVersion $rel.Tag (Get-OESkip $AppDir)) { return (& $r 'skipped' @{ Tag = $rel.Tag; Page = $rel.Page; Current = $cur }) }
    $u = Test-OEUpdatable $AppDir
    if (-not $u.Ok) { return (& $r 'manual' @{ Tag = $rel.Tag; Page = $rel.Page; Reason = $u.Reason; Current = $cur }) }
    try { [void](Save-OEUpdate $rel $AppDir) } catch { Write-OELog "download of $($rel.Tag) refused: $($_.Exception.Message)"; return (& $r 'error' @{ Tag = $rel.Tag; Error = $_.Exception.Message; Current = $cur }) }
    Write-OELog "$($rel.Tag) downloaded and verified, waiting for a restart"
    & $r 'ready' @{ Tag = $rel.Tag; Current = $cur }
}

# Starts the helper (a copy of this file in %TEMP%, because the panel's folder is about to be renamed) that waits
# for process $WaitPid to close, swaps or rolls back, and opens the panel again.
function Start-OEHelper([string]$Action, [string]$AppDir, [string]$Page = 'home', [int]$WaitPid = $PID) {
    if ($Action -notin 'swap', 'rollback') { throw "unknown action $Action" }
    if ($Page -notmatch '^[A-Za-z0-9_-]{1,40}$') { $Page = 'home' }
    $app = (Get-OEPaths $AppDir).App
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ('optieleven-update-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $tmp -Force | Out-Null
    # if this can't be written nothing starts: without it, a swap that always fails would reopen the panel in a loop
    [IO.File]::WriteAllText((Get-OEPaths $app).Helper, (Get-Date).ToUniversalTime().ToString('o'))
    $copy = Join-Path $tmp 'Update.ps1'
    Copy-Item -LiteralPath (Join-Path $app 'Update.ps1') -Destination $copy
    $ps = Join-Path $env:windir 'System32\WindowsPowerShell\v1.0\powershell.exe'
    $a = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-WindowStyle', 'Hidden', '-File', "`"$copy`"",
        '-OEUpdateAction', $Action, '-OEUpdateApp', "`"$app`"", '-OEUpdatePid', "$WaitPid", '-OEUpdatePage', $Page)
    # not the panel's folder: Windows doesn't rename a folder that is the current one of a running process
    Start-Process -FilePath $ps -ArgumentList $a -WindowStyle Hidden -WorkingDirectory ([Environment]::SystemDirectory)
    Write-OELog "helper started: $Action $app (waits for process $WaitPid)"
}

# $true if the helper already worked on this folder in the last minutes (it opens the panel again when it can't swap)
function Test-OEHelperRecent([string]$AppDir, [double]$Minutes = 10) {
    $f = (Get-OEPaths $AppDir).Helper
    if (-not (Test-Path -LiteralPath $f)) { return $false }
    try { $t = [IO.File]::ReadAllText($f).Trim() } catch { return $true }
    -not (Test-OECheckDue $t ($Minutes / 60))
}

# GUI start, before the panel loads anything: rolls back a new version that keeps failing to open, or hands a waiting
# update to the helper. Returns handoff (this process must end now so the helper can work), normal or trial.
function Invoke-OEStartup([string]$AppDir, [string]$Page = 'home') {
    $state = Register-OEStart $AppDir
    if (Test-OEHelperRecent $AppDir) { return $(if ($state -eq 'normal') { 'normal' } else { 'trial' }) }
    if ($state -eq 'rollback') {
        Write-OELog "$AppDir did not open its window after several starts: rolling back"
        Start-OEHelper 'rollback' $AppDir $Page
        return 'handoff'
    }
    if ($state -eq 'normal' -and (Get-OESettings).Enabled -and (Get-OEStaged $AppDir) -and (Test-OEUpdatable $AppDir).Ok) {
        Start-OEHelper 'swap' $AppDir $Page
        return 'handoff'
    }
    $state
}

# ---------- the helper process

function Start-OEPanel([string]$AppDir, [string]$Page) {
    $exe = Join-Path $AppDir 'OptiEleven.exe'
    $ps1 = Join-Path $AppDir 'OptiEleven.ps1'
    $ps = Join-Path $env:windir 'System32\WindowsPowerShell\v1.0\powershell.exe'
    $a = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-WindowStyle', 'Hidden', '-File', "`"$ps1`"", '-Page', $Page)
    if (Test-Path -LiteralPath $exe) {
        try { return (Start-Process -FilePath $exe -ArgumentList @('-Page', $Page) -WorkingDirectory ([Environment]::SystemDirectory) -PassThru -ErrorAction Stop) }
        catch { Write-OELog "could not open OptiEleven.exe ($($_.Exception.Message)): opening without administrator" }
    }
    Start-Process -FilePath $ps -ArgumentList $a -WindowStyle Hidden -WorkingDirectory ([Environment]::SystemDirectory) -PassThru
}

function Invoke-OEHelper([string]$Action, [string]$AppDir, [int]$WaitPid, [string]$Page) {
    if ($WaitPid -gt 0) {
        try { Wait-Process -Id $WaitPid -Timeout 60 -ErrorAction Stop } catch {}
        if (Get-Process -Id $WaitPid -ErrorAction SilentlyContinue) { Write-OELog "the panel is still open: $Action skipped"; return }   # closing was cancelled
    }
    $res = if ($Action -eq 'rollback') { Invoke-OERollback $AppDir } else { Invoke-OESwap $AppDir }
    Write-OELog "$Action $AppDir -> $res"
    $proc = Start-OEPanel $AppDir $Page
    if ($Action -ne 'swap' -or $res -ne 'swapped' -or -not $proc) { return }
    # watch the new version for a few minutes: if it closes before its window opened, go back at once
    $trial = (Get-OEPaths $AppDir).Trial
    $deadline = (Get-Date).AddMinutes(3)
    try {
        while ((Get-Date) -lt $deadline -and (Test-Path -LiteralPath $trial)) {
            if ($proc.HasExited) {
                Start-Sleep -Milliseconds 500
                if (Test-Path -LiteralPath $trial) {
                    $rb = Invoke-OERollback $AppDir
                    Write-OELog "the new version closed before opening its window: rollback -> $rb"
                    if ($rb -eq 'rolledback') { [void](Start-OEPanel $AppDir $Page) }
                }
                return
            }
            Start-Sleep -Milliseconds 500
        }
    }
    catch { Write-OELog "watching the new version stopped: $($_.Exception.Message)" }   # e.g. no access to an elevated process: the start counter covers it
}

if ($OEUpdateAction) {
    if ($OEUpdateAction -notin 'swap', 'rollback' -or -not $OEUpdateApp) { exit 2 }
    $pg = if ($OEUpdatePage -match '^[A-Za-z0-9_-]{1,40}$') { $OEUpdatePage } else { 'home' }
    try { Invoke-OEHelper $OEUpdateAction $OEUpdateApp $OEUpdatePid $pg }
    catch { Write-OELog "helper failed: $($_.Exception.Message)"; try { [void](Start-OEPanel $OEUpdateApp $pg) } catch {} }
    # this copy lives in a folder of its own in %TEMP%
    if ($PSScriptRoot -and (Split-Path -Leaf $PSScriptRoot) -like 'optieleven-update-*') { Remove-Item -LiteralPath $PSScriptRoot -Recurse -Force -ErrorAction SilentlyContinue }
    exit 0
}

#Requires -Version 5.1
<#
  OptiEleven automatic updates. Dot-sourced by OptiEleven.ps1 (functions only, nothing runs); run as a script with
  -OEUpdateAction it is the helper process that swaps the folders once the panel has closed.

  - Each time it opens (and never if "Check for updates automatically" is off) the panel asks github.com for the
    newest release, the same way as run.ps1 (the installer at optieleven.app): the redirect of
    github.com/<repo>/releases/latest names the tag. No API, no account, nothing sent but a normal HTTPS request.
  - A newer release is downloaded (OptiEleven.zip + SHA256SUMS.txt of that release), checked like run.ps1 does
    (the zip must match SHA256SUMS.txt; if any script is signed, all must have a valid signature) and stricter:
    a release without SHA256SUMS.txt is refused, and if this copy is signed the new one must be signed by the same
    signer, or by one that this copy lists ($OESigners). It is unpacked next to the install and goes in before the window
    opens, or at the next start if the download took longer.
  - Only a folder the user can write, and whose parent folder lets nobody else in, is updated in place (never
    Windows, ProgramData or Program Files, except the copy that OptiEleven itself puts there, Admin.ps1, which only
    administrators can write). Otherwise the panel only shows a notice with the link to the release.
  - Files of the user inside the folder (a profile, a tweak or language of their own) are kept: files.txt, which the
    build writes, says which files are the release's. A folder with many other things in it is not touched at all.

  Folders, for an install in <parent>\<name> (installed: Program Files\OptiEleven\app, and %LOCALAPPDATA%\OptiEleven\app
  until it opens as administrator the first time; a zip copy: any folder):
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
$script:OEMaxExtra    = 200      # files of the user in the app folder; with more, it is not a folder of OptiEleven alone
$script:OEMaxExtraBytes = 50MB
$script:OEPanelMutex  = $null
$script:OEDataDir     = Join-Path $env:LOCALAPPDATA 'OptiEleven'
$script:OESettingsFile = Join-Path $script:OEDataDir 'update.json'
$script:OELogFile     = Join-Path $script:OEDataDir 'update.log'

# ---------- versions and release addresses

# 'v2.3.0' or '2.3' -> [version]; anything else (pre-releases, names, paths) -> $null
function ConvertTo-OEVersion([string]$Tag) {
    if ($Tag -cmatch '^v?(\d{1,5})\.(\d{1,5})(?:\.(\d{1,5}))?(?:\.(\d{1,5}))?\z') {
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
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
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

# Subject of the certificate that signed this folder's scripts, or $null when they are not signed
# Who else may sign an update of a signed copy: the Subject of each certificate, exactly as Windows shows it. Whoever signed the copy may always.
# To change certificate, or for a buyer that will sign with its own: (1) publish a release signed with the certificate of now and the new Subject here;
# (2) once people have it, publish with the new certificate. A copy that skipped the release of step 1 refuses the new ones, so leave time between
# them. Take out a Subject when it will no longer sign (the old one after a change). The list is code of a signed file, never a loose file or
# something downloaded: only somebody who can already sign can change it. No entry here makes an unsigned release acceptable.
$OESigners = @()

# the subjects that an update of the copy in $Dir may be signed by; nothing if that copy is not signed
function Get-OESigner([string]$Dir) {
    if (-not $Dir -or -not (Test-Path -LiteralPath (Join-Path $Dir 'OptiEleven.ps1'))) { return $null }
    $s = Get-AuthenticodeSignature -LiteralPath (Join-Path $Dir 'OptiEleven.ps1')
    if (-not $s.SignerCertificate) { return $null }
    if ($s.Status -ne 'Valid') { return "(this copy's own signature is not valid: $($s.Status))" }   # matches no signer: the update is refused
    $mine = $s.SignerCertificate.Subject; $mine
    # $OESigners is in Update.ps1: it counts only if whoever signed the copy signed that file too
    $u = Get-AuthenticodeSignature -LiteralPath (Join-Path $Dir 'Update.ps1')
    if ($u.Status -eq 'Valid' -and $u.SignerCertificate.Subject -eq $mine) { $OESigners | Where-Object { $_ } }
}

# If any script is signed, all must have a valid signature (as run.ps1). If $RequiredSigner is given (this copy is
# signed; see Get-OESigner), the new one must be signed by one of those subjects: an unsigned or differently signed update is refused.
function Assert-OESignatures([string]$Dir, [string[]]$RequiredSigner) {
    $RequiredSigner = @($RequiredSigner | Where-Object { $_ })
    $sigs = @(Get-ChildItem -LiteralPath $Dir -Recurse -File | Where-Object { $_.Extension -in '.ps1', '.psm1' } | Get-AuthenticodeSignature)
    $signed = @($sigs | Where-Object { $_.SignerCertificate })
    if (-not $signed) {
        if ($RequiredSigner) { throw "this copy is signed by $($RequiredSigner[0]) but the update is not signed" }
        return 'unsigned'
    }
    $bad = @($sigs | Where-Object { $_.Status -ne 'Valid' })
    if ($bad) { throw "$($bad.Count) script(s) without a valid signature, e.g. $($bad[0].Path) ($($bad[0].Status))" }
    # what runs besides the scripts (native\OptiEleven-Apps.exe can't be signed: the panel appends the app list to it)
    foreach ($n in 'OptiEleven.exe', 'OptiEleven-Admin.exe', 'OptiEleven-Tray.exe', 'native\OptiEleven.Native.dll') {
        $f = Join-Path $Dir $n
        if ((Test-Path -LiteralPath $f) -and (Get-AuthenticodeSignature -LiteralPath $f).Status -ne 'Valid') { throw "the scripts are signed but $n has no valid signature" }
    }
    $other = @($signed | Where-Object { $_.SignerCertificate.Subject -ne $signed[0].SignerCertificate.Subject })
    if ($other) { throw "the scripts are signed by more than one signer" }
    if ($RequiredSigner -and $RequiredSigner -notcontains $signed[0].SignerCertificate.Subject) { throw "signed by $($signed[0].SignerCertificate.Subject), expected $($RequiredSigner -join ' or ')" }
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

# the elevated panel doesn't write through a link that another program may have put in a user folder
function Test-OELink([string]$Path) {
    foreach ($x in $Path, (Split-Path -Parent $Path)) {
        if ($x -and (Test-Path -LiteralPath $x) -and (Get-Item -LiteralPath $x -Force).LinkType -in 'Junction', 'SymbolicLink') { return $true }
    }
    $false
}

function Write-OEJson([string]$Path, $Object) {
    if (Test-OELink $Path) { throw "$Path is a link to another place" }
    $dir = Split-Path -Parent $Path
    if (-not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
    [IO.File]::WriteAllText($Path, ($Object | ConvertTo-Json -Depth 4), (New-Object Text.UTF8Encoding $false))
}

function Write-OELog([string]$Text) {
    try {
        if (Test-OELink $script:OELogFile) { return }
        if (-not (Test-Path -LiteralPath $script:OEDataDir)) { New-Item -ItemType Directory -Path $script:OEDataDir -Force | Out-Null }
        if ((Test-Path -LiteralPath $script:OELogFile) -and (Get-Item -LiteralPath $script:OELogFile).Length -gt 64KB) { [IO.File]::WriteAllText($script:OELogFile, '') }
        Add-Content -LiteralPath $script:OELogFile -Value ("{0}  {1}" -f (Get-Date -Format s), $Text) -Encoding UTF8
    }
    catch {}
}

# The copy that opens without asking for administrator every time (Admin.ps1 puts it there and explains why)
function Get-OEInstalledApp { Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'OptiEleven\app' }
function Test-OEInstalled([string]$AppDir) { (Get-OEPaths $AppDir).App -eq (Get-OEInstalledApp) }
function Test-OEAdmin { ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator) }

# Program Files, Windows and ProgramData are only for administrators: never updated from here, except our own copy
function Test-OEProtectedPath([string]$Path) {
    $full = [IO.Path]::GetFullPath($Path).TrimEnd('\') + '\'
    $roots = @($env:ProgramFiles, ${env:ProgramFiles(x86)}, $env:ProgramW6432, $env:windir, $env:ProgramData) | Where-Object { $_ }
    foreach ($r in $roots) { if ($full.StartsWith(([IO.Path]::GetFullPath($r).TrimEnd('\') + '\'), [StringComparison]::OrdinalIgnoreCase)) { return $true } }
    $false
}

# Who, apart from Windows itself, the administrators and this user, can put or change things in this folder?
# -Parent also counts creating folders, what new folders inherit, and the owner. Returns the SIDs, and in -Self
# (by reference) whether this user can change the folder. Everything comes from the permissions, so the answer is
# the same in the elevated panel, which could write almost anywhere.
function Get-OEWriters([string]$Dir, [switch]$Parent, [ref]$Self) {
    $acl = Get-Acl -LiteralPath $Dir -ErrorAction Stop
    $sidType = [Security.Principal.SecurityIdentifier]
    $me = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    # SYSTEM, Administrators, TrustedInstaller, and CREATOR OWNER / OWNER RIGHTS (placeholders, not people)
    $trusted = @($me, 'S-1-5-18', 'S-1-5-32-544', 'S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464', 'S-1-3-0', 'S-1-3-4')
    $broad = @($me, 'S-1-1-0', 'S-1-5-11', 'S-1-5-32-545', 'S-1-5-4')   # this user, Everyone, Authenticated Users, Users, Interactive
    $R = [Security.AccessControl.FileSystemRights]
    $modify = [int]$R::Modify
    $any = [int]($R::CreateFiles -bor $R::CreateDirectories -bor $R::Delete -bor $R::DeleteSubdirectoriesAndFiles -bor $R::ChangePermissions -bor $R::TakeOwnership) -bor 0x50000000   # and GENERIC_ALL / GENERIC_WRITE
    $can = $false; $denied = $false; $who = @()
    foreach ($a in $acl.GetAccessRules($true, $true, $sidType)) {
        $sid = $a.IdentityReference.Value; $rights = [int]$a.FileSystemRights
        $here = -not ($a.PropagationFlags -band [Security.AccessControl.PropagationFlags]::InheritOnly)
        if ($a.AccessControlType -eq 'Deny') { if ($here -and $broad -contains $sid -and ($rights -band $any)) { $denied = $true }; continue }
        if ($here -and $broad -contains $sid -and ($rights -band $modify) -eq $modify) { $can = $true }
        if ($trusted -contains $sid) { continue }
        if ($Parent) { if ($rights -band $any) { $who += $sid } }
        elseif ($here -and ($rights -band $modify) -eq $modify) { $who += $sid }
    }
    if ($Parent) { $o = $acl.GetOwner($sidType).Value; if ($trusted -notcontains $o) { $who += $o } }
    if ($Self) { $Self.Value = $can -and -not $denied }
    @($who | Select-Object -Unique)
}

# May anything beside the app folder (<name>.next, .prev...) be trusted, renamed or deleted from here, even elevated?
# Only if this user can change the app folder itself, and nobody can plant things beside it who couldn't already
# change the app: otherwise a planted <name>.next would run as administrator. Returns '' or the reason not to.
function Get-OEFolderProblem([string]$AppDir) {
    $p = Get-OEPaths $AppDir
    if (-not $p.Parent) { return 'nofolder' }
    if (Test-OEInstalled $AppDir) {
        # only administrators may write in it, not even this user without those rights
        if (-not (Test-OEAdmin)) { return 'protected' }
        try {
            $a = $false; $b = $false
            if (@(Get-OEWriters $p.App -Self ([ref]$a)) + @(Get-OEWriters $p.Parent -Parent -Self ([ref]$b)) -or $a -or $b) { return 'shared' }
        }
        catch { return 'protected' }
        return ''
    }
    if (Test-OEProtectedPath $p.App) { return 'protected' }
    try {
        $can = $false
        $inApp = @(Get-OEWriters $p.App -Self ([ref]$can))
        if (-not $can) { return 'protected' }
        $beside = @(Get-OEWriters $p.Parent -Parent)
    }
    catch { return 'protected' }
    if ($inApp -notcontains 'S-1-1-0' -and @($beside | Where-Object { $inApp -notcontains $_ })) { return 'shared' }
    ''
}

# Can this copy update itself in place? Returns Ok and, when not, the reason.
function Test-OEUpdatable([string]$AppDir) {
    $p = Get-OEPaths $AppDir
    $no = { param($why) [pscustomobject]@{ Ok = $false; Reason = $why } }
    $why = Get-OEFolderProblem $AppDir
    if ($why) { return (& $no $why) }
    if ((Test-Path -LiteralPath (Join-Path $p.App '.git')) -or (Test-Path -LiteralPath (Join-Path $p.Parent '.git'))) { return (& $no 'dev') }   # a git checkout
    if (-not (Get-OEVersionAt $p.App)) { return (& $no 'noversion') }
    if ($null -eq (Get-OEExtras $p.App)) { return (& $no 'mixed') }
    $probe = Join-Path $p.Parent ('.optieleven-write-' + [guid]::NewGuid().ToString('N'))
    try { [void][IO.Directory]::CreateDirectory($probe); [IO.Directory]::Delete($probe) } catch { return (& $no 'readonly') }
    [pscustomobject]@{ Ok = $true; Reason = '' }
}

# Files in the app folder that did not come with its release (files.txt), as relative paths. $null when that can't be
# known or they are too many: then the folder is not OptiEleven's alone and must not be renamed.
function Get-OEExtras([string]$Dir) {
    $list = Join-Path $Dir 'files.txt'
    if (-not (Test-Path -LiteralPath $list)) { return $null }
    $ours = New-Object 'System.Collections.Generic.HashSet[string]' ([StringComparer]::OrdinalIgnoreCase)
    foreach ($l in [IO.File]::ReadAllLines($list, [Text.Encoding]::UTF8)) { if ($l) { [void]$ours.Add($l.Trim()) } }
    foreach ($l in 'files.txt', 'version.txt', '.update-trial', '.update-skip', '.update-helper') { [void]$ours.Add($l) }
    $root = [IO.Path]::GetFullPath($Dir).TrimEnd('\')
    $out = New-Object System.Collections.Generic.List[string]
    $todo = New-Object System.Collections.Generic.Queue[string]
    $todo.Enqueue($root); $bytes = 0L; $dirs = 0
    while ($todo.Count) {
        if (++$dirs -gt 2000) { return $null }
        try { $items = @(Get-ChildItem -LiteralPath $todo.Dequeue() -Force -ErrorAction Stop) } catch { return $null }
        foreach ($i in $items) {
            if ($i.LinkType -in 'Junction', 'SymbolicLink') { return $null }
            if ($i.PSIsContainer) { $todo.Enqueue($i.FullName); continue }
            $rel = $i.FullName.Substring($root.Length + 1)
            if ($ours.Contains($rel)) { continue }
            $bytes += $i.Length
            if ($out.Count -ge $script:OEMaxExtra -or $bytes -gt $script:OEMaxExtraBytes) { return $null }
            $out.Add($rel)
        }
    }
    , $out.ToArray()
}

# Copies the user's own files into the new version before the swap. If the new version has a file of that name,
# the user's one is kept beside it as <file>.user. Throws if any can't be copied: then there is no swap.
function Copy-OEExtras([string]$From, [string]$To) {
    $x = Get-OEExtras $From
    if ($null -eq $x) { throw 'the app folder has other things in it' }
    $theirs = @([IO.File]::ReadAllLines((Join-Path $To 'files.txt'), [Text.Encoding]::UTF8))
    foreach ($rel in $x) {
        $dst = Join-Path $To $rel
        # asked to files.txt and not to the disk: a try that failed before may have left an older copy of the user's file
        if ($theirs -contains $rel) { $dst = "$dst.user" }
        [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($dst))
        [IO.File]::Copy((Join-Path $From $rel), $dst, $true)
    }
}

# ---------- one panel at a time (named mutexes, one pair per app folder: "panel" while a panel is open, "helper"
# while the helper works). A folder in use by another panel is never swapped: Windows would let us rename it.
function Get-OEMutexName([string]$AppDir, [string]$Kind) {
    $sha = [Security.Cryptography.SHA256]::Create()
    $h = $sha.ComputeHash([Text.Encoding]::Unicode.GetBytes((Get-OEPaths $AppDir).App.ToUpperInvariant()))
    "Local\OptiEleven-$Kind-" + (-join ($h[0..7] | ForEach-Object { $_.ToString('x2') }))
}
function Test-OEMutex([string]$AppDir, [string]$Kind) {
    try { $m = [Threading.Mutex]::OpenExisting((Get-OEMutexName $AppDir $Kind)); $m.Dispose(); $true }
    catch [Threading.WaitHandleCannotBeOpenedException] { $false }
    catch { $true }   # it exists but belongs to an elevated process
}
function New-OEMutex([string]$AppDir, [string]$Kind) { try { New-Object Threading.Mutex $false, (Get-OEMutexName $AppDir $Kind) } catch { $null } }

# The icon next to the clock and its window (OptiEleven-Tray.exe) run from the app folder: they are asked to close before a swap or a
# rollback, or the old copy could not be removed. The panel that opens afterwards starts the icon again, unless the user removed it. Only programs of
# this folder, and one that doesn't answer in time is ended: it does no work of its own that could be cut.
function Stop-OETray([string]$AppDir, [int]$WaitSec = 5) {
    $app = (Get-OEPaths $AppDir).App
    $find = { @(Get-Process -Name 'OptiEleven-Tray' -ErrorAction SilentlyContinue | Where-Object { $x = $null; try { $x = $_.Path } catch {}; $x -and [IO.Path]::GetDirectoryName($x) -eq $app }) }
    $run = @(& $find)
    if (-not $run) { return $true }
    $ev = $null
    try {
        try { $ev = [Threading.EventWaitHandle]::OpenExisting((Get-OEMutexName $app 'trayquit')); [void]$ev.Set() } catch { Write-OELog "could not ask the tray icon to close: $($_.Exception.Message)" }
        $end = (Get-Date).AddSeconds($WaitSec)
        while ($run -and (Get-Date) -lt $end) { Start-Sleep -Milliseconds 100; $run = @(& $find) }
        if ($run) { Write-OELog 'the tray icon did not close by itself: ended'; $run | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 300 }
    }
    finally { if ($ev) { $ev.Dispose() } }
    -not (& $find)
}

# when the window closes: an open console that ran OptiEleven.ps1 would keep it otherwise
function Close-OEPanelMutex { if ($script:OEPanelMutex) { $script:OEPanelMutex.Dispose(); $script:OEPanelMutex = $null } }
# is there another panel of this folder besides this one?
function Test-OEOtherPanel([string]$AppDir) {
    Close-OEPanelMutex
    $other = Test-OEMutex $AppDir 'panel'
    $script:OEPanelMutex = New-OEMutex $AppDir 'panel'
    $other
}

# Does this process end when the panel closes? Not when OptiEleven.ps1 was called from an open console: the helper
# would wait for it in vain.
function Test-OEOwnProcess([string]$Name = (Get-Process -Id $PID).ProcessName, [string[]]$CommandLine = [Environment]::GetCommandLineArgs()) {
    if ($Name -eq 'OptiEleven') { return $true }
    if ($Name -ne 'powershell') { return $false }
    [bool](@($CommandLine) -match '^[-/]f(i(le?)?)?$') -and -not (@($CommandLine) -match '^[-/]noe')
}

# ---------- settings (per user)

function Get-OESettings([string]$Path = $script:OESettingsFile) {
    $j = Read-OEJson $Path
    $enabled = $true
    if ($j -and $null -ne $j.Enabled) { $enabled = [bool]$j.Enabled }
    elseif (-not $j -and (Test-Path -LiteralPath $Path)) { $enabled = $false }   # damaged: it may have said "off"
    [pscustomobject]@{ Enabled = $enabled; LastCheck = $(if ($j) { [string]$j.LastCheck } else { '' }) }
}

function Set-OESettings([string]$Path = $script:OESettingsFile, $Enabled = $null, [switch]$Checked, [switch]$RetrySoon) {
    $s = Get-OESettings $Path
    if ($null -ne $Enabled) { $s.Enabled = [bool]$Enabled }
    if ($Checked) { $s.LastCheck = (Get-Date).ToUniversalTime().ToString('o') }
    if ($RetrySoon) { $s.LastCheck = (Get-Date).ToUniversalTime().AddHours(-23).ToString('o') }   # due again in an hour, not in a day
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
    if (Get-OEFolderProblem $AppDir) { return $null }   # someone else may have put it there: not used, not deleted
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
        if (-not $inZip) { throw 'the zip has no version.txt' }
        if (-not (Test-OESameVersion $inZip $Release.Tag)) { throw "the zip says it is $inZip, not $($Release.Tag)" }
        $sig = Assert-OESignatures $src (Get-OESigner $p.App)
        Get-ChildItem -LiteralPath $src -Recurse -File | Unblock-File
        if ($null -eq (Get-OEExtras $src)) { throw 'the zip has no files.txt' }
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
    # OptiEleven.ps1 goes last: if something is in use, what is left can still be recognised and deleted next time
    Get-ChildItem -LiteralPath $Dir -Force | Where-Object { $_.Name -ne 'OptiEleven.ps1' } | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
    if (@(Get-ChildItem -LiteralPath $Dir -Force | Where-Object { $_.Name -ne 'OptiEleven.ps1' })) { return $false }
    Remove-Item -LiteralPath $Dir -Recurse -Force -ErrorAction SilentlyContinue
    if (Test-Path -LiteralPath $Dir) { try { [IO.Directory]::Delete($Dir, $true) } catch {} }   # OneDrive folders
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
# locked file leaves everything as it was instead of half replaced. The user's own files go along.
# -Any (OptiEleven-Setup.exe) also takes the same version again. Returns swapped, nothing, refused, busy, locked or failed.
function Invoke-OESwap([string]$AppDir, [int]$Retries = 20, [switch]$Any) {
    $p = Get-OEPaths $AppDir
    if (-not (Test-OEUpdatable $AppDir).Ok) { return 'refused' }
    $new = if ($Any) { Get-OEVersionAt $p.Next } else { Get-OEStaged $AppDir }
    if (-not $new) { return 'nothing' }
    # an old copy with files of the user that never came back (see Restore-OEExtras): first here, so they go into the new version too
    if (-not (Restore-OEExtras $p.Prev $p.App)) { return 'busy' }
    try {
        # a try that failed before left copies of the user's files here: out, or an unsigned script among them would fail the check
        $stale = Get-OEExtras $p.Next
        if ($null -eq $stale) { throw 'the downloaded version has links or too many other files in it' }
        foreach ($rel in $stale) { $f = Join-Path $p.Next $rel; [IO.File]::SetAttributes($f, 'Normal'); [IO.File]::Delete($f) }   # a read-only file would not go
        [void](Assert-OESignatures $p.Next (Get-OESigner $p.App))
        Copy-OEExtras $p.App $p.Next
        # written before the renames: if the power goes right after them, the new version is still on trial
        $old = Get-OEVersionAt $p.App
        Write-OEJson (Join-Path $p.Next '.update-trial') ([pscustomobject]@{ From = $old; To = $new; Attempts = 0; Time = (Get-Date).ToUniversalTime().ToString('o') })
    }
    catch {
        Write-OELog "$new not installed: $($_.Exception.Message)"
        return $(if ($_.Exception.GetBaseException() -is [IO.IOException]) { 'locked' } else { 'failed' })   # a file of the user is open
    }
    [void](Stop-OETray $p.App)
    if (-not (Remove-OEOwnDir $p.Prev)) { return 'busy' }
    if (-not (Rename-OEDir $p.App $p.Prev $Retries)) { return 'locked' }
    if (-not (Rename-OEDir $p.Next $p.App $Retries)) {
        [void](Rename-OEDir $p.Prev $p.App $Retries)
        return 'failed'
    }
    Sync-OERootVersion $p
    # an older download of run.ps1 that never went in: it would install itself over this version
    if ($p.RootVersion) {
        $rn = Join-Path $p.Parent 'next'
        if ((Test-Path -LiteralPath $rn) -and -not (Test-OENewer (Get-OEVersionAt $rn) $new)) { [void](Remove-OEOwnDir $rn) }
    }
    'swapped'
}

# here and not in Admin.ps1, because the update helper only has this file
function Clear-OETasks { try { $s = New-Object -ComObject Schedule.Service; $s.Connect(); $f = $s.GetFolder('\OptiEleven'); foreach ($t in @($f.GetTasks(1))) { $f.DeleteTask($t.Name, 0) } } catch {} }

# Puts <name>.prev back and remembers the version that failed, so it is not downloaded again.
# Returns rolledback, noprev, refused, locked or failed.
function Invoke-OERollback([string]$AppDir, [int]$Retries = 20) {
    $p = Get-OEPaths $AppDir
    if (-not $p.Prev -or -not (Test-Path -LiteralPath (Join-Path $p.Prev 'OptiEleven.ps1'))) { return 'noprev' }
    if (Get-OEFolderProblem $AppDir) { return 'refused' }
    $bad = Get-OEVersionAt $p.App
    [void](Stop-OETray $p.App)
    if (-not (Remove-OEOwnDir $p.Failed)) { return 'locked' }
    if (-not (Rename-OEDir $p.App $p.Failed $Retries)) { return 'locked' }
    if (-not (Rename-OEDir $p.Prev $p.App $Retries)) {
        [void](Rename-OEDir $p.Failed $p.App $Retries)
        return 'failed'
    }
    if (Test-Path -LiteralPath $p.Trial) { Remove-Item -LiteralPath $p.Trial -Force -ErrorAction SilentlyContinue }
    if ($bad) { Write-OEJson $p.Skip ([pscustomobject]@{ Version = $bad; Noticed = $false }) }
    [void](Remove-OEOwnDir $p.Failed)
    # 2.8 and older have no OptiEleven-Admin.exe: the tasks that start it would open nothing. Without them Windows asks once, and that version makes its own
    if ((Test-OEInstalled $AppDir) -and -not (Test-Path -LiteralPath (Join-Path $p.App 'OptiEleven-Admin.exe'))) { Clear-OETasks }
    # run.ps1's copy of the version keeps saying the one that failed: the install line would put it back otherwise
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
    # not in the first minutes: the helper is watching then, and on a slow PC the first window may still be loading
    if ($n -ge $MaxStarts -and (Test-OECheckDue ([string]$t.Time) 0.05) -and (Test-Path -LiteralPath (Join-Path $p.Prev 'OptiEleven.ps1'))) { return 'rollback' }
    Write-OEJson $p.Trial ([pscustomobject]@{ From = $t.From; To = $t.To; Attempts = $n; Time = $t.Time })
    'trial'
}

# Once the new version's window is on screen: it works, the previous one is no longer needed. $true if it was an update.
function Confirm-OEStart([string]$AppDir) {
    $p = Get-OEPaths $AppDir
    if (-not (Test-Path -LiteralPath $p.Trial)) { return $false }
    Remove-Item -LiteralPath $p.Trial -Force -ErrorAction SilentlyContinue
    if (-not (Get-OEFolderProblem $AppDir)) { [void](Remove-OEOwnDir $p.Prev) }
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
    if (Get-OEFolderProblem $AppDir) { return }
    foreach ($d in @("$($p.Next).part", $p.Failed)) { [void](Remove-OEOwnDir $d) }
    if (-not (Test-Path -LiteralPath $p.Trial) -and (Restore-OEExtras $p.Prev $p.App)) { [void](Remove-OEOwnDir $p.Prev) }
}

# A <name>.prev that nobody is trying: a power cut left the PC without the app folder and the user installed it again. Files
# of the user that only are in the old copy come back before it is deleted. $false if they could not: then it is kept.
function Restore-OEExtras([string]$From, [string]$To) {
    if (-not (Test-Path -LiteralPath (Join-Path $From 'files.txt'))) { return $true }   # no copy, or one half deleted after a good update
    if (Test-OELink $From) { return $false }
    $x = Get-OEExtras $From
    if ($null -eq $x) { return $false }
    try {
        foreach ($rel in $x) {
            $dst = Join-Path $To $rel
            if (Test-Path -LiteralPath $dst) { continue }
            [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($dst))
            [IO.File]::Copy((Join-Path $From $rel), $dst, $false)
        }
        $true
    }
    catch { Write-OELog "files of the user left in ${From}: $($_.Exception.Message)"; $false }
}

# ---------- what the panel calls

# The whole check, for the panel's background job. Returns one object: State = off, notdue, noversion, uptodate,
# skipped, ready (Tag: restart to update), manual (Tag, Page, Reason: this folder can't update itself) or error (Error).
# -Now asks GitHub even if it did a while ago. $Progress.Tag says which version is being downloaded.
function Invoke-OEUpdateCheck([string]$AppDir, [switch]$Force, [string]$SettingsPath = $script:OESettingsFile, [switch]$Now, [hashtable]$Progress = @{}) {
    $r = { param($state, $more) $o = [ordered]@{ State = $state; Tag = ''; Page = ''; Reason = ''; Error = ''; Current = '' }; if ($more) { foreach ($k in $more.Keys) { $o[$k] = $more[$k] } }; [pscustomobject]$o }
    $s = Get-OESettings $SettingsPath
    if (-not $Force -and -not $s.Enabled) { return (& $r 'off') }
    $due = $Force -or $Now -or (Test-OECheckDue $s.LastCheck)
    $staged = Get-OEStaged $AppDir
    if ($staged -and -not $due) { return (& $r 'ready' @{ Tag = $staged }) }
    if (-not $due) { return (& $r 'notdue') }
    $cur = Get-OEVersionAt $AppDir
    if (-not $cur) { return (& $r 'noversion') }
    try { Clear-OELeftovers $AppDir } catch {}
    # before the network, so a check that fails or is cut short waits an hour; if it can't be saved there is no automatic check
    try { Set-OESettings $SettingsPath -RetrySoon } catch { if (-not $Force) { return (& $r 'error' @{ Error = $_.Exception.Message; Current = $cur }) } }
    try { $rel = Get-OELatestRelease 8 }
    catch { if ($staged) { return (& $r 'ready' @{ Tag = $staged; Current = $cur }) }; return (& $r 'error' @{ Error = $_.Exception.Message; Current = $cur }) }
    $done = { try { Set-OESettings $SettingsPath -Checked } catch {} }   # finished: not again until tomorrow
    if ($staged) {
        if (Test-OESameVersion $staged $rel.Tag) { & $done; return (& $r 'ready' @{ Tag = $staged; Current = $cur }) }
        [void](Remove-OEOwnDir (Get-OEPaths $AppDir).Next)   # a newer one came out, or this one was withdrawn
    }
    if (-not (Test-OENewer $rel.Tag $cur)) { & $done; return (& $r 'uptodate' @{ Tag = $rel.Tag; Current = $cur }) }
    if (Test-OESameVersion $rel.Tag (Get-OESkip $AppDir)) { & $done; return (& $r 'skipped' @{ Tag = $rel.Tag; Page = $rel.Page; Current = $cur }) }
    $u = Test-OEUpdatable $AppDir
    if (-not $u.Ok) { & $done; return (& $r 'manual' @{ Tag = $rel.Tag; Page = $rel.Page; Reason = $u.Reason; Current = $cur }) }
    $Progress.Tag = $rel.Tag
    try { [void](Save-OEUpdate $rel $AppDir) } catch { Write-OELog "download of $($rel.Tag) refused: $($_.Exception.Message)"; return (& $r 'error' @{ Tag = $rel.Tag; Error = $_.Exception.Message; Current = $cur }) }
    & $done
    Write-OELog "$($rel.Tag) downloaded and verified, waiting for a restart"
    & $r 'ready' @{ Tag = $rel.Tag; Current = $cur }
}

# Each time the panel opens, it asks GitHub in the background while it loads. If a new version is there by then (or on its way: it is about a
# megabyte), it goes in before the window opens; if GitHub is slow or there is no connection, the panel opens as it is.
function Start-OEUpdateJob([string]$AppDir) {
    if (-not (Get-OESettings).Enabled) { return $null }
    $p = [hashtable]::Synchronized(@{ Tag = '' }); $ps = [powershell]::Create()
    [void]$ps.AddScript({ param($Lib, $App, $P) . ([scriptblock]::Create(($Lib -replace '(?m)^#Requires.*$', ''))); Invoke-OEUpdateCheck -AppDir $App -Now -Progress $P }.ToString())
    foreach ($a in [IO.File]::ReadAllText((Join-Path $AppDir 'Update.ps1'), [Text.Encoding]::UTF8), $AppDir, $p) { [void]$ps.AddArgument($a) }
    @{ Ps = $ps; Handle = $ps.BeginInvoke(); Progress = $p }
}
# The version that is ready to go in, or ''. $OnWait is told which one is being downloaded
function Wait-OEUpdateJob($Job, [string]$AppDir, [scriptblock]$OnWait, [int]$WaitSec = 30) {
    $end = (Get-Date).AddSeconds($WaitSec); $told = $false
    while (-not $Job.Handle.IsCompleted -and $Job.Progress.Tag -and (Get-Date) -lt $end) {
        if (-not $told) { $told = $true; & $OnWait $Job.Progress.Tag }
        Start-Sleep -Milliseconds 100
    }
    # not while this version has yet to show its first window (the trial), nor right after a try that failed: the helper opens the panel again
    if (-not $Job.Handle.IsCompleted -or -not (Test-OEOwnProcess) -or (Test-Path -LiteralPath (Get-OEPaths $AppDir).Trial) -or (Test-OEHelperRecent $AppDir) -or -not (Test-OEUpdatable $AppDir).Ok) { return '' }
    [string](Get-OEStaged $AppDir)
}

# Starts the helper (a copy of this file in %TEMP%, because the panel's folder is about to be renamed; the one for the
# copy in Program Files stays beside it, where no other program of the user can change what runs) that waits
# for process $WaitPid to close, swaps or rolls back, and opens the panel again.
function Start-OEHelper([string]$Action, [string]$AppDir, [string]$Page = 'home', [int]$WaitPid = $PID) {
    if ($Action -notin 'swap', 'rollback') { throw "unknown action $Action" }
    if ($Page -notmatch '^[A-Za-z0-9_-]{1,40}$') { $Page = 'home' }
    $app = (Get-OEPaths $AppDir).App
    $tmp = Join-Path $(if (Test-OEInstalled $app) { (Get-OEPaths $app).Parent } else { [IO.Path]::GetTempPath() }) ('optieleven-update-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $tmp -Force | Out-Null
    # if this can't be written nothing starts: without it, a swap that always fails would reopen the panel in a loop
    [IO.File]::WriteAllText((Get-OEPaths $app).Helper, (Get-Date).ToUniversalTime().ToString('o'))
    $copy = Join-Path $tmp 'Update.ps1'
    Copy-Item -LiteralPath (Join-Path $app 'Update.ps1') -Destination $copy
    $ps = Join-Path ([Environment]::SystemDirectory) 'WindowsPowerShell\v1.0\powershell.exe'
    $a = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-WindowStyle', 'Hidden', '-File', "`"$copy`"",
        '-OEUpdateAction', $Action, '-OEUpdateApp', "`"$app`"", '-OEUpdatePid', "$WaitPid", '-OEUpdatePage', $Page)
    # not the panel's folder: Windows doesn't rename a folder that is the current one of a running process
    $h = Start-Process -FilePath $ps -ArgumentList $a -WindowStyle Hidden -WorkingDirectory ([Environment]::SystemDirectory) -PassThru
    # it says it is running before this process ends: an antivirus or a policy may stop it, and then nobody would open the panel
    $ready = Join-Path $tmp 'ready'
    for ($i = 0; $i -lt 150 -and -not $h.HasExited -and -not (Test-Path -LiteralPath $ready); $i++) { Start-Sleep -Milliseconds 100 }
    if (-not (Test-Path -LiteralPath $ready)) {
        try { if (-not $h.HasExited) { $h.Kill() } } catch {}
        Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
        Write-OELog 'the helper did not start (an antivirus or a policy?)'
        throw 'the update helper did not start'
    }
    Write-OELog "helper started: $Action $app (waits for process $WaitPid)"
}

# $true if the helper already worked on this folder in the last hour: it opens the panel again when it can't swap, so without
# this it would go round in circles. "Restart" on the notice tries again whenever the user wants.
function Test-OEHelperRecent([string]$AppDir, [double]$Hours = 1) {
    $f = (Get-OEPaths $AppDir).Helper
    if (-not (Test-Path -LiteralPath $f)) { return $false }
    try { $t = [string]@([IO.File]::ReadAllLines($f))[0] } catch { return $true }
    -not (Test-OECheckDue $t $Hours)
}
# how the last try of the helper ended when it could not swap (its second line), e.g. locked
function Get-OEHelperResult([string]$AppDir) {
    try { [string]@([IO.File]::ReadAllLines((Get-OEPaths $AppDir).Helper))[1] } catch { '' }
}

# GUI start, before the panel loads anything: rolls back a new version that keeps failing to open, or hands a waiting
# update to the helper. Returns handoff (this process must end now so the helper can work), normal or trial.
function Invoke-OEStartup([string]$AppDir, [string]$Page = 'home') {
    if (Test-OEMutex $AppDir 'helper') {
        # opened twice during an update: the helper opens the panel. Only with its fresh marker in a folder of this user:
        # any program can hold a mutex of that name, and it must not keep the panel from opening
        if (-not (Get-OEFolderProblem $AppDir) -and (Test-OEHelperRecent $AppDir (5 / 60))) { return 'handoff' }
        $script:OEPanelMutex = New-OEMutex $AppDir 'panel'   # open all the same, so a later panel must know of this one
        return 'normal'
    }
    $alone = -not (Test-OEMutex $AppDir 'panel')
    $script:OEPanelMutex = New-OEMutex $AppDir 'panel'   # until this process ends
    if (-not $alone) { return 'normal' }   # another panel has this folder open: nothing is counted or swapped now
    $state = Register-OEStart $AppDir
    if (-not (Test-OEOwnProcess) -or (Test-OEHelperRecent $AppDir)) { return $(if ($state -eq 'normal') { 'normal' } else { 'trial' }) }
    $action = ''
    if ($state -eq 'rollback') { $action = 'rollback'; Write-OELog "$AppDir did not open its window after several starts: rolling back" }
    elseif ($state -eq 'normal' -and (Get-OESettings).Enabled -and (Get-OEStaged $AppDir) -and (Test-OEUpdatable $AppDir).Ok) { $action = 'swap' }
    if (-not $action) { return $state }
    Start-OEHelper $action $AppDir $Page
    Close-OEPanelMutex
    'handoff'
}

# ---------- the helper process

function Start-OEPanel([string]$AppDir, [string]$Page) {
    $exe = Join-Path $AppDir 'OptiEleven.exe'
    $ps1 = Join-Path $AppDir 'OptiEleven.ps1'
    $ps = Join-Path ([Environment]::SystemDirectory) 'WindowsPowerShell\v1.0\powershell.exe'
    $a = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-WindowStyle', 'Hidden', '-File', "`"$ps1`"", '-Page', $Page)
    if (Test-Path -LiteralPath $exe) {
        try { return (Start-Process -FilePath $exe -ArgumentList @('-Page', $Page) -WorkingDirectory ([Environment]::SystemDirectory) -PassThru -ErrorAction Stop) }
        catch { Write-OELog "could not open OptiEleven.exe ($($_.Exception.Message)): opening without administrator" }
    }
    Start-Process -FilePath $ps -ArgumentList $a -WindowStyle Hidden -WorkingDirectory ([Environment]::SystemDirectory) -PassThru
}

# Is that process still there? One that is just ending can stay in Windows' list for an instant and refuse to be opened:
# it counts as running, so this is asked again and again and never only once.
function Test-OERunning([int]$Id) {
    try { $q = [Diagnostics.Process]::GetProcessById($Id) } catch { return $false }
    try { -not $q.HasExited } catch { $true } finally { $q.Dispose() }
}

function Invoke-OEHelper([string]$Action, [string]$AppDir, [int]$WaitPid, [string]$Page, [int]$WaitSec = 60) {
    $p = Get-OEPaths $AppDir
    $busy = New-OEMutex $AppDir 'helper'
    try {
        $end = (Get-Date).AddSeconds($WaitSec)
        while ($WaitPid -gt 0 -and (Test-OERunning $WaitPid)) {
            if ((Get-Date) -lt $end) { Start-Sleep -Milliseconds 100; continue }
            Write-OELog "the panel is still open: $Action skipped"
            # a panel with its window holds its mutex. Without it, it was handing over and has no window: the user would see nothing
            if (-not (Test-OEMutex $AppDir 'panel')) { if ($busy) { $busy.Dispose() }; [void](Start-OEPanel $AppDir $Page) }   # while this mutex is there, OptiEleven.exe leaves the opening to the helper
            return
        }
        $say = { param($x) try { [IO.File]::WriteAllLines($p.Helper, [string[]]@((Get-Date).ToUniversalTime().ToString('o'), $x)) } catch {} }
        if (Test-OEMutex $AppDir 'panel') { Write-OELog "another panel is open: $Action skipped"; & $say 'busy'; return }
        $res = if ($Action -eq 'rollback') { Invoke-OERollback $AppDir } else { Invoke-OESwap $AppDir }
        Write-OELog "$Action $AppDir -> $res"
        if ($res -notin 'swapped', 'rolledback') { & $say $res }
        # both renames failed half way (a disk problem, an antivirus): put the previous version back, whatever it takes
        if (-not (Test-Path -LiteralPath $p.App) -and (Test-Path -LiteralPath $p.Prev)) { [void](Rename-OEDir $p.Prev $p.App 120) }
    }
    finally { if ($busy) { $busy.Dispose() } }
    $proc = Start-OEPanel $AppDir $Page
    if ($Action -ne 'swap' -or $res -ne 'swapped' -or -not $proc) { return }
    # watch the new version for a few minutes: if it closes before its window opened, go back at once
    $deadline = (Get-Date).AddMinutes(3)
    try {
        while ((Get-Date) -lt $deadline -and (Test-Path -LiteralPath $p.Trial)) {
            if ($proc.HasExited) {
                Start-Sleep -Milliseconds 500
                if ((Test-Path -LiteralPath $p.Trial) -and -not (Test-OEMutex $AppDir 'panel')) {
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
    if ($PSScriptRoot) { try { [IO.File]::WriteAllText((Join-Path $PSScriptRoot 'ready'), '') } catch {} }   # the panel waits for this before it closes
    try { Invoke-OEHelper $OEUpdateAction $OEUpdateApp $OEUpdatePid $pg }
    catch { Write-OELog "helper failed: $($_.Exception.Message)"; try { [void](Start-OEPanel $OEUpdateApp $pg) } catch {} }
    # this copy lives in a folder of its own
    if ($PSScriptRoot -and (Split-Path -Leaf $PSScriptRoot) -like 'optieleven-update-*') { Remove-Item -LiteralPath $PSScriptRoot -Recurse -Force -ErrorAction SilentlyContinue }
    exit 0
}

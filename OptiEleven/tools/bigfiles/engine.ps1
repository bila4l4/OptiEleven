# "Large and duplicate files": where to look, which copy stays and how the rest goes to the recycle bin. No interface here.

# the folders of the user (they may have moved them), or a whole drive without Windows and its programs
function Get-BigPlace([string]$Drive) {
    $down = ''; try { $down = (New-Object -ComObject Shell.Application).Namespace('shell:Downloads').Self.Path } catch { }
    if (-not $down) { $down = Join-Path ([Environment]::GetFolderPath('UserProfile')) 'Downloads' }
    $roots = if ($Drive) { $Drive } else { $down; foreach ($n in 'Desktop', 'MyDocuments', 'MyPictures', 'MyVideos', 'MyMusic') { [Environment]::GetFolderPath($n) } }
    @{ Roots = [string[]]@($roots | Where-Object { $_ -and [IO.Directory]::Exists($_) } | Select-Object -Unique); Downloads = $down
       Skip = [string[]]@(foreach ($n in 'Windows', 'ProgramFiles', 'ProgramFilesX86', 'CommonApplicationData') { $f = [Environment]::GetFolderPath($n); if ($f) { $f } }) }
}

# a group of equal files, the one that stays first: not a "(1)" nor a copy, not in Downloads, and the oldest
function Sort-BigGroup($Files, [string]$Downloads) {
    @($Files | Sort-Object @{ e = { [IO.Path]::GetFileNameWithoutExtension($_.Path) -match '\(\d+\)$|\b(copia|copy)\b' } }, @{ e = { $_.Path.StartsWith("$Downloads\", [StringComparison]::OrdinalIgnoreCase) } }, Created, Path)
}

# What can go of what the user marked. One of each group always stays: a file can be marked in two lists, and the one that stayed may be gone by now.
function Get-BigToRecycle([hashtable]$Marked, $Groups) {
    $go = @{}; foreach ($k in $Marked.Keys) { if ($Marked[$k]) { $go[$k] = $Marked[$k] } }
    foreach ($g in $Groups) {
        $stay = @($g | Where-Object { -not $go.ContainsKey($_.Path) -and (Test-BigSame $_) })
        if (-not $stay.Count) { foreach ($f in $g) { if ($go.ContainsKey($f.Path)) { $go.Remove($f.Path); break } } }
    }
    @($go.Values)
}
# is it still the file that was looked at?
function Test-BigSame($File) { $i = [IO.FileInfo]::new($File.Path); $i.Exists -and $i.Length -eq $File.Size -and $i.LastWriteTimeUtc.ToFileTimeUtc() -eq $File.Written }

# in the background: to the recycle bin, never deleted for good without Windows asking (AllDialogs, for what does not fit in it)
$BigRecycleWork = {
    param($A, $P)
    . ([scriptblock]::Create("function Test-BigSame {$($A.Same)}"))
    Add-Type -AssemblyName Microsoft.VisualBasic
    foreach ($f in $A.Files) {
        $P.Index++; $P.Current = $f.Path; $err = ''
        try { if (Test-BigSame $f) { [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile($f.Path, 'AllDialogs', 'SendToRecycleBin') } else { $err = 'changed' } } catch { $err = $_.Exception.Message }
        [pscustomobject]@{ Path = $f.Path; Size = $f.Size; Gone = -not [IO.File]::Exists($f.Path); Err = $err }
    }
}

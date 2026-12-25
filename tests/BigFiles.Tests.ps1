# "Large and duplicate files": the search in C# ([GP.BigFiles]) on made-up files of TestDrive, which copy stays, and what can go. Nothing reaches the recycle bin.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $src = [regex]::Match([IO.File]::ReadAllText($CorePath, [Text.Encoding]::UTF8), "(?s)\$GpSource = @'\r?\n(.+?)\r?\n'@").Groups[1].Value
    if (-not ('GP.BigFiles' -as [type])) { Add-Type -TypeDefinition $src }
    . (Join-Path $ToolsDir 'bigfiles\engine.ps1')
    $script:R = Join-Path $TestDrive 'me'; $script:Down = "$($script:R)\Downloads"
    function New-File([string]$Path, [int]$Size, [byte]$Seed, [int]$Middle = 0) {
        [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($Path)); $b = [byte[]]::new($Size); [Random]::new($Seed).NextBytes($b); if ($Middle) { $b[$Middle] = $b[$Middle] -bxor 255 }; [IO.File]::WriteAllBytes($Path, $b)
    }
    New-File "$($script:R)\Videos\trip.mp4" 3MB 1; New-File "$($script:Down)\trip (1).mp4" 3MB 1; New-File "$($script:R)\Desktop\trip - copia.mp4" 3MB 1
    New-File "$($script:R)\Videos\other.mp4" 3MB 1 1500000        # same size, same start and same end, one byte apart in the middle
    New-File "$($script:R)\Documents\small.txt" 1KB 2; New-File "$($script:Down)\small.txt" 1KB 2
    New-File "$($script:Down)\old.zip" 2MB 3; [IO.File]::SetCreationTimeUtc("$($script:Down)\old.zip", [DateTime]::UtcNow.AddYears(-1)); [IO.File]::SetLastWriteTimeUtc("$($script:Down)\old.zip", [DateTime]::UtcNow.AddYears(-1))
    New-File "$($script:Down)\just-now.zip" 2MB 4; [IO.File]::SetLastWriteTimeUtc("$($script:Down)\just-now.zip", [DateTime]::UtcNow.AddYears(-1))   # an old file downloaded today
    # what is never listed
    New-File "$($script:R)\Documents\Portable\app.dll" 10KB 5; New-File "$($script:R)\Documents\Portable\data\trip.mp4" 3MB 1
    New-File "$($script:R)\Games\steamapps\common\x\trip.mp4" 3MB 1; New-File "$($script:R)\.cache\trip.mp4" 3MB 1; New-File "$($script:R)\Win\trip.mp4" 3MB 1
    New-File "$($script:R)\AppData\trip.mp4" 3MB 1; [IO.File]::SetAttributes("$($script:R)\AppData", 'Hidden,Directory')
    New-File "$($script:R)\Documents\cloud.mp4" 3MB 1; [IO.File]::SetAttributes("$($script:R)\Documents\cloud.mp4", 'Offline')
    New-Item -ItemType Junction -Path "$($script:R)\Documents\link" -Target "$($script:R)\Videos" | Out-Null
    function Find-Big([string[]]$Roots = @($script:R), [long]$Large = 3MB) { [GP.BigFiles]::Scan($Roots, @("$($script:R)\Win"), $script:Down, $Large, [DateTime]::UtcNow.AddMonths(-3).ToFileTimeUtc()) }
}

Describe 'The search' {
    It 'finds the equal files, by what they have inside' {
        $r = Find-Big; $r[1].Count | Should -Be 1
        @($r[1][0] | ForEach-Object { [IO.Path]::GetFileName($_.Path) } | Sort-Object) | Should -Be @('trip - copia.mp4', 'trip (1).mp4', 'trip.mp4')
        @($r[1][0] | Where-Object { $_.Path -like '*trip.mp4' }).Path | Should -Be "$($script:R)\Videos\trip.mp4"   # not the ones of programs, games, hidden folders, the cloud or a link
    }
    It 'lists the large ones, from the largest, and leaves out the rest' {
        @((Find-Big)[0] | ForEach-Object { [IO.Path]::GetFileName($_.Path) } | Sort-Object) | Should -Be @('other.mp4', 'trip - copia.mp4', 'trip (1).mp4', 'trip.mp4')
        $r = (Find-Big -Large 2MB)[0]; $r.Count | Should -Be 6; $r[0].Size | Should -Be 3MB; $r[5].Size | Should -Be 2MB
    }
    It 'an old download is one that came long ago, not one with an old date' { @((Find-Big)[2] | ForEach-Object Path) | Should -Be "$($script:Down)\old.zip" }
    It 'a folder inside another one is looked at once' { (Find-Big @($script:R, $script:Down, "$($script:R)\Videos"))[1][0].Count | Should -Be 3 }
    It 'a folder that is not there or cannot be read stops nothing' { (Find-Big @("$($script:R)\nothing", $script:Down))[2].Count | Should -Be 1 }
}

Describe 'Which one stays' {
    BeforeAll { function New-Big([string]$Path, [long]$Created = 1) { $f = [GP.BigFile]::new(); $i = [IO.FileInfo]::new($Path); $f.Path = $Path; $f.Created = $Created; if ($i.Exists) { $f.Size = $i.Length; $f.Written = $i.LastWriteTimeUtc.ToFileTimeUtc() }; $f } }
    It 'the one that does not look like a copy, out of Downloads, and the oldest' {
        (Sort-BigGroup (Find-Big)[1][0] $script:Down)[0].Path | Should -Be "$($script:R)\Videos\trip.mp4"
        $g = @((New-Big 'C:\a\photo.jpg' 9), (New-Big 'C:\b\photo.jpg' 5), (New-Big 'C:\a\photo - Copy.jpg' 1), (New-Big "$($script:Down)\photo.jpg" 1))
        @(Sort-BigGroup $g $script:Down | ForEach-Object Path) | Should -Be @('C:\b\photo.jpg', 'C:\a\photo.jpg', "$($script:Down)\photo.jpg", 'C:\a\photo - Copy.jpg')
    }
    It 'one of each group always stays, whatever is marked' {
        $g = Sort-BigGroup (Find-Big)[1][0] $script:Down; $m = @{}
        foreach ($f in $g[1], $g[2]) { $m[$f.Path] = $f }; (Get-BigToRecycle $m @(, $g)).Count | Should -Be 2
        $m[$g[0].Path] = $g[0]   # marked in the list of the large ones
        $go = @(Get-BigToRecycle $m @(, $g)); $go.Count | Should -Be 2; $go.Path | Should -Not -Contain $g[0].Path
        $m.Count | Should -Be 3   # what the user marked is not touched
    }
    It 'if the one that stayed is gone or has changed, another one stays' {
        $dir = Join-Path $TestDrive 'gone'; New-File "$dir\a.bin" 1MB 7; New-File "$dir\b.bin" 1MB 7; $g = @((New-Big "$dir\a.bin"), (New-Big "$dir\b.bin")); $m = @{ $g[1].Path = $g[1] }
        (Get-BigToRecycle $m @(, $g)).Count | Should -Be 1
        [IO.File]::WriteAllText("$dir\a.bin", 'x'); (Get-BigToRecycle $m @(, $g)).Count | Should -Be 0
        [IO.File]::Delete("$dir\a.bin"); (Get-BigToRecycle $m @(, $g)).Count | Should -Be 0
    }
    It 'a file that changed since the search is not touched' {
        $f = Join-Path $TestDrive 'changed.bin'; New-File $f 1MB 8; $x = New-Big $f; Test-BigSame $x | Should -BeTrue; [IO.File]::AppendAllText($f, 'x')
        $p = @{ Index = 0; Current = '' }; $r = & $BigRecycleWork @{ Files = @($x); Same = ${function:Test-BigSame}.ToString() } $p
        $r.Gone | Should -BeFalse; $r.Err | Should -Be 'changed'; $f | Should -Exist
    }
    It 'asks for administrator rights before anything else' {
        [IO.File]::ReadAllText((Join-Path $ToolsDir 'bigfiles\tool.ps1')) | Should -Match 'function Start-BigRecycle \{\s+if \(-not \(Confirm-Admin\)\) \{ return \}'
    }
    It 'only knows the recycle bin' {
        $t = -join ('engine.ps1', 'tool.ps1' | ForEach-Object { [IO.File]::ReadAllText((Join-Path $ToolsDir "bigfiles\$_")) })
        $t | Should -Match "DeleteFile\(\`$f\.Path, 'AllDialogs', 'SendToRecycleBin'\)"; $t | Should -Not -Match 'Remove-Item|DeletePermanently|\[IO\.File\]::Delete'
    }
}

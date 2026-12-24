# The shortcut of the Start menu (OptiEleven\Desktop.ps1), always in test folders.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    $src = [regex]::Match([IO.File]::ReadAllText($CorePath, [Text.Encoding]::UTF8), "(?s)\$GpSource = @'\r?\n(.+?)\r?\n'@").Groups[1].Value
    if (-not ('GP.Link' -as [type])) { Add-Type -TypeDefinition $src }
    . (Join-Path $AppDir 'Desktop.ps1')
}

Describe 'Shortcut in the Start menu' {
    BeforeEach {
        $script:Base = Join-Path $TestDrive ([guid]::NewGuid().ToString('N') + ' ñ Юля')   # letters outside the language of Windows
        $script:App = Join-Path $script:Base 'app'; $script:Menu = Join-Path $script:Base 'menu'; $script:Dat = Join-Path $script:Base 'data'
        New-Item -ItemType Directory -Path $script:App, $script:Menu -Force | Out-Null
        [IO.File]::WriteAllText((Join-Path $script:App 'OptiEleven.exe'), 'x')
        $script:Lnk = Join-Path $script:Menu 'OptiEleven.lnk'
        function Set-It { Set-OEStartMenu $script:App $script:Menu $script:Dat }
    }
    It 'is created once, to the exe, with the identity of the window' {
        Set-It | Should -Be 'created'
        [GP.Link]::Target($script:Lnk) | Should -Be (Join-Path $script:App 'OptiEleven.exe')
        [Text.Encoding]::Unicode.GetString([IO.File]::ReadAllBytes($script:Lnk)) + [Text.Encoding]::Unicode.GetString([IO.File]::ReadAllBytes($script:Lnk), 1, (Get-Item -LiteralPath $script:Lnk).Length - 1) | Should -Match 'OptiEleven\.Panel'
        Set-It | Should -Be 'none'
        @(Get-ChildItem -LiteralPath $script:Menu -Recurse).Count | Should -Be 1
    }
    It 'does not come back when the user deletes it, and is not duplicated when they move it' {
        [void](Set-It)
        $sub = Join-Path $script:Menu 'Games'; New-Item -ItemType Directory -Path $sub | Out-Null
        Move-Item -LiteralPath $script:Lnk -Destination $sub
        Set-It | Should -Be 'none'
        Remove-Item -LiteralPath (Join-Path $sub 'OptiEleven.lnk')
        Set-It | Should -Be 'none'
        @(Get-ChildItem -LiteralPath $script:Menu -Recurse -File).Count | Should -Be 0
    }
    It 'still works after an update swaps the folder, and follows the app when it is moved' {
        [void](Set-It)
        Rename-Item -LiteralPath $script:App -NewName 'app.old'
        Copy-Item -LiteralPath (Join-Path $script:Base 'app.old') -Destination $script:App -Recurse
        Set-It | Should -Be 'none'
        Test-Path -LiteralPath ([GP.Link]::Target($script:Lnk)) | Should -BeTrue
        Remove-Item -LiteralPath (Join-Path $script:Base 'app.old') -Recurse
        Rename-Item -LiteralPath $script:App -NewName 'moved'; $script:App = Join-Path $script:Base 'moved'
        Set-It | Should -Be 'updated'
        [GP.Link]::Target($script:Lnk) | Should -Be (Join-Path $script:App 'OptiEleven.exe')
    }
    It 'does nothing in a git checkout, and says why when it fails' {
        Remove-Item -LiteralPath (Join-Path $script:App 'OptiEleven.exe')
        Set-It | Should -Be 'none'
        [IO.File]::WriteAllText((Join-Path $script:App 'OptiEleven.exe'), 'x'); [IO.File]::WriteAllText($script:Dat, 'a file where the folder should be')
        Set-It | Should -Match '^error: .+'
        Test-Path -LiteralPath $script:Lnk | Should -BeFalse
    }
    It 'nothing is written in the Start menu of another account' {
        Mock Test-OEOwnDesktop { $false }
        Set-It | Should -Be 'none'
        Test-Path -LiteralPath $script:Lnk | Should -BeFalse
    }
}

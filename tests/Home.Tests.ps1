# Home: the cards of "What do you want to do?" lead to pages that exist and are in English too.

BeforeAll {
    . (Join-Path $PSScriptRoot 'TestHelpers.ps1')
    . (Join-Path $ToolsDir 'home\tool.ps1')
    $script:Ids = @('all')
    foreach ($f in Get-ChildItem $ToolsDir -Directory | ForEach-Object { Join-Path $_.FullName 'tool.json' } | Where-Object { [IO.File]::Exists($_) }) { $script:Ids += (Read-JsonFile $f).id }
    foreach ($c in Read-JsonFile (Join-Path $ToolsDir 'categories.json')) { foreach ($g in $c.tweaks) { if ($g) { $script:Ids += $g.id } } }
    $script:En = (Read-CaseSensitiveJson $LangPath)['strings']
}
Describe 'The cards of Home' {
    It 'four wishes with four cards each: Set-HomeColumns counts on it' { $HomeCards.Count | Should -Be 4; foreach ($c in $HomeCards) { $c.Cards.Count | Should -Be 4 } }
    It 'every card opens a page that exists, and none is there twice' {
        $go = @($HomeCards.Cards.Go); @($go | Where-Object { $script:Ids -notcontains $_ }) | Should -BeNullOrEmpty; @($go | Select-Object -Unique).Count | Should -Be $go.Count
    }
    It 'every segment of the ring too' { @($RingParts.Go | Where-Object { $_ -notlike 'c-*' -and $script:Ids -notcontains $_ }) | Should -BeNullOrEmpty }
    It 'every text is in English' { @(@($HomeCards.Name) + @($HomeCards.Cards.Name) + @($HomeCards.Cards.Text) + @($RingParts.Name) | Where-Object { -not $script:En[$_] }) | Should -BeNullOrEmpty }
}

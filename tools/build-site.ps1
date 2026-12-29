# Builds docs/index.html (the GitHub Pages page) from run.ps1.
# The page is both HTML and PowerShell, so "irm <domain> | iex" runs run.ps1
# and a browser sees a normal page. Run it every time you change run.ps1.
# With -Preview <folder> it builds there the page of 3.0, which waits in site/ until its release, and leaves docs/ as it is.
param([string]$Command = 'irm optieleven.app | iex', [string]$Preview)

$root = Split-Path $PSScriptRoot -Parent
$from = $root; $tplFile = Join-Path $PSScriptRoot 'site-template.html'; $outFolder = Join-Path $root 'docs'
if ($Preview) {
    $from = Join-Path $root 'site'; $tplFile = Join-Path $from 'site-template.html'
    if (Test-Path $Preview) { throw "$Preview ya existe." }
    Copy-Item $outFolder $Preview -Recurse; $outFolder = (Resolve-Path $Preview).Path
    # its pictures replace all the ones of 2.9
    Get-ChildItem (Join-Path $outFolder 'screenshots') -File | Remove-Item
    foreach ($part in 'assets', 'screenshots') { Copy-Item (Join-Path $from "$part\*") (Join-Path $outFolder $part) -Recurse -Force }
}
$script = [IO.File]::ReadAllText((Join-Path $from 'run.ps1'))
$tpl = [IO.File]::ReadAllText($tplFile)
if ($script.Contains('#>')) { throw 'run.ps1 no puede contener "#>": cerraría el comentario de la página.' }
$icons = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'site-icons.svg'))   # the app's own Phosphor and Simple Icons paths
$html = $tpl.Replace('{{ICONS}}', $icons).Replace('{{COMMAND}}', $Command).Replace('{{SCRIPT}}', $script.TrimEnd())
# the security policy: only files of this site, plus the short scripts written in the page itself, each by its hash. GitHub Pages can't send
# headers, so it goes in a meta tag. Styles written in the page are allowed because the kit's scripts and the icons use them.
$html = $html.Replace("`r`n", "`n")
$sha = [Security.Cryptography.SHA256]::Create()
$hashes = foreach ($m in [regex]::Matches($html.Substring(0, $html.IndexOf('<div hidden>')), '(?s)<script>(.*?)</script>')) { "'sha256-" + [Convert]::ToBase64String($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes($m.Groups[1].Value))) + "'" }
$html = $html.Replace('{{CSP}}', "default-src 'none'; script-src 'self' $($hashes -join ' '); style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; object-src 'none'")
if ($html.Substring(2, $html.IndexOf('<div hidden>') - 2).Contains('#>')) { throw 'La parte HTML no puede contener "#>".' }
$out = Join-Path $outFolder 'index.html'
[IO.File]::WriteAllText($out, $html, (New-Object Text.UTF8Encoding $false))
$errs = $null; [void][Management.Automation.Language.Parser]::ParseInput($html, [ref]$null, [ref]$errs)
if ($errs) { throw "La página no es PowerShell válido: $($errs[0].Message)" }
"$out listo ($([math]::Round((Get-Item $out).Length / 1KB, 1)) KB), comando: $Command"

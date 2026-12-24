# Builds docs/index.html (the GitHub Pages page) from run.ps1.
# The page is both HTML and PowerShell, so "irm <domain> | iex" runs run.ps1
# and a browser sees a normal page. Run it every time you change run.ps1.
param([string]$Command = 'irm optieleven.app | iex')

$root = Split-Path $PSScriptRoot -Parent
$script = [IO.File]::ReadAllText((Join-Path $root 'run.ps1'))
$tpl = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'site-template.html'))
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
$out = Join-Path $root 'docs\index.html'
[IO.File]::WriteAllText($out, $html, (New-Object Text.UTF8Encoding $false))
$errs = $null; [void][Management.Automation.Language.Parser]::ParseInput($html, [ref]$null, [ref]$errs)
if ($errs) { throw "La página no es PowerShell válido: $($errs[0].Message)" }
"docs\index.html listo ($([math]::Round((Get-Item $out).Length / 1KB, 1)) KB), comando: $Command"

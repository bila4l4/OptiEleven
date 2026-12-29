#Requires -Version 5.1
<#
  Builds the package of 3.0: the programs, OptiEleven.zip, OptiEleven-Setup.exe and SHA256SUMS.txt. It needs Rust and an internet connection
  (the libraries of the window and PresentMon come from their own releases). It installs nothing and publishes nothing.

  The zip has the shape that 2.9 expects when it updates: a folder OptiEleven with OptiEleven.ps1, version.txt and files.txt.

  Usage:  powershell -ExecutionPolicy Bypass -File build\Build3.ps1 -Version v3.0.0 [-Dist dist]
    -Local      only for tests\Install3.Tests.ps1: the programs look for new versions in C:\OptiEleven-releases, not on GitHub
    -From dir   no programs are built: packs that folder, without an installer (the tests make other versions with it)
    -SetupOnly  only the installer and the sums, of the zip that is in -Dist: SignPath signs the zip first
#>
param(
    [Parameter(Mandatory = $true)][string]$Version,
    [string]$Dist = (Join-Path (Split-Path $PSScriptRoot -Parent) 'dist'),
    [switch]$Local,
    [string]$From,
    [switch]$SetupOnly
)
$ErrorActionPreference = 'Stop'
if ($Version -cnotmatch '^v3(\.\d{1,5}){2}$') { throw "$Version is not a version of 3.x" }
$root = Split-Path $PSScriptRoot -Parent
$cargo = Join-Path $root 'rs\Cargo.toml'
$target = Join-Path $root 'rs\target\package'
$utf8 = New-Object Text.UTF8Encoding $false
New-Item -ItemType Directory -Path $Dist -Force | Out-Null
$Dist = (Resolve-Path -LiteralPath $Dist).Path
$zip = Join-Path $Dist 'OptiEleven.zip'; $setup = Join-Path $Dist 'OptiEleven-Setup.exe'

# what a program needs of the redistributable of Visual C++, which not every PC has, goes inside of it
$env:RUSTFLAGS = '-C target-feature=+crt-static'
function Invoke-Cargo([string[]]$More) {
    & cargo build --manifest-path $cargo --locked --release --target-dir $target @More
    if ($LASTEXITCODE -ne 0) { throw "cargo failed: $More" }
}
function Assert-Alone([string]$Folder) {
    foreach ($file in Get-ChildItem -LiteralPath $Folder -File | Where-Object { $_.Extension -in '.exe', '.dll' }) {
        $text = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($file.FullName))
        if ($text -match '(?i)(vcruntime|msvcp)140(_1)?\.dll') { throw "$($file.Name) needs $($Matches[0]), and not every PC has it" }
    }
}

if ($From) { $app = (Resolve-Path -LiteralPath $From).Path }
elseif (-not $SetupOnly) {
    $own = [regex]::Match([IO.File]::ReadAllText($cargo), '(?m)^version = "([^"]+)"').Groups[1].Value
    if ($Version -ne "v$own") { throw "the programs say $own (rs\Cargo.toml), not $Version" }
    $features = 'optieleven-app/runtime'
    if ($Local) { $features += ',optieleven-app/local-releases,optieleven-admin/local-releases' }
    Invoke-Cargo '-p', 'optieleven-app', '-p', 'optieleven-admin', '-p', 'optieleven-tray', '-p', 'optieleven-console', '-p', 'optieleven-apps', '--bins', '--features', $features

    $app = Join-Path $Dist 'OptiEleven'
    if (Test-Path -LiteralPath $app) { throw "$app is there already" }
    New-Item -ItemType Directory -Path $app | Out-Null
    $built = Join-Path $target 'release'
    foreach ($name in 'OptiEleven.exe', 'OptiEleven-Admin.exe', 'OptiEleven-Tray.exe', 'OptiEleven-Console.exe', 'OptiEleven-Apps.exe') { Copy-Item -LiteralPath (Join-Path $built $name) -Destination $app }
    if (-not $Local) {
        # the made-up releases of the tests are read from a folder that anybody can write
        foreach ($file in Get-ChildItem -LiteralPath $app -File) {
            if ([Text.Encoding]::UTF8.GetString([IO.File]::ReadAllBytes($file.FullName)).Contains('OptiEleven-releases')) { throw "$($file.Name) was built for the tests" }
        }
    }
    # 2.9 looks for this file before it updates, and run.ps1 opens it
    [IO.File]::WriteAllText((Join-Path $app 'OptiEleven.ps1'), (@(
        '# OptiEleven 3 is a program: this only opens it. Version 2.9 looks for this file when it updates.'
        'param([string]$Page)'
        '$a = @{ FilePath = Join-Path $PSScriptRoot ''OptiEleven.exe'' }'
        'if ($Page -match ''^[A-Za-z]{1,20}$'') { $a.ArgumentList = ''--page'', $Page }'
        'Start-Process @a'
    ) -join "`r`n") + "`r`n", (New-Object Text.UTF8Encoding $true))
    # only what is ours: the rest is signed by who made it. OptiEleven-Apps.exe is not signed: each list goes at its end
    & (Join-Path $PSScriptRoot 'Sign.ps1') -Path $app

    Get-ChildItem -LiteralPath $built -File | Where-Object { $_.Extension -in '.dll', '.pri' } | Copy-Item -Destination $app
    # the texts of the controls of Windows, in the languages of the app
    Get-ChildItem -LiteralPath $built -Directory | Where-Object { $_.Name -eq 'Microsoft.UI.Xaml' -or $_.Name -match '^(en|es|fr|ar)-' } | Copy-Item -Destination $app -Recurse
    if (-not (Test-Path -LiteralPath (Join-Path $app 'Microsoft.ui.xaml.dll'))) { throw 'the libraries of the window are not there' }
    Assert-Alone $app

    # it measures the FPS. The program looks at the same fingerprint before it runs it
    $monitor = Join-Path $app 'PresentMon-2.6.1-x64.exe'
    [Net.ServicePointManager]::SecurityProtocol = 'Tls12'
    Invoke-WebRequest https://github.com/GameTechDev/PresentMon/releases/download/v2.6.1/PresentMon-2.6.1-x64.exe -OutFile $monitor -UseBasicParsing
    if ((Get-FileHash -LiteralPath $monitor).Hash -ne '809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a') { throw 'PresentMon is not the one that was checked' }
    "signature of PresentMon: $((Get-AuthenticodeSignature -LiteralPath $monitor).Status)"

    # the licenses of everything that goes inside
    $texts = Join-Path $app 'licenses'
    New-Item -ItemType Directory -Path $texts | Out-Null
    Copy-Item -LiteralPath (Join-Path $root 'LICENSE'), (Join-Path $root 'THIRD-PARTY.md'), (Join-Path $root 'rs\licenses\PresentMon.txt') -Destination $texts
    $all = & cargo metadata --manifest-path $cargo --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc | Out-String | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'cargo metadata failed' }
    $lines = foreach ($one in $all.packages | Where-Object { $_.source } | Sort-Object name, version) {
        "==== $($one.name) $($one.version) - $($one.license) - $($one.repository)"
        Get-ChildItem -LiteralPath (Split-Path $one.manifest_path) -File | Where-Object { $_.Name -match '^(LICEN[CS]E|COPYING|NOTICE)' } | ForEach-Object { [IO.File]::ReadAllText($_.FullName).Trim() }
        ''
    }
    [IO.File]::WriteAllText((Join-Path $texts 'rust.txt'), ($lines -join "`r`n"), $utf8)
}

if (-not $SetupOnly) {
    [IO.File]::WriteAllText((Join-Path $app 'version.txt'), $Version, $utf8)
    # 2.9 keeps what is not in this list: files that the person put there
    $list = Join-Path $app 'files.txt'
    [IO.File]::WriteAllText($list, '', $utf8)
    $names = Get-ChildItem -LiteralPath $app -Recurse -File | ForEach-Object { $_.FullName.Substring($app.Length + 1) } | Sort-Object
    [IO.File]::WriteAllText($list, ($names -join "`r`n") + "`r`n", $utf8)

    Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
    if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip }
    $z = [IO.Compression.ZipFile]::Open($zip, 'Create')
    try { foreach ($name in $names) { [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($z, (Join-Path $app $name), 'OptiEleven/' + $name.Replace('\', '/'), 'Optimal') } }
    finally { $z.Dispose() }
}

$sums = @($zip)
if (-not $From) {
    $env:OPTIELEVEN_ZIP = $zip
    Invoke-Cargo '-p', 'optieleven-setup'
    Copy-Item -LiteralPath (Join-Path $target 'release\OptiEleven-Setup.exe') -Destination $setup -Force
    $alone = Join-Path ([IO.Path]::GetTempPath()) ('optieleven-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $alone | Out-Null
    try {
        # by itself, because these look at whole folders
        $copy = Join-Path $alone 'OptiEleven-Setup.exe'
        Copy-Item -LiteralPath $setup -Destination $copy
        Assert-Alone $alone
        & (Join-Path $PSScriptRoot 'Sign.ps1') -Path $alone
        Copy-Item -LiteralPath $copy -Destination $setup -Force
    }
    finally { Remove-Item -LiteralPath $alone -Recurse -Force }
    $sums += $setup
}
# the first line is always the zip: the copies that update look for that name
$text = foreach ($file in $sums) { "$((Get-FileHash -LiteralPath $file).Hash.ToLower())  $(Split-Path -Leaf $file)" }
[IO.File]::WriteAllText((Join-Path $Dist 'SHA256SUMS.txt'), ($text -join "`n") + "`n", $utf8)
Get-ChildItem -LiteralPath $Dist -File | ForEach-Object { '{0,8:n1} MB  {1}' -f ($_.Length / 1MB), $_.Name }

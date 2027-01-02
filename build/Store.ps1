#Requires -Version 5.1
<#
  Builds the edition of the Microsoft Store (rs\app\src\edition.rs): one program in an MSIX package. It needs Rust and the SDK of Windows.
  It installs nothing and publishes nothing. The package is not signed: Microsoft signs it when the Store accepts it.

  The name and the publisher are the ones that Partner Center gives when the name of the app is reserved.

  Usage:  powershell -ExecutionPolicy Bypass -File build\Store.ps1 -Name 1234Somebody.OptiEleven -Publisher CN=... -PublisherName "..." [-Dist dist]
#>
param(
    [string]$Name = 'OptiEleven.Trial',
    [string]$Publisher = 'CN=OptiEleven Trial',
    [string]$PublisherName = 'OptiEleven Trial',
    [string]$Dist = (Join-Path (Split-Path $PSScriptRoot -Parent) 'dist')
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$cargo = Join-Path $root 'rs\Cargo.toml'
$target = Join-Path $root 'rs\target\store'
$utf8 = New-Object Text.UTF8Encoding $false
New-Item -ItemType Directory -Path $Dist -Force | Out-Null
$Dist = (Resolve-Path -LiteralPath $Dist).Path
$app = Join-Path $Dist 'store'; $msix = Join-Path $Dist 'OptiEleven-Store.msix'
if (Test-Path -LiteralPath $app) { throw "$app is there already" }
$version = [regex]::Match([IO.File]::ReadAllText($cargo), '(?m)^version = "([^"]+)"').Groups[1].Value
$kit = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\10.*\x64\makeappx.exe' | Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $kit) { throw 'the SDK of Windows is not in this PC' }

$env:RUSTFLAGS = '-C target-feature=+crt-static'
& cargo build --manifest-path $cargo --locked --release --target-dir $target -p optieleven-app --features optieleven-app/runtime,optieleven-app/store
if ($LASTEXITCODE -ne 0) { throw 'cargo failed' }
$built = Join-Path $target 'release'
New-Item -ItemType Directory -Path $app, (Join-Path $app 'Assets'), (Join-Path $app 'licenses') | Out-Null
Copy-Item -LiteralPath (Join-Path $built 'OptiEleven.exe') -Destination $app
Get-ChildItem -LiteralPath $built -File | Where-Object { $_.Extension -in '.dll', '.pri' } | Copy-Item -Destination $app
Get-ChildItem -LiteralPath $built -Directory | Where-Object { $_.Name -eq 'Microsoft.UI.Xaml' -or $_.Name -match '^(en|es|fr|ar)-' } | Copy-Item -Destination $app -Recurse
if (-not (Test-Path -LiteralPath (Join-Path $app 'Microsoft.ui.xaml.dll'))) { throw 'the libraries of the window are not there' }

# the licenses of everything that goes inside
Copy-Item -LiteralPath (Join-Path $root 'LICENSE'), (Join-Path $root 'THIRD-PARTY.md') -Destination (Join-Path $app 'licenses')
$all = & cargo metadata --manifest-path $cargo --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc | Out-String | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw 'cargo metadata failed' }
$lines = foreach ($one in $all.packages | Where-Object { $_.source } | Sort-Object name, version) {
    "==== $($one.name) $($one.version) - $($one.license) - $($one.repository)"
    Get-ChildItem -LiteralPath (Split-Path $one.manifest_path) -File | Where-Object { $_.Name -match '^(LICENSE|COPYING|NOTICE)' } | ForEach-Object { [IO.File]::ReadAllText($_.FullName) }
}
[IO.File]::WriteAllText((Join-Path $app 'licenses\Rust.txt'), ($lines -join "`r`n"), $utf8)

# our icon, in the sizes that Windows asks for
Add-Type -AssemblyName System.Drawing
$icon = [Drawing.Image]::FromFile((Join-Path $root 'OptiEleven\assets\logo-512.png'))
$sizes = @(
    @('StoreLogo.png', 50), @('StoreLogo.scale-200.png', 100), @('Square150x150Logo.png', 150), @('Square150x150Logo.scale-200.png', 300)
    @('Square44x44Logo.png', 44), @('Square44x44Logo.scale-200.png', 88)
    foreach ($size in 16, 24, 32, 48, 256) { , @("Square44x44Logo.targetsize-${size}_altform-unplated.png", $size) }
)
foreach ($one in $sizes) {
    $picture = New-Object Drawing.Bitmap $one[1], $one[1]
    $pen = [Drawing.Graphics]::FromImage($picture); $pen.InterpolationMode = 'HighQualityBicubic'; $pen.PixelOffsetMode = 'HighQuality'
    $pen.DrawImage($icon, 0, 0, $one[1], $one[1]); $pen.Dispose()
    $picture.Save((Join-Path $app "Assets\$($one[0])")); $picture.Dispose()
}
$icon.Dispose()

$safe = @{}
foreach ($pair in @{ Name = $Name; Publisher = $Publisher; PublisherName = $PublisherName }.GetEnumerator()) { $safe[$pair.Key] = [Security.SecurityElement]::Escape($pair.Value) }
[IO.File]::WriteAllText((Join-Path $app 'AppxManifest.xml'), @"
<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10" xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10" xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities" IgnorableNamespaces="uap rescap">
  <Identity Name="$($safe.Name)" Publisher="$($safe.Publisher)" Version="$version.0" ProcessorArchitecture="x64" />
  <Properties><DisplayName>OptiEleven</DisplayName><PublisherDisplayName>$($safe.PublisherName)</PublisherDisplayName><Logo>Assets\StoreLogo.png</Logo></Properties>
  <Dependencies><TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.22000.0" MaxVersionTested="10.0.26100.0" /></Dependencies>
  <Resources><Resource Language="en-us" /><Resource Language="es-es" /><Resource Language="fr-fr" /><Resource Language="ar-sa" /></Resources>
  <Applications>
    <Application Id="App" Executable="OptiEleven.exe" EntryPoint="Windows.FullTrustApplication">
      <uap:VisualElements DisplayName="OptiEleven" Description="Check your PC, free up space and see how your games will run" BackgroundColor="transparent" Square150x150Logo="Assets\Square150x150Logo.png" Square44x44Logo="Assets\Square44x44Logo.png" />
    </Application>
  </Applications>
  <Capabilities><Capability Name="internetClient" /><rescap:Capability Name="runFullTrust" /></Capabilities>
</Package>
"@, $utf8)

# One index with the name of the package. The one that the libraries bring has the texts of the controls: only our pictures are added to it,
# because it already has the names of its other files
$parts = Join-Path $Dist 'store-index'
New-Item -ItemType Directory -Path $parts | Out-Null
Copy-Item -LiteralPath (Join-Path $app 'Assets') -Destination $parts -Recurse
Move-Item -LiteralPath (Join-Path $app 'resources.pri') -Destination $parts
$index = Join-Path $Dist 'store-index.xml'
& "$($kit.DirectoryName)\makepri.exe" createconfig /cf $index /dq en-US /o | Out-Null
if ($LASTEXITCODE) { throw 'the settings of the index were not made' }
# without this, each language and each size would go to an index of its own
[IO.File]::WriteAllText($index, ([IO.File]::ReadAllText($index) -replace '(?s)<packaging>.*?</packaging>', ''), $utf8)
& "$($kit.DirectoryName)\makepri.exe" new /pr $parts /cf $index /mn (Join-Path $app 'AppxManifest.xml') /of (Join-Path $app 'resources.pri') /o | Select-Object -Last 3
if ($LASTEXITCODE) { throw 'the index was not made' }
Remove-Item -LiteralPath $index
Remove-Item -LiteralPath $parts -Recurse

& $kit.FullName pack /o /d $app /p $msix | Select-Object -Last 1
if ($LASTEXITCODE) { throw 'the package was not made' }
"$msix, $([math]::Round((Get-Item -LiteralPath $msix).Length / 1MB, 1)) MB"

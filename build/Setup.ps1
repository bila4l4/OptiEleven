#Requires -Version 5.1
<#
  Compiles OptiEleven-Setup.exe with a finished OptiEleven.zip inside, signs it with build\Sign.ps1 (skipped when there is no certificate) and
  writes SHA256SUMS.txt for both files. Build.ps1 runs it at the end; the release workflow runs it again after SignPath signs the zip.
  The first line of SHA256SUMS.txt is always the zip: installed copies and run.ps1 look for that name.
  Usage:  powershell -ExecutionPolicy Bypass -File build\Setup.ps1 [-Dist dist] [-SumsOnly]
#>
param([string]$Dist = (Join-Path (Split-Path $PSScriptRoot -Parent) 'dist'), [switch]$SumsOnly)

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$Dist = (Resolve-Path -LiteralPath $Dist).Path
$zip = Join-Path $Dist 'OptiEleven.zip'; $exe = Join-Path $Dist 'OptiEleven-Setup.exe'

if (-not $SumsOnly) {
    $fw = Join-Path $env:windir 'Microsoft.NET\Framework64\v4.0.30319'; $wpf = Join-Path $fw 'WPF'
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ('optieleven-setup-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $tmp | Out-Null
    try {
        # the version of the zip, for the properties of the file and the warnings of Windows; a build without a tag has none
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $z = [IO.Compression.ZipFile]::OpenRead($zip)
        try {
            $e = $z.Entries | Where-Object { $_.FullName -replace '\\', '/' -eq 'OptiEleven/version.txt' }
            $v = if ($e) { $r = [IO.StreamReader]::new($e.Open()); try { $r.ReadToEnd().Trim().TrimStart('v') } finally { $r.Dispose() } } else { '0.0.0' }
        }
        finally { $z.Dispose() }
        $ver = Join-Path $tmp 'version.cs'
        [IO.File]::WriteAllText($ver, "[assembly: System.Reflection.AssemblyVersion(`"$v`")][assembly: System.Reflection.AssemblyFileVersion(`"$v`")][assembly: System.Reflection.AssemblyInformationalVersion(`"$v`")]")
        $manifest = Join-Path $tmp 'setup.manifest'
        [IO.File]::WriteAllText($manifest, [IO.File]::ReadAllText((Join-Path $root 'launcher\tray.manifest')).Replace('OptiEleven.Tray', 'OptiEleven.Setup'))
        $assets = Join-Path $root 'OptiEleven\assets'; $out = Join-Path $tmp 'OptiEleven-Setup.exe'
        $a = @('/nologo', '/optimize+', '/platform:anycpu', '/target:winexe', "/out:$out", "/win32manifest:$manifest", "/win32icon:$assets\optieleven.ico", "/resource:$zip,OptiEleven.zip", "/resource:$assets\icon-256.png,icon.png") +
            @(@([PSObject].Assembly.Location, 'System.IO.Compression.dll', 'System.IO.Compression.FileSystem.dll', 'System.Xaml.dll', "$wpf\WindowsBase.dll", "$wpf\PresentationCore.dll", "$wpf\PresentationFramework.dll") | ForEach-Object { "/r:$_" }) +
            @((Join-Path $root 'launcher\Setup.cs'), (Join-Path $root 'launcher\Words.cs'), (Join-Path $root 'launcher\Admin.cs'), $ver)
        $log = & (Join-Path $fw 'csc.exe') @a 2>&1
        if ($LASTEXITCODE -ne 0) { throw "csc failed:`n$(($log | Out-String).Trim())" }
        & (Join-Path $PSScriptRoot 'Sign.ps1') -Path $tmp
        Copy-Item -LiteralPath $out -Destination $exe -Force
    }
    finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
}

$lines = foreach ($f in $zip, $exe) { '{0}  {1}' -f (Get-FileHash -LiteralPath $f -Algorithm SHA256).Hash.ToLowerInvariant(), (Split-Path $f -Leaf) }
[IO.File]::WriteAllText((Join-Path $Dist 'SHA256SUMS.txt'), (($lines -join "`n") + "`n"))
$lines

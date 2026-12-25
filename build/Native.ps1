#Requires -Version 5.1
<#
  Compiles launcher\admin.c into OptiEleven-Admin.exe with the C++ tools of Visual Studio (MSVC), which GitHub's Windows machines have.
  On a PC without them it warns and returns $false: that build works, but Windows asks for administrator every time it opens. In GitHub
  Actions it stops instead, so a release never goes out like that.
  Usage:  build\Native.ps1 -Out OptiEleven\OptiEleven-Admin.exe [-Version v2.9.0]
#>
param([string]$Out, [string]$Version = '', [string]$Source = '')   # $Source: the folder with launcher and OptiEleven, instead of the repository

$ErrorActionPreference = 'Stop'
if (-not $Out) { throw 'Where to? -Out <file>' }
$root = if ($Source) { $Source } else { Split-Path $PSScriptRoot -Parent }; $Launcher = Join-Path $root 'launcher'; $Icon = Join-Path $root 'OptiEleven\assets\optieleven.ico'
$find = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$vs = if (Test-Path -LiteralPath $find) { & $find -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath | Select-Object -First 1 }
$vars = if ($vs) { Join-Path $vs 'VC\Auxiliary\Build\vcvars64.bat' }
if (-not $vars -or -not (Test-Path -LiteralPath $vars)) {
    if ($env:GITHUB_ACTIONS) { throw 'MSVC not found: OptiEleven-Admin.exe can not be compiled' }
    Write-Warning 'MSVC not found: this build has no OptiEleven-Admin.exe, so Windows asks for administrator every time it opens.'
    return $false
}

$tmp = Join-Path ([IO.Path]::GetTempPath()) ('optieleven-native-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
    $v = if ($Version -match '^v?(\d+(\.\d+){1,3})$') { $Matches[1] } else { '0.0.0' }
    $n = (@($v -split '\.') + 0, 0, 0, 0)[0..3] -join ','
    Copy-Item -LiteralPath $Icon -Destination (Join-Path $tmp 'app.ico')
    [IO.File]::WriteAllText((Join-Path $tmp 'admin.manifest'), [IO.File]::ReadAllText((Join-Path $Launcher 'tray.manifest')).Replace('OptiEleven.Tray', 'OptiEleven.Admin'))
    [IO.File]::WriteAllText((Join-Path $tmp 'admin.rc'), @"
1 ICON "app.ico"
1 24 "admin.manifest"
1 VERSIONINFO
FILEVERSION $n
PRODUCTVERSION $n
FILEOS 0x40004
FILETYPE 1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "OptiEleven"
      VALUE "FileDescription", "OptiEleven"
      VALUE "FileVersion", "$v"
      VALUE "InternalName", "OptiEleven-Admin"
      VALUE "OriginalFilename", "OptiEleven-Admin.exe"
      VALUE "ProductName", "OptiEleven"
      VALUE "ProductVersion", "$v"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"@)
    # /MT: nothing else has to be installed. DEPENDENTLOADFLAG: the DLLs of Windows come from System32, wherever this file is
    [IO.File]::WriteAllText((Join-Path $tmp 'build.cmd'), @"
@echo off
call "$vars" >nul 2>nul || exit /b 1
cd /d "%~dp0" || exit /b 1
rc /nologo admin.rc || exit /b 1
cl /nologo /W4 /WX /O1 /MT /GS /sdl /guard:cf /DUNICODE /D_UNICODE /D_WIN32_WINNT=0x0A00 "$(Join-Path $Launcher 'admin.c')" admin.res /Fe:OptiEleven-Admin.exe /link /WX /SUBSYSTEM:WINDOWS /MANIFEST:NO /INCREMENTAL:NO /DYNAMICBASE /HIGHENTROPYVA /NXCOMPAT /guard:cf /CETCOMPAT /DEPENDENTLOADFLAG:0x800 kernel32.lib advapi32.lib secur32.lib shell32.lib ole32.lib userenv.lib uuid.lib
"@, [Text.Encoding]::Default)
    $ErrorActionPreference = 'Continue'   # what it writes on the error stream is not a failure: the exit code says it
    $log = & (Join-Path ([Environment]::SystemDirectory) 'cmd.exe') /d /c (Join-Path $tmp 'build.cmd') 2>&1; $code = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    if ($code -ne 0) { throw "OptiEleven-Admin.exe does not compile:`n$(($log | Out-String).Trim())" }
    Copy-Item -LiteralPath (Join-Path $tmp 'OptiEleven-Admin.exe') -Destination $Out -Force
    $true
}
finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }

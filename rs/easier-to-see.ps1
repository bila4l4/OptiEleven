<#
  Pictures of each page with the largest text of Windows, and with a contrast theme. Only for GitHub runners: it changes
  the settings of Windows and does not put them back.
#>
param([string]$Program, [string]$Folder)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Only on a GitHub runner.' }
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -Namespace OE -Name See -MemberDefinition @'
[StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
public struct Contrast { public int Size; public int Flags; public string Scheme; }
[DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
public static extern bool SystemParametersInfo(uint action, uint size, ref Contrast contrast, uint how);
'@
[void](New-Item -ItemType Directory -Force $Folder)
$pages = 'home', 'check', 'optimize', 'games', 'files', 'clean', 'programs', 'repair', 'history', 'settings'

function Save-Pages([string]$Kind) {
    foreach ($page in $pages) {
        $window = Start-Process $Program -ArgumentList '--page', $page -PassThru
        $end = (Get-Date).AddSeconds(30)
        do { Start-Sleep -Milliseconds 200; $window.Refresh() } until ($window.HasExited -or $window.MainWindowHandle -ne 0 -or (Get-Date) -gt $end)
        Start-Sleep 3
        $window.Refresh()
        if ($window.HasExited) { throw "$Kind, ${page}: the window closed by itself" }
        $size = [Windows.Forms.Screen]::PrimaryScreen.Bounds
        $picture = New-Object Drawing.Bitmap $size.Width, $size.Height
        $paint = [Drawing.Graphics]::FromImage($picture)
        $paint.CopyFromScreen($size.Location, [Drawing.Point]::Empty, $size.Size)
        $picture.Save((Join-Path $Folder "$Kind-$page.png"))
        $paint.Dispose(); $picture.Dispose()
        [void]$window.CloseMainWindow()
        if (-not $window.WaitForExit(15000)) { $window.Kill() }
    }
}

$key = 'HKCU:\Software\Microsoft\Accessibility'
if (-not (Test-Path $key)) { [void](New-Item -Force $key) }
Set-ItemProperty $key TextScaleFactor 200 -Type DWord
Save-Pages 'large'
Set-ItemProperty $key TextScaleFactor 100 -Type DWord

$contrast = New-Object OE.See+Contrast
$contrast.Size = [Runtime.InteropServices.Marshal]::SizeOf($contrast)
$contrast.Flags = 1
$contrast.Scheme = 'High Contrast Black'
if (-not [OE.See]::SystemParametersInfo(0x43, $contrast.Size, [ref]$contrast, 3)) { throw 'Windows did not change to the contrast theme.' }
Start-Sleep 5
Save-Pages 'contrast'

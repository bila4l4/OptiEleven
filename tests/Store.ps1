# The package of the Microsoft Store, on a runner of GitHub: it is installed, all its pages are opened, and it takes the exam of the Store.
param(
    [Parameter(Mandatory = $true)][string]$Package,
    [Parameter(Mandatory = $true)][ValidateSet('open', 'exam')][string]$Part,
    [Parameter(Mandatory = $true)][string]$Result
)
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'only on a runner of GitHub: it installs a package and a certificate' }
$ErrorActionPreference = 'Stop'
[void](New-Item -ItemType Directory -Force $Result)
$log = Join-Path $Result "$Part.txt"
function Say([string]$Text) { $Text | Tee-Object $log -Append }

# Microsoft signs the real one. This signature is only good on this runner
$kit = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\10.*\x64\signtool.exe' | Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
$cert = New-SelfSignedCertificate -Type Custom -Subject 'CN=04064EBC-15E5-4B4B-A1A4-82FA07A6C9F9' -KeyUsage DigitalSignature -CertStoreLocation Cert:\CurrentUser\My -TextExtension @('2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}')
$file = Join-Path $env:RUNNER_TEMP 'trial.cer'
[void](Export-Certificate -Cert $cert -FilePath $file)
[void](Import-Certificate -FilePath $file -CertStoreLocation Cert:\LocalMachine\TrustedPeople)
& $kit.FullName sign /fd SHA256 /sha1 $cert.Thumbprint $Package | Select-Object -Last 1
if ($LASTEXITCODE) { throw 'the package was not signed' }

# The Store brings this by itself; here it comes from Microsoft's own package
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [IO.Compression.ZipFile]::OpenRead($Package)
$reader = New-Object IO.StreamReader $zip.GetEntry('AppxManifest.xml').Open()
$needs = ([xml]$reader.ReadToEnd()).Package.Dependencies.PackageDependency
$reader.Dispose(); $zip.Dispose()
$version = $needs.MinVersion -replace '\.0$', ''
$nuget = Join-Path $env:RUNNER_TEMP 'runtime.zip'
(New-Object Net.WebClient).DownloadFile("https://api.nuget.org/v3-flatcontainer/microsoft.windowsappsdk.runtime/$version/microsoft.windowsappsdk.runtime.$version.nupkg", $nuget)
$runtime = Join-Path $env:RUNNER_TEMP "$($needs.Name).msix"
$zip = [IO.Compression.ZipFile]::OpenRead($nuget)
$entry = $zip.Entries | Where-Object { $_.FullName -match 'win10-x64/' -and $_.Name -eq "$($needs.Name).msix" } | Select-Object -First 1
[IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $runtime)
$zip.Dispose()
$signature = Get-AuthenticodeSignature $runtime
if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -ne $needs.Publisher) { throw "the runtime is not Microsoft's: $($signature.Status)" }
Add-AppxPackage $runtime
Say "runtime: $($needs.Name) $($needs.MinVersion)"

if ($Part -eq 'exam') {
    $exam = 'C:\Program Files (x86)\Windows Kits\10\App Certification Kit\appcert.exe'
    & $exam reset | Out-Null
    & $exam test -appxpackagepath $Package -reportoutputpath "$Result\exam.xml" | Select-Object -Last 3
    if (-not (Test-Path "$Result\exam.xml")) { throw 'there is no report' }
    [xml]$report = Get-Content "$Result\exam.xml"
    Say "overall: $($report.REPORT.OVERALL_RESULT)"
    foreach ($test in $report.SelectNodes('//TEST')) {
        if ($test.RESULT.InnerText -eq 'PASS') { continue }
        Say "$($test.RESULT.InnerText) | optional $($test.OPTIONAL) | $($test.NAME)"
        $test.SelectNodes('MESSAGES/MESSAGE') | Select-Object -First 6 | ForEach-Object { Say "      $($_.TEXT)" }
    }
    if ($report.REPORT.OVERALL_RESULT -ne 'PASS') { exit 1 }
    exit 0
}

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
$is = [Windows.Automation.AutomationElement]
function Save-Picture([string]$Name) {
    $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = New-Object Drawing.Bitmap $b.Width, $b.Height
    $g = [Drawing.Graphics]::FromImage($picture); $g.CopyFromScreen(0, 0, 0, 0, $picture.Size); $g.Dispose()
    $picture.Save("$Result\$Name.png"); $picture.Dispose()
}
function Get-Ours { Get-Process OptiEleven -ErrorAction SilentlyContinue | Where-Object MainWindowHandle -ne 0 | Select-Object -First 1 }
function Get-Words {
    $all = $root.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition)
    @($all | ForEach-Object { try { $_.Current.Name } catch { } } | Where-Object { $_ } | Select-Object -Unique)
}
function Find-Part([string]$Id) { $root.FindFirst('Descendants', (New-Object Windows.Automation.PropertyCondition $is::AutomationIdProperty, $Id)) }

$wrong = @()
Add-AppxPackage $Package
$own = Get-AppxPackage BLAD.OptiEleven
Say "installed: $($own.PackageFullName) ($($own.Status))"
$program = Join-Path $own.InstallLocation 'OptiEleven.exe'
Start-Process explorer.exe "shell:AppsFolder\$($own.PackageFamilyName)!App"
$clock = [Diagnostics.Stopwatch]::StartNew()
while (-not ($p = Get-Ours) -and $clock.Elapsed.TotalSeconds -lt 60) { Start-Sleep -Milliseconds 300 }
if (-not $p) { Save-Picture 'no-window'; throw 'the window did not open' }
Say "window after $([int]$clock.Elapsed.TotalSeconds) s"
if ($p.Path -ne $program) { $wrong += "it is another program: $($p.Path)" }
Start-Sleep 5
$root = $is::FromHandle($p.MainWindowHandle)

# nothing of what this edition does not have, and no word about it
$never = '(?i)optieleven\.(app|es)\b|releases|Administrator|restore point|Undo|Recommended|Uninstall|winget|Change DNS|Update by itself|Ask for permission|GitHub'
foreach ($page in 'home', 'check', 'repair.net', 'repair.crashes', 'check.parts', 'clean.junk', 'clean.large', 'clean.same', 'clean.disk', 'games', 'tools', 'files', 'settings') {
    Invoke-CommandInDesktopPackage -PackageFamilyName $own.PackageFamilyName -AppId App -Command $program -Args "--page $page"
    Start-Sleep 6
    if (-not (Get-Ours)) { Save-Picture "gone-$page"; throw "the window is gone at $page" }
    $words = Get-Words
    $words | Set-Content "$Result\page-$page.txt" -Encoding UTF8
    Save-Picture "page-$page"
    $bad = @($words -match $never)
    Say "${page}: $($words.Count) texts$(if ($bad) { ", and it says: $($bad -join ' | ')" })"
    if ($bad -or $words.Count -lt 10) { $wrong += $page }
}

# the check only reads. The AI is not asked
Invoke-CommandInDesktopPackage -PackageFamilyName $own.PackageFamilyName -AppId App -Command $program -Args '--page check'
Start-Sleep 4
$button = Find-Part 'check-pc'
if ($button) {
    $button.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    Start-Sleep 40
    $words = Get-Words
    $words | Set-Content "$Result\checked.txt" -Encoding UTF8
    Save-Picture 'checked'
    Say "checked: $($words.Count) texts"
    if ($words -match 'recommended setting') { $wrong += 'the check speaks of settings that are not there' }
} else { $wrong += 'there is no button to check' }

$open = (Get-Process OptiEleven* | ForEach-Object Name | Select-Object -Unique) -join ', '
Say "programs: $open"
if ($open -ne 'OptiEleven, OptiEleven-Tray') { $wrong += "programs: $open" }

# the icon beside the clock: its window, the meter, and that it opens with Windows only if the person wants it
function Invoke-Switch([string]$Id) {
    $one = Find-Part $Id
    if (-not $one) { $script:wrong += "there is no switch $Id"; return }
    $one.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Toggle()
    Start-Sleep 4
    $one.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Current.ToggleState
}
Invoke-CommandInDesktopPackage -PackageFamilyName $own.PackageFamilyName -AppId App -Command $program -Args '--page settings'
Start-Sleep 6
foreach ($id in 'starts', 'bar', 'meter') {
    $now = Invoke-Switch $id
    Say "switch ${id}: $now"
    if ($now -ne 'On') { $wrong += "switch $id" }
}
$task = Get-ItemProperty "HKCU:\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData\$($own.PackageFamilyName)\OptiElevenIcon" -ErrorAction SilentlyContinue
Say "opens with Windows: state $($task.State)"
if ($task.State -ne 2) { $wrong += 'the task of Windows is not on' }
Save-Picture 'bar-and-meter'
$all = @(Get-CimInstance Win32_Process -Filter "Name like 'OptiEleven%'")
Say "open: $(@($all | ForEach-Object { ($_.CommandLine -replace '.*\.exe"?\s*', '') + '/' + $_.Name }) -join ', ')"
if (-not ($all.CommandLine -match '--meter')) { $wrong += 'the meter is not open' }
Invoke-CommandInDesktopPackage -PackageFamilyName $own.PackageFamilyName -AppId App -Command $program -Args '--small'
Start-Sleep 7
$small = Get-CimInstance Win32_Process -Filter "Name = 'OptiEleven.exe'" | Where-Object CommandLine -match '--small' | Select-Object -First 1
if ($small) {
    $root = $is::FromHandle((Get-Process -Id $small.ProcessId).MainWindowHandle)
    foreach ($part in 0..4) {
        $list = (Find-Part 'parts').FindAll('Children', [Windows.Automation.Condition]::TrueCondition)
        $list[$part].GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Select()
        Start-Sleep 3
        $words = Get-Words
        $words | Set-Content "$Result\small-$part.txt" -Encoding UTF8
        Save-Picture "small-$part"
        $bad = @($words -match $never)
        Say "small window ${part}: $($words.Count) texts, $($list.Count) parts$(if ($bad) { ", and it says: $($bad -join ' | ')" })"
        if ($bad -or $words.Count -lt 8 -or $list.Count -ne 5) { $wrong += "small window $part" }
    }
    $list[0].GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Select()
    Start-Sleep 2
    (Find-Part 'free-memory').GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    Start-Sleep 8
    Save-Picture 'freed'
    $said = @(Get-Words) -match 'Recovered|no memory to recover|There was no' | Select-Object -First 1
    Say "freed: $said"
    if (-not $said) { $wrong += 'the memory was not freed' }
} else { $wrong += 'there is no small window' }
Get-Process OptiEleven* | Where-Object Path -like "$($own.InstallLocation)*" | Stop-Process
Start-Sleep 2
Remove-AppxPackage $own.PackageFullName
if (Get-AppxPackage BLAD.OptiEleven) { $wrong += 'it is not removed' } else { Say 'removed' }
if ($wrong) { Say "WRONG: $($wrong -join '; ')"; exit 1 }
Say 'all right'

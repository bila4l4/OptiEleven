# OptiEleven in one line
#   irm optieleven.app | iex
#
# If OptiEleven is installed, it opens it: it updates itself. If not, it downloads the installer of the latest release from
# GitHub, checks it against SHA256SUMS.txt and opens it. Windows asks for an administrator once. Nothing else is downloaded.
# Kept ASCII-only on purpose: it is read as text by Invoke-RestMethod.

& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'   # the progress bar makes downloads in PowerShell 5.1 very slow
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $repo = 'bila4l4/OptiEleven'
    $name = 'OptiEleven-Setup.exe'
    function Write-Step([string]$Text) { Write-Host '  OptiEleven  ' -ForegroundColor White -BackgroundColor DarkBlue -NoNewline; Write-Host " $Text" }

    # The latest release comes from the redirect of github.com/<repo>/releases/latest (-> .../tag/vX.Y.Z). That page has no
    # rate limit, unlike api.github.com. Both files are asked of the same release, even if a new one comes out in between.
    function Get-Latest {
        $ask = [Net.HttpWebRequest]::Create("https://github.com/$repo/releases/latest")
        $ask.AllowAutoRedirect = $false; $ask.Method = 'HEAD'; $ask.Timeout = 15000; $ask.UserAgent = 'OptiEleven-launcher'
        $answer = $ask.GetResponse(); $to = $answer.Headers['Location']; $answer.Close()
        if ($to -notmatch '/releases/tag/(v\d+(\.\d+){1,3})$') { throw "couldn't read the latest version from GitHub" }
        $Matches[1]
    }

    function Get-Expected([string[]]$Lines) {
        foreach ($line in $Lines) { if ($line -match '^([0-9a-fA-F]{64}) [ *]?OptiEleven-Setup\.exe\s*$') { return $Matches[1] } }
        throw "SHA256SUMS.txt has no line for $name"
    }

    # A release without a signature is accepted for now. One with a signature that is not good is not.
    function Assert-Setup([string]$File, [string]$Expected) {
        if ((Get-FileHash -LiteralPath $File -Algorithm SHA256).Hash -ne $Expected) { throw "$name does not match SHA256SUMS.txt: the download is damaged or altered" }
        $signature = "$((Get-AuthenticodeSignature -LiteralPath $File).Status)"
        if ($signature -notin 'Valid', 'NotSigned') { throw "the signature of $name is not valid ($signature)" }
    }

    Write-Host ''
    if ([Environment]::OSVersion.Version.Build -lt 22000) { Write-Step 'OptiEleven is for Windows 11.'; return }
    $there = Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'OptiEleven\app\OptiEleven.exe'
    if (Test-Path -LiteralPath $there) { Write-Step 'Opening OptiEleven...'; Start-Process -FilePath $there; Write-Host ''; return }

    # a folder with a new name: nobody can have left something in it
    $folder = Join-Path ([IO.Path]::GetTempPath()) "OptiEleven-$([guid]::NewGuid().ToString('N'))"
    try {
        $version = Get-Latest
        $from = "https://github.com/$repo/releases/download/$version"
        $setup = Join-Path $folder $name; $sums = Join-Path $folder 'SHA256SUMS.txt'
        [void](New-Item -ItemType Directory -Path $folder)
        Write-Step "Downloading OptiEleven $version..."
        Invoke-WebRequest "$from/SHA256SUMS.txt" -OutFile $sums -UseBasicParsing -TimeoutSec 60
        Invoke-WebRequest "$from/$name" -OutFile $setup -UseBasicParsing -TimeoutSec 600
        Assert-Setup $setup (Get-Expected (Get-Content -LiteralPath $sums))
        Write-Step 'Download verified (SHA256). Opening the installer...'
        Start-Process -FilePath $setup -Wait
    }
    catch {
        Write-Step "Nothing was installed: $($_.Exception.Message)"
        Write-Step "You can download it from https://github.com/$repo/releases/latest"
    }
    finally { Remove-Item -LiteralPath $folder -Recurse -Force -ErrorAction SilentlyContinue }
    Write-Host ''
}

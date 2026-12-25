# Startup engine: what starts with Windows and the switch of Task Manager (StartupApproved keys), so it is reversible. No window code:
# the page, Home and Check my PC share it.

$StartupSources = @(
    @{ Kind = 'Reg';    Path = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run';
       Approved = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'; Scope = 'Tu usuario'; Admin = $false }
    @{ Kind = 'Reg';    Path = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run';
       Approved = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'; Scope = 'Todos los usuarios'; Admin = $true }
    @{ Kind = 'Reg';    Path = 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run';
       Approved = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32'; Scope = 'Todos los usuarios'; Admin = $true }
    @{ Kind = 'Folder'; Path = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Startup";
       Approved = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder'; Scope = 'Tu usuario'; Admin = $false }
    @{ Kind = 'Folder'; Path = "$env:ProgramData\Microsoft\Windows\Start Menu\Programs\StartUp";
       Approved = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder'; Scope = 'Todos los usuarios'; Admin = $true }
)
if ($script:OtherAccount) { $StartupSources = @($StartupSources | Where-Object { $_.Admin }) }   # "Tu usuario" would be another account (Get-OtherAccount in OptiEleven.ps1)

function Get-StartupApproved([string]$Key, [string]$Name) {
    try {
        $v = (Get-Item -LiteralPath $Key -ErrorAction Stop).GetValue($Name)
        if ($v -is [byte[]] -and $v.Length -gt 0) { return (($v[0] -band 1) -eq 0) }
    }
    catch {}
    return $true
}

function Set-StartupApproved([string]$Key, [string]$Name, [bool]$On) {
    if (-not (Test-Path -LiteralPath $Key)) { New-Item -Path $Key -Force | Out-Null }
    $bytes = New-Object byte[] 12
    if ($On) { $bytes[0] = 2 } else { $bytes[0] = 3; [BitConverter]::GetBytes([DateTime]::Now.ToFileTime()).CopyTo($bytes, 4) }
    New-ItemProperty -LiteralPath $Key -Name $Name -Value $bytes -PropertyType Binary -Force | Out-Null
}

# -Quick leaves the shortcuts without what they open: Home only counts, and finding it out is slow (Windows Script Host)
function Get-StartupEntries([switch]$Quick) {
    $shell = $null
    foreach ($s in $StartupSources) {
        if ($s.Kind -eq 'Reg') {
            if (-not (Test-Path -LiteralPath $s.Path)) { continue }
            $k = Get-Item -LiteralPath $s.Path
            foreach ($n in $k.GetValueNames()) {
                if (-not $n) { continue }
                [pscustomobject]@{ Name = $n; Command = [string]$k.GetValue($n); Scope = $s.Scope; Approved = $s.Approved; Admin = $s.Admin
                                   Enabled = (Get-StartupApproved $s.Approved $n) }
            }
        }
        else {
            if (-not (Test-Path -LiteralPath $s.Path)) { continue }
            foreach ($f in Get-ChildItem -LiteralPath $s.Path -File -Force -ErrorAction SilentlyContinue | Where-Object Name -ne 'desktop.ini') {
                $cmd = $f.FullName
                if ($f.Extension -eq '.lnk' -and -not $Quick) { try { if (-not $shell) { $shell = New-Object -ComObject WScript.Shell }; $cmd = $shell.CreateShortcut($f.FullName).TargetPath } catch {} }
                [pscustomobject]@{ Name = $f.BaseName; Command = $cmd; Scope = $s.Scope; Approved = $s.Approved; Admin = $s.Admin
                                   Enabled = (Get-StartupApproved $s.Approved $f.Name); FileName = $f.Name }
            }
        }
    }
}

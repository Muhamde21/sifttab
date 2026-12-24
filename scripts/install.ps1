$ErrorActionPreference = "Stop"
$repo = "Muhamde21/sifttab"
$installDir = Join-Path $env:LOCALAPPDATA "Programs\SiftTab"
$exePath = Join-Path $installDir "sifttab.exe"

Write-Host "==> SiftTab Windows Installer" -ForegroundColor Cyan

# Query GitHub Releases API (fallback to /releases list so any tag works reliably)
function Get-ReleaseAssetUrl([string]$assetName) {
    foreach ($endpoint in @(
        "https://api.github.com/repos/$repo/releases/latest",
        "https://api.github.com/repos/$repo/releases"
    )) {
        try {
            $resp = Invoke-RestMethod -Uri $endpoint -Headers @{ "User-Agent" = "sifttab-installer" }
            $releases = if ($resp -is [array]) { $resp } else { @($resp) }
            foreach ($rel in $releases) {
                foreach ($a in $rel.assets) {
                    if ($a.name -eq $assetName) { return $a.browser_download_url }
                }
            }
        } catch {}
    }
    return $null
}

# Helper: verify downloaded file against single clean SHA256SUMS.txt
function Verify-Checksum([string]$filePath, [string]$assetName) {
    $sumsUrl = Get-ReleaseAssetUrl "SHA256SUMS.txt"
    if (-not $sumsUrl) { return }
    $sp = Join-Path $env:TEMP "SiftTab-SHA256SUMS.txt"
    Invoke-WebRequest -Uri $sumsUrl -OutFile $sp
    $line = Get-Content $sp | Where-Object { $_ -match ("\s+" + [regex]::Escape($assetName) + "$") } | Select-Object -First 1
    Remove-Item -LiteralPath $sp -Force -ErrorAction SilentlyContinue
    if (-not $line) { return }
    $expected = ($line.Trim() -split '\s+')[0]
    $actual = (Get-FileHash $filePath -Algorithm SHA256).Hash
    if ($expected.ToUpper() -ne $actual.ToUpper()) {
        Remove-Item -LiteralPath $filePath -Force -ErrorAction SilentlyContinue
        throw "SHA-256 mismatch for $assetName!"
    }
    Write-Host "==> SHA-256 verified OK ($assetName)" -ForegroundColor Green
}

# Prefer the self-contained Setup.exe (bundles binary, icon, docs, licenses, and WebView2 Bootstrapper)
$setupUrl = Get-ReleaseAssetUrl "SiftTab-Setup.exe"
if ($setupUrl) {
    $setupPath = Join-Path $env:TEMP "SiftTab-Setup.exe"
    Write-Host "==> Downloading self-contained SiftTab-Setup.exe..." -ForegroundColor Cyan
    Invoke-WebRequest -Uri $setupUrl -OutFile $setupPath
    Verify-Checksum $setupPath "SiftTab-Setup.exe"
    Start-Process -FilePath $setupPath
    exit 0
}

# Fallback: portable sifttab.exe + official WebView2 Bootstrapper
$exeUrl = Get-ReleaseAssetUrl "sifttab.exe"
if (-not $exeUrl) {
    throw "No published Windows release found yet for $repo. Push a release tag (e.g. v0.1.0) so GitHub Actions publishes it."
}

New-Item -ItemType Directory -Force -Path $installDir | Out-Null
$wv2Keys = @(
    "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
    "HKCU:\Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
)
$hasWv2 = $false
foreach ($k in $wv2Keys) {
    if (Test-Path $k) {
        $v = (Get-ItemProperty -Path $k -ErrorAction SilentlyContinue).pv
        if ($v -and $v -ne "0.0.0.0") { $hasWv2 = $true; break }
    }
}
if (-not $hasWv2) {
    Write-Host "==> Installing official Microsoft Edge WebView2 Runtime..." -ForegroundColor Yellow
    $bs = Join-Path $env:TEMP "MicrosoftEdgeWebview2Setup.exe"
    Invoke-WebRequest "https://go.microsoft.com/fwlink/p/?LinkId=2124703" -OutFile $bs
    Start-Process -FilePath $bs -ArgumentList "/silent","/install" -Wait
    Remove-Item -LiteralPath $bs -Force -ErrorAction SilentlyContinue
}

Invoke-WebRequest -Uri $exeUrl -OutFile $exePath
Verify-Checksum $exePath "sifttab.exe"

$wsh = New-Object -ComObject WScript.Shell
foreach ($lnkDir in @(
    [Environment]::GetFolderPath("Desktop"),
    (Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs")
)) {
    $lnk = $wsh.CreateShortcut((Join-Path $lnkDir "SiftTab.lnk"))
    $lnk.TargetPath = $exePath
    $lnk.WorkingDirectory = $installDir
    $lnk.Description = "SiftTab"
    $lnk.Save()
}
Write-Host "==> Installed successfully to $exePath" -ForegroundColor Green
Start-Process $exePath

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

# Prefer the self-contained Setup.exe (bundles binary, icon, docs, licenses, and WebView2 Bootstrapper)
$setupUrl = Get-ReleaseAssetUrl "SiftTab-Setup.exe"
if ($setupUrl) {
    $setupPath = Join-Path $env:TEMP "SiftTab-Setup.exe"
    Write-Host "==> Downloading self-contained SiftTab-Setup.exe..." -ForegroundColor Cyan
    Invoke-WebRequest -Uri $setupUrl -OutFile $setupPath
    $hashUrl = Get-ReleaseAssetUrl "SiftTab-Setup.exe.sha256"
    if ($hashUrl) {
        $hp = "$setupPath.sha256"
        Invoke-WebRequest -Uri $hashUrl -OutFile $hp
        $expected = (Get-Content $hp).Split(" ")[0].Trim()
        $actual = (Get-FileHash $setupPath -Algorithm SHA256).Hash
        Remove-Item -LiteralPath $hp -Force -ErrorAction SilentlyContinue
        if ($expected -ne $actual) {
            Remove-Item -LiteralPath $setupPath -Force -ErrorAction SilentlyContinue
            throw "SHA-256 mismatch for SiftTab-Setup.exe!"
        }
        Write-Host "==> SHA-256 verified OK" -ForegroundColor Green
    }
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
$hashUrl = Get-ReleaseAssetUrl "sifttab.exe.sha256"
if ($hashUrl) {
    $hp = "$exePath.sha256"
    Invoke-WebRequest -Uri $hashUrl -OutFile $hp
    $expected = (Get-Content $hp).Split(" ")[0].Trim()
    $actual = (Get-FileHash $exePath -Algorithm SHA256).Hash
    Remove-Item -LiteralPath $hp -Force -ErrorAction SilentlyContinue
    if ($expected -ne $actual) {
        Remove-Item -LiteralPath $exePath -Force -ErrorAction SilentlyContinue
        throw "SHA-256 mismatch!"
    }
}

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

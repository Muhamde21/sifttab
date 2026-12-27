$ErrorActionPreference = "Stop"
$repo = "Muhamde21/sifttab"
$installDir = Join-Path $env:LOCALAPPDATA "Programs\SiftTab"
$exePath = Join-Path $installDir "sifttab.exe"

Write-Host "==> SiftTab Windows Installer" -ForegroundColor Cyan

# Query GitHub Releases API and resolve both the asset URL and SHA256SUMS.txt URL
# from the exact same release object so they can never drift across releases.
function Get-ReleaseAssets([string]$preferredAssetName) {
    foreach ($endpoint in @(
        "https://api.github.com/repos/$repo/releases/latest",
        "https://api.github.com/repos/$repo/releases"
    )) {
        try {
            $resp = Invoke-RestMethod -Uri $endpoint -Headers @{ "User-Agent" = "sifttab-installer" }
            $releases = if ($resp -is [array]) { $resp } else { @($resp) }
            foreach ($rel in $releases) {
                $assetUrl = $null
                $sumsUrl = $null
                foreach ($a in $rel.assets) {
                    if ($a.name -eq $preferredAssetName) { $assetUrl = $a.browser_download_url }
                    if ($a.name -eq "SHA256SUMS.txt") { $sumsUrl = $a.browser_download_url }
                }
                if ($assetUrl) {
                    return @{
                        AssetName = $preferredAssetName
                        AssetUrl  = $assetUrl
                        SumsUrl   = $sumsUrl
                        TagName   = $rel.tag_name
                    }
                }
            }
        } catch {}
    }
    return $null
}

# Fail-closed SHA-256 verification against SHA256SUMS.txt from the same release.
function Verify-Checksum([string]$filePath, [string]$assetName, [string]$sumsUrl) {
    if (-not $sumsUrl) {
        Remove-Item -LiteralPath $filePath -Force -ErrorAction SilentlyContinue
        throw "Refusing to install ${assetName}: SHA256SUMS.txt missing from release."
    }
    $sp = Join-Path $env:TEMP ("SiftTab-SHA256SUMS-" + [guid]::NewGuid().ToString("N") + ".txt")
    try {
        Invoke-WebRequest -Uri $sumsUrl -OutFile $sp -UseBasicParsing
        $line = Get-Content $sp | Where-Object {
            $parts = $_.Trim() -split '\s+'
            $parts.Length -ge 2 -and $parts[1] -eq $assetName
        } | Select-Object -First 1
    } finally {
        Remove-Item -LiteralPath $sp -Force -ErrorAction SilentlyContinue
    }
    if (-not $line) {
        Remove-Item -LiteralPath $filePath -Force -ErrorAction SilentlyContinue
        throw "Refusing to install ${assetName}: no checksum entry found in SHA256SUMS.txt."
    }
    $expected = ($line.Trim() -split '\s+')[0]
    $actual = (Get-FileHash $filePath -Algorithm SHA256).Hash
    if ($expected.ToUpperInvariant() -ne $actual.ToUpperInvariant()) {
        Remove-Item -LiteralPath $filePath -Force -ErrorAction SilentlyContinue
        throw "SHA-256 mismatch for $assetName!"
    }
    Write-Host "==> SHA-256 verified OK ($assetName)" -ForegroundColor Green
}

# Prefer the self-contained Setup.exe (bundles binary, icon, docs, licenses, and WebView2 Bootstrapper)
$setupInfo = Get-ReleaseAssets "SiftTab-Setup.exe"
if ($setupInfo) {
    $setupPath = Join-Path $env:TEMP ("SiftTab-Setup-" + [guid]::NewGuid().ToString("N") + ".exe")
    Write-Host "==> Downloading self-contained SiftTab-Setup.exe ($($setupInfo.TagName))..." -ForegroundColor Cyan
    Invoke-WebRequest -Uri $setupInfo.AssetUrl -OutFile $setupPath -UseBasicParsing
    Verify-Checksum $setupPath "SiftTab-Setup.exe" $setupInfo.SumsUrl
    Start-Process -FilePath $setupPath
    exit 0
}

# Fallback: portable sifttab.exe + official WebView2 Bootstrapper
$exeInfo = Get-ReleaseAssets "sifttab.exe"
if (-not $exeInfo) {
    throw "No published Windows release found for $repo."
}

New-Item -ItemType Directory -Force -Path $installDir | Out-Null
$wv2Keys = @(
    "HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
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
    $bs = Join-Path $env:TEMP ("MicrosoftEdgeWebview2Setup-" + [guid]::NewGuid().ToString("N") + ".exe")
    Invoke-WebRequest "https://go.microsoft.com/fwlink/p/?LinkId=2124703" -OutFile $bs -UseBasicParsing
    Start-Process -FilePath $bs -ArgumentList "/silent","/install" -Wait
    Remove-Item -LiteralPath $bs -Force -ErrorAction SilentlyContinue
}

# Download to a temp file, verify SHA-256, then atomically replace $exePath so a
# failed download or checksum mismatch never destroys an existing working install.
$tmpExe = Join-Path $installDir ("sifttab.exe.tmp-" + [guid]::NewGuid().ToString("N"))
try {
    Invoke-WebRequest -Uri $exeInfo.AssetUrl -OutFile $tmpExe -UseBasicParsing
    Verify-Checksum $tmpExe "sifttab.exe" $exeInfo.SumsUrl
    Move-Item -LiteralPath $tmpExe -Destination $exePath -Force
} catch {
    Remove-Item -LiteralPath $tmpExe -Force -ErrorAction SilentlyContinue
    throw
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

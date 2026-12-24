$ErrorActionPreference = "Stop"
$repo = "Muhamde21/lite-browser"
$installDir = Join-Path $env:LOCALAPPDATA "Programs\LiteBrowser"
$exePath = Join-Path $installDir "lite-browser.exe"
$hashPath = "$exePath.sha256"

Write-Host "==> Lite Browser Windows Installer" -ForegroundColor Cyan
New-Item -ItemType Directory -Force -Path $installDir | Out-Null

# 1. Ensure Microsoft Edge WebView2 Runtime is installed (official Evergreen Bootstrapper)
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
    Write-Host "==> WebView2 Runtime not found. Downloading official Microsoft Evergreen Bootstrapper..." -ForegroundColor Yellow
    $bs = Join-Path $env:TEMP "MicrosoftEdgeWebview2Setup.exe"
    Invoke-WebRequest "https://go.microsoft.com/fwlink/p/?LinkId=2124703" -OutFile $bs
    Start-Process -FilePath $bs -ArgumentList "/silent","/install" -Wait
    Remove-Item -LiteralPath $bs -Force -ErrorAction SilentlyContinue
}

# 2. Download latest release + SHA-256 verification
Write-Host "==> Downloading latest release from GitHub..." -ForegroundColor Cyan
$baseUrl = "https://github.com/$repo/releases/latest/download"
Invoke-WebRequest "$baseUrl/lite-browser.exe" -OutFile $exePath
Invoke-WebRequest "$baseUrl/lite-browser.exe.sha256" -OutFile $hashPath

$expected = (Get-Content $hashPath).Split(" ")[0].Trim()
$actual = (Get-FileHash $exePath -Algorithm SHA256).Hash
Remove-Item -LiteralPath $hashPath -Force -ErrorAction SilentlyContinue
if ($expected -ne $actual) {
    Remove-Item -LiteralPath $exePath -Force -ErrorAction SilentlyContinue
    throw "SHA-256 mismatch! Installation aborted."
}
Write-Host "==> SHA-256 verified OK" -ForegroundColor Green

# 3. Create Start Menu & Desktop shortcuts
$wsh = New-Object -ComObject WScript.Shell
foreach ($lnkDir in @(
    [Environment]::GetFolderPath("Desktop"),
    (Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs")
)) {
    $lnk = $wsh.CreateShortcut((Join-Path $lnkDir "Lite Browser.lnk"))
    $lnk.TargetPath = $exePath
    $lnk.WorkingDirectory = $installDir
    $lnk.Description = "Lite Browser"
    $lnk.Save()
}

Write-Host "==> Installed successfully to $exePath" -ForegroundColor Green
Start-Process $exePath

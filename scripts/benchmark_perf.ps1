# Reproducible real-world startup & idle CPU/RAM benchmark for SiftTab (Windows)
# Usage: .\scripts\benchmark_perf.ps1 [-IdleSeconds 10]
param(
    [int]$IdleSeconds = 10
)

$ErrorActionPreference = "Stop"
$exe = Join-Path $PSScriptRoot "..\target\release\sifttab.exe"
if (-not (Test-Path $exe)) {
    Write-Error "Release binary not found at $exe. Run: cargo build --release --locked"
    exit 1
}

$sw = [System.Diagnostics.Stopwatch]::StartNew()
$proc = Start-Process -FilePath $exe -PassThru
$proc.WaitForInputIdle(15000) | Out-Null
$coldStartMs = $sw.ElapsedMilliseconds

Start-Sleep -Seconds 3
$allStart = Get-Process -Name "sifttab", "msedgewebview2" -ErrorAction SilentlyContinue
$cpuStart = ($allStart | Measure-Object -Property CPU -Sum).Sum

Start-Sleep -Seconds $IdleSeconds
$allEnd = Get-Process -Name "sifttab", "msedgewebview2" -ErrorAction SilentlyContinue
$cpuEnd = ($allEnd | Measure-Object -Property CPU -Sum).Sum

$pwsMb = 0.0
foreach ($p in (Get-Process -Name "sifttab" -ErrorAction SilentlyContinue)) {
    $pwsMb += $p.WorkingSet64 / 1MB
}

$cpuDelta = [math]::Round(($cpuEnd - $cpuStart), 3)
$csvPath = Join-Path $PSScriptRoot "..\perf_results.csv"
if (-not (Test-Path $csvPath)) {
    "timestamp,cold_start_ms,idle_seconds,cpu_delta_s,main_ws_mb" | Set-Content -Path $csvPath
}
$row = "{0},{1},{2},{3},{4}" -f (Get-Date -Format "o"), $coldStartMs, $IdleSeconds, $cpuDelta, [math]::Round($pwsMb, 1)
Add-Content -Path $csvPath -Value $row

Write-Host "Cold start: $coldStartMs ms"
Write-Host "Idle CPU delta ($IdleSeconds s): $cpuDelta s"
Write-Host "Main WS: $([math]::Round($pwsMb, 1)) MB"
Write-Host "Appended to: $csvPath"

Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue

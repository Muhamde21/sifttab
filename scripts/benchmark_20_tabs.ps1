param(
    [int]$DurationSeconds = 45,
    [string]$ExePath = "$PSScriptRoot\..\target\release\lite-browser.exe"
)

if (-not (Test-Path $ExePath)) {
    Write-Error "Executable not found at $ExePath. Run 'cargo build --release' first."
    exit 1
}

Stop-Process -Name "lite-browser" -Force -ErrorAction SilentlyContinue
$csv = "$env:LOCALAPPDATA\LiteBrowser\memory_log.csv"
$sess = "$env:LOCALAPPDATA\LiteBrowser\session.json"
if (Test-Path $csv) { Remove-Item $csv -Force }
if (Test-Path $sess) { Remove-Item $sess -Force }

$proc = Start-Process $ExePath -ArgumentList "--demo-20-tabs" -PassThru
Start-Sleep -Seconds $DurationSeconds
$alive = -not $proc.HasExited
Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue

Write-Output "Alive=$alive"
if (Test-Path $csv) {
    $rows = Import-Csv $csv
    $last = $rows | Select-Object -Last 1
    $peakPws = ($rows | ForEach-Object { [double]$_.total_private_ws_mb } | Measure-Object -Maximum).Maximum
    Write-Output "Peak Private WS: $peakPws MB"
    Write-Output "Final Private WS: $($last.total_private_ws_mb) MB | Private Bytes: $($last.total_private_bytes_mb) MB | Working Set: $($last.total_ws_mb) MB"
}

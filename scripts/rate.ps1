# Runs a release build without vsync and captures a late frame, whose corner shows the smoothed rate.
param([Parameter(Mandatory)][string]$Demo, [string]$Variant)
$ErrorActionPreference = 'Stop'
$words = @("$Variant".Split(' ').Where({ $_ }))
$out = Join-Path (Split-Path $PSScriptRoot) "target/shots/$(@($Demo) + $words + 'rate' -join '-')"
New-Item -ItemType Directory -Force $out | Out-Null
'(setup: (), events: [(1500, ScreenshotAndExit)])' | Set-Content "$out/capture.ron"
$env:CI_TESTING_CONFIG = "$out/capture.ron"
Push-Location $out
try { cargo run --locked --release --package $Demo -- @words uncapped } finally { Pop-Location }
"Frame rate is in the top left of $out\screenshot-1500.png"

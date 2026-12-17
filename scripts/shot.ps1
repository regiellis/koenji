# Runs one demo at a fixed time step, captures a frame, and fails on anything the renderer logged
# as an error. wgpu and shader failures are logged without changing the exit code, so the exit code
# alone proves nothing.
param(
    [Parameter(Mandatory)][string]$Demo,
    [Parameter(Mandatory)][int]$Frame,
    # Words passed to the demo, and captured to a folder of its own.
    [string]$Variant
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

$root = Split-Path $PSScriptRoot
$words = @("$Variant".Split(' ').Where({ $_ }))
$out = Join-Path $root "target/shots/$(@($Demo) + $words -join '-')"
New-Item -ItemType Directory -Force $out | Out-Null

$png = Join-Path $out "screenshot-$Frame.png"
$log = Join-Path $out 'run.log'
Remove-Item $png, $log -ErrorAction Ignore

$config = Join-Path $out 'capture.ron'
"(setup: (fixed_frame_time: Some(0.016666668)), events: [($Frame, ScreenshotAndExit)])" |
    Set-Content $config
$env:CI_TESTING_CONFIG = $config
$env:NO_COLOR = '1'

# Bevy writes the screenshot to the working directory.
Push-Location $out
try {
    cargo run --locked --package $Demo -- @words *>&1 | ForEach-Object { "$_" } | Tee-Object $log
    $code = $LASTEXITCODE
} finally {
    Pop-Location
}

if ($code -ne 0) { throw "$Demo exited with code $code. Log: $log" }
# The Vulkan loader reports broken third-party overlay layers as errors. Those two lines describe the
# machine, not the demo; validation errors share their log target, so match the text and not the target.
# A WESL import that does not resolve is only a warning, and the pipeline using it never draws.
$problems = Select-String -Path $log -CaseSensitive -Pattern '\bERROR\b', 'Plugin not loaded', 'unresolved import' |
    Where-Object Line -NotMatch 'GENERAL \[Loader Message|objects: \(type: INSTANCE,'
if ($problems) { throw "$Demo logged render problems:`n$($problems.Line -join "`n")" }
if (-not (Test-Path $png)) { throw "$Demo exited without writing $png" }
"Captured $png"

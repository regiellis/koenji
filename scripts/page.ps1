# Makes the pictures and clips listed in the page's media.json in the adjacent media/ folder.
# Each run starts the demo in a release build at a fixed time step and takes
# every frame it names; a clip is every second frame of a stretch at 60 steps a second. Then ffmpeg
# shrinks, crops and encodes. -Reuse encodes again from the frames of the last capture.
param(
    [Parameter(Mandatory)][string]$Demo,
    # Only the runs with these names.
    [string[]]$Only,
    [switch]$Reuse
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

$root = Split-Path $PSScriptRoot
$page = & "$PSScriptRoot/demo-path.ps1" $Demo pages
$media = Join-Path $page 'media'
$film = Join-Path $root "target/page-film/$Demo"
$list = Get-Content (Join-Path $page 'media.json') -Raw | ConvertFrom-Json -AsHashtable
New-Item -ItemType Directory -Force $media, $film | Out-Null

function Invoke-Ffmpeg { ffmpeg -hide_banner -loglevel error -y @args; if ($LASTEXITCODE -ne 0) { throw "ffmpeg failed: $args" } }

# Where each still's full frame lands, for the crops.
$frames = @{}

foreach ($run in $list.runs) {
    $dir = Join-Path $film $run.name
    $stills = if ($run.stills) { $run.stills } else { @{} }
    foreach ($name in $stills.Keys) { $frames[$name] = Join-Path $dir "screenshot-$name.png" }
    if ($Only -and $run.name -notin $Only) { continue }

    if (-not $Reuse) {
        if (Test-Path $dir) { Remove-Item -Recurse -Force $dir }
        New-Item -ItemType Directory $dir | Out-Null
        $events = @(foreach ($name in $stills.Keys) { , @([int]$stills[$name], "NamedScreenshot(`"$name`")") })
        if ($run.clip) {
            $events += @(foreach ($i in 0..([int]($run.clip.seconds * 30) - 1)) {
                , @(([int]$run.clip.start + 2 * $i), ('NamedScreenshot("{0:d4}")' -f $i))
            })
        }
        $last = ($events | ForEach-Object { $_[0] } | Measure-Object -Maximum).Maximum
        # Screenshots are written by other threads, so leave time for the last ones.
        $ron = @($events | ForEach-Object { "($($_[0]), $($_[1]))" }) + "($($last + 60), AppExit)"
        $config = Join-Path $dir 'film.ron'
        "(setup: (fixed_frame_time: Some(0.016666668)), events: [$($ron -join ', ')])" | Set-Content $config
        $env:CI_TESTING_CONFIG = $config
        $env:NO_COLOR = '1'
        $log = Join-Path $dir 'run.log'
        "filming $($run.name)"
        Push-Location $dir
        try {
            cargo run --locked --release --package $Demo -- @($run.words) *>&1 | ForEach-Object { "$_" } | Set-Content $log
            $code = $LASTEXITCODE
        } finally {
            Pop-Location
            Remove-Item Env:CI_TESTING_CONFIG
        }
        if ($code -ne 0) { throw "$($run.name) exited with code $code. Log: $log" }
        # As in shot.ps1: the exit code alone proves nothing.
        $problems = Select-String -Path $log -CaseSensitive -Pattern '\bERROR\b', 'Plugin not loaded', 'unresolved import' |
            Where-Object Line -NotMatch 'GENERAL \[Loader Message|objects: \(type: INSTANCE,'
        if ($problems) { throw "$($run.name) logged render problems:`n$($problems.Line -join "`n")" }
    }

    foreach ($name in $stills.Keys) {
        foreach ($width in 1200, 2400) {
            Invoke-Ffmpeg -i $frames[$name] -vf "scale=${width}:-2:flags=lanczos" -quality 84 (Join-Path $media "$name-$width.webp")
        }
    }
    if ($run.clip) {
        $out = Join-Path $media $run.clip.name
        Invoke-Ffmpeg -framerate 30 -i (Join-Path $dir 'screenshot-%04d.png') -vf 'scale=1600:900:flags=lanczos,setsar=1,format=yuv420p' `
            '-c:v' libx264 -preset slow -crf 22 -movflags +faststart "$out.mp4"
        Invoke-Ffmpeg -ss $run.clip.poster -i "$out.mp4" '-frames:v' 1 -quality 84 "$out.webp"
        # Frames of the clip kept as pictures, numbered from its start at 30 a second.
        foreach ($name in ($run.clip.frames ?? @{}).Keys) {
            $frames[$name] = Join-Path $dir ('screenshot-{0:d4}.png' -f [int]$run.clip.frames[$name])
            Invoke-Ffmpeg -i $frames[$name] -vf 'scale=1200:-2:flags=lanczos' -quality 84 (Join-Path $media "$name-1200.webp")
        }
    }
}

# Captures of the original, taken in Chrome by the page's original.mjs.
foreach ($name in ($list.originals ?? @{}).Keys) {
    $frames[$name] = Join-Path $root $list.originals[$name]
    if (-not (Test-Path $frames[$name])) { throw "$name is missing: run node `"$page/original.mjs`"" }
    foreach ($width in 1200, 2400) {
        Invoke-Ffmpeg -i $frames[$name] -vf "scale=${width}:-2:flags=lanczos" -quality 84 (Join-Path $media "$name-$width.webp")
    }
}

# Details: a box out of a full frame, as fractions of it, shown at up to its own width in pixels.
foreach ($crop in ($list.crops ?? @())) {
    $x, $y, $w, $h = $crop.box
    $from = $frames[$crop.from]
    if (-not $from -or -not (Test-Path $from)) { throw "$($crop.name): no frame for $($crop.from)" }
    $width = $crop.width ?? 1200
    Invoke-Ffmpeg -i $from -vf "crop=iw*${w}:ih*${h}:iw*${x}:ih*${y},scale='min($width,iw)':-2:flags=lanczos" -quality 86 `
        (Join-Path $media "$($crop.name).webp")
}

# The download, linked rather than copied: it is most of a gigabyte. `just package` makes it.
$zip = Join-Path $root "site/media/$Demo-windows.zip"
$link = Join-Path $media "$Demo-windows.zip"
if ((Test-Path $zip) -and -not (Test-Path $link)) { New-Item -ItemType HardLink -Path $link -Target $zip | Out-Null }
"Media in $media"

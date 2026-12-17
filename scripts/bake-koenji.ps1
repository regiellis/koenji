# Runs tokyo-platform's own building code in Chrome and saves its station as station.glb, with our
# train.glb and trees.glb, and the station in 2126 as ruins.glb, fittings.glb and wild.glb, in
# assets/koenji/scans, which git ignores. Then bakes the floor and the grime. Needs Node, Chrome and Python. Safe to run again.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$original = Join-Path $root 'target/reference/tokyo-platform'
# Pinned: a later commit may build something else, or nothing this can read.
$commit = '7108fac20b84eff79ce883fa3d9161f4b738f5e5'

if (-not (Test-Path $original)) {
    git init --quiet $original
    git -C $original remote add origin https://github.com/norio/tokyo-platform
}
if ((git -C $original rev-parse --verify --quiet HEAD) -ne $commit) {
    git -C $original fetch --quiet --depth 1 origin $commit
    git -C $original checkout --quiet $commit
    if ($LASTEXITCODE -ne 0) { throw 'could not check out tokyo-platform' }
}
Copy-Item "$root/demos/koenji/art/*" "$original/scripts/" -Include '*.html', '*.ts', '*.mjs'
# Our train borrows the underframe and the lettering of theirs, which that file keeps to itself.
[Console]::OutputEncoding = [Text.UTF8Encoding]::new()
$train = (git -C $original show HEAD:src/train.ts) -join "`n"
Set-Content "$original/src/train.ts" "$train`nexport { chassis, count, screens }`n" -NoNewline

Push-Location $original
try {
    if (-not (Test-Path 'node_modules')) {
        npm ci --ignore-scripts --no-fund --no-audit
        if ($LASTEXITCODE -ne 0) { throw 'npm ci failed' }
    }
    New-Item -ItemType Directory -Force "$root/assets/koenji/scans" | Out-Null
    node scripts/export.mjs "$root/assets/koenji/scans"
    if ($LASTEXITCODE -ne 0) { throw 'the export failed' }
    # In a page of its own: Chrome cannot hold both.
    node scripts/export.mjs "$root/assets/koenji/scans" ruins
    if ($LASTEXITCODE -ne 0) { throw 'the export of the ruins failed' }
} finally {
    Pop-Location
}

$venv = Join-Path $root 'target/venv-koenji'
if (-not (Test-Path $venv)) {
    python -m venv $venv
    & "$venv/Scripts/python.exe" -m pip install --quiet numpy pillow
    if ($LASTEXITCODE -ne 0) { throw 'pip install failed' }
}
$texconv = Join-Path $root 'target/tools/texconv.exe'
if (-not (Test-Path $texconv)) {
    New-Item -ItemType Directory -Force (Split-Path $texconv) | Out-Null
    Invoke-WebRequest 'https://github.com/microsoft/DirectXTex/releases/download/may2026/texconv.exe' -OutFile $texconv
}
& "$venv/Scripts/python.exe" "$root/demos/koenji/art/bake_surfaces.py"
if ($LASTEXITCODE -ne 0) { throw 'baking the surfaces failed' }
Get-Item "$root/assets/koenji/scans/*.glb" | ForEach-Object { "{0}: {1:n0} MB" -f $_.Name, ($_.Length / 1MB) }

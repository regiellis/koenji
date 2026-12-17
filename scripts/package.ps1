# Builds a demo into a zip that runs on another Windows machine: the exe, its assets, the DLSS
# runtime and the notices that have to travel with them. Output: site/media/<demo>-windows.zip.
param([Parameter(Mandatory)][string]$Demo)
$ErrorActionPreference = 'Stop'

$root = Split-Path $PSScriptRoot
$folder = Join-Path $root "target/package/$Demo"
$zip = Join-Path $root "site/media/$Demo-windows.zip"
if (Test-Path $folder) { Remove-Item -Recurse -Force $folder }
New-Item -ItemType Directory -Force $folder, (Split-Path $zip) | Out-Null

# Panic messages hold the paths of the machine that built them. Shorten them to names that say
# nothing about it. Other flags mean other artifacts, hence a target folder of its own.
$env:RUSTFLAGS = "--remap-path-prefix=$root=demos --remap-path-prefix=$HOME=home"
$env:CARGO_TARGET_DIR = Join-Path $root 'target/package-build'
Push-Location $root
try {
    cargo build --locked --release --package $Demo
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
} finally {
    Pop-Location
    Remove-Item Env:RUSTFLAGS
}

Copy-Item "$env:CARGO_TARGET_DIR/release/$Demo.exe" $folder
# The runtime sits beside the exe, where NGX looks first.
Copy-Item "$root/.sdk/dlss/lib/Windows_x86_64/rel/nvngx_dlss.dll", "$root/.sdk/dlss/lib/Windows_x86_64/rel/nvngx_dlssd.dll" $folder
New-Item -ItemType Directory "$folder/licences" | Out-Null
$assets = & "$PSScriptRoot/demo-path.ps1" $Demo assets
# Crate-local assets go directly beside the executable. Shared assets keep their demo prefix.
$assetDestination = "$folder/assets"
if ((Split-Path $assets -Leaf) -eq $Demo) {
    New-Item -ItemType Directory $assetDestination | Out-Null
    $assetDestination = "$assetDestination/$Demo"
}
Copy-Item -Recurse -LiteralPath $assets -Destination $assetDestination
Copy-Item "$root/.sdk/dlss/LICENSE.txt" "$folder/licences/NVIDIA-DLSS.txt"
Copy-Item "$assets/SOURCE.md" "$folder/licences/assets.md"

# A demo's own launchers and readme.
Copy-Item "$root/demos/$Demo/package/*" $folder

if (Test-Path $zip) { Remove-Item $zip }
# Not Compress-Archive: it holds the whole zip in memory and fails on the Earth's maps.
& "$env:SystemRoot/System32/tar.exe" -a -c -f $zip -C (Split-Path $folder) $Demo
if ($LASTEXITCODE -ne 0) { throw "tar could not write $zip" }
"{0}: {1:n0} MB" -f $zip, ((Get-Item $zip).Length / 1MB)

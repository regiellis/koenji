set windows-shell := ["pwsh", "-NoLogo", "-NoProfile", "-Command"]

# List the recipes
default:
    @just --list --unsorted

# Fetch the DLSS SDK and Vulkan headers into .sdk/ (once per clone; installs nothing)
setup:
    ./scripts/setup-sdk.ps1

# Download the scanned assets a demo lists in demos/<demo>/assets/polyhaven.json
assets demo:
    ./scripts/fetch-assets.ps1 -Demo {{demo}}

# Export the Kōenji station model from its original (needs Node and Chrome)
bake-koenji:
    ./demos/koenji/scripts/bake-koenji.ps1

# List the demos
demos:
    @(Get-ChildItem demos -Directory).Name

# Launch a demo (dev build); anything after the name goes to the demo
run demo *args:
    cargo run --locked --package {{demo}} -- {{args}}

# Launch a demo fully optimised, for judging frame rate
play demo *args:
    cargo run --locked --release --package {{demo}} -- {{args}}

# Measure a demo's frame rate: release build, no vsync, read it off the captured frame
rate demo variant="":
    ./scripts/rate.ps1 -Demo {{demo}} -Variant "{{variant}}"

# Capture one frame to target/shots/<demo>/ and fail on render errors
shot demo frame="240" variant="":
    ./scripts/shot.ps1 -Demo {{demo}} -Frame {{frame}} -Variant "{{variant}}"

# Capture every demo, and the looks that run different code
shots:
    foreach ($d in (Get-ChildItem demos -Directory).Name) { ./scripts/shot.ps1 -Demo $d -Frame 240; if (-not $?) { exit 1 } }
    foreach ($variant in 'hole', '2126', 'crossing') { ./scripts/shot.ps1 -Demo koenji -Frame 240 -Variant $variant; if (-not $?) { exit 1 } }

# Run unit tests, optionally only those whose name contains the filter
test filter="":
    cargo test --locked --workspace {{filter}}

# Format the code
fmt:
    cargo fmt --all

# Check formatting
fmt-check:
    cargo fmt --all --check

# Lint with warnings as errors
lint:
    cargo clippy --locked --workspace --all-targets -- -D warnings

# Everything that must pass before a commit
verify: fmt-check lint test shots

# Make a demo's page media from demos/<demo>/pages/media.json; name runs to take only those
page demo *runs:
    ./scripts/page.ps1 -Demo {{demo}} {{ if runs != "" { "-Only " + replace(runs, " ", ",") } else { "" } }}

# Encode a demo's page media again from the last capture
page-encode demo:
    ./scripts/page.ps1 -Demo {{demo}} -Reuse

# Open a demo's page from disk, as a visitor would after downloading the folder
page-open demo:
    Start-Process (Resolve-Path demos/{{demo}}/pages/index.html)

# Zip a demo for download into site/media/
package demo:
    ./scripts/package.ps1 -Demo {{demo}}

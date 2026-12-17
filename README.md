# Kōenji Station

Walk through an evening in Tokyo in 2026, then cross into the flooded station a century later. This Bevy demo adapts [norio’s tokyo-platform](https://github.com/norio/tokyo-platform) and explores how light, weather and movement change a familiar place.

## Open the showcase

After cloning or extracting the repository, open [pages/koenji/index.html](pages/koenji/index.html) in a browser. The pictures, films, fonts and scripts are included. Drag the divider to compare the two years, then open **Code** to try the glass calculator and follow the shader examples.

## Preview on GitHub

Open **Actions → Kōenji Pages → Run workflow** on the main branch. Leave **Publish the showcase publicly on GitHub Pages** unchecked. Download the **koenji-preview** artifact from the completed run, extract it and open `index.html`. The preview stays available to repository readers for seven days.

The workflow runs only when started manually. Pushes never publish the site. For a future public launch, first enable GitHub Pages with **GitHub Actions** as the source on a plan that supports Pages for private repositories. Then run the workflow on `main` with the publish option checked. Visitors will see the showcase and its shader excerpts. The demo source and Windows archive stay out of the site export.

## Run the demo

The native demo targets Windows with an NVIDIA RTX GPU and Vulkan. Install Rust 1.97.1 or later with the MSVC build tools, Git, PowerShell 7, just, Node.js with npm, Python 3 and Chrome. For Edge, set `$env:KOENJI_BROWSER = 'msedge'` before baking.

Run these commands from the repository root. The first three steps download the SDKs and scans, then build the station models and textures locally. See [the SDK script](scripts/setup-sdk.ps1) for the NVIDIA licence notice.

```powershell
just setup
just assets koenji
just bake-koenji
just play koenji
```

Click to walk, use WASD to move and press T to switch years. Press H to trigger the black hole. To compare moving and fixed shadows, run `just play koenji 2126`, then `just play koenji 2126 still-shade`. Watch the light on the paving beside the vending machines.

## Follow an effect through the code

| Look for | Start here |
| --- | --- |
| Leaves and moving shadows | [Wind waves](assets/koenji/wind.wesl) and [shadow groups](demos/koenji/src/leaves.rs) |
| Sunbeams and drifting dust | [Light scattering](assets/koenji/air.wesl) and [particles](assets/koenji/embers.wesl) |
| Where a drop meets the water | [Shared clock](assets/koenji/drips.wesl) and [ripples](assets/koenji/water.wesl) |
| Glass at a grazing angle | [Material settings](demos/koenji/src/glass.rs) and [reflection shader](assets/koenji/glass.wesl) |
| The transition between years | [Scene switching](demos/koenji/src/era.rs) and [transition shader](assets/koenji/film.wesl) |

## Tests and packaging

Run `just test` for unit tests. Use `just shot koenji 240 2126` to capture a frame and check the renderer log. Use `just package koenji` to build the Windows ZIP in `site/media/`.

To recapture the showcase after baking, install FFmpeg and run `node pages/koenji/original.mjs` with Chrome available, then `just page koenji`. Use `pwsh ./scripts/export-koenji.ps1` to create a static copy in `target/koenji-pages.zip`. The optional `-WindowsUrl` argument enables the download button when you have a release URL.

See [asset sources](assets/koenji/SOURCE.md), [the original MIT licence](demos/koenji/package/LICENSE-tokyo-platform.txt), [Three.js](pages/koenji/three-LICENSE.txt), [font licences](pages/koenji/fonts) and [the DLSS dependency patch](vendor/dlss_wgpu/PATCHES.md).

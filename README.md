# Kōenji Station · 高円寺

[**Windows demo**](https://github.com/regiellis/koenji/releases/latest/download/koenji-windows.zip) · [**Offline showcase**](https://github.com/regiellis/koenji/releases/latest/download/koenji-pages.zip) · [**Explore the shaders**](#follow-the-light) · [**Build from source**](#build-from-source)

[![A black hole bends the evening sky above the platform and overhead wires at Kōenji](pages/koenji/media/hole-2026-1200.webp)](pages/koenji/media/event.mp4?raw=1)

*Tokyo, 2026. The first train passes. The platform lights go out one by one.* [Watch the blackout · 16 s, MP4](pages/koenji/media/event.mp4?raw=1)

## One platform, a century apart

Stand under the station sign and press **T**. The barriers fall away, water rises over the rails and trees reach through the roof. Click either frame to inspect the same view at full resolution.

| Evening · 2026 | Summer · 2126 |
| :---: | :---: |
| [![Sunlight on the platform gates and vending machines](pages/koenji/media/start-2026-1200.webp)](pages/koenji/media/start-2026-2400.webp) | [![A tree arches over the flooded tracks beside the same station sign](pages/koenji/media/start-2126-1200.webp)](pages/koenji/media/start-2126-2400.webp) |

This walkable Bevy scene adapts [norio’s tokyo-platform](https://github.com/norio/tokyo-platform). The showcase pairs the original Three.js views with their Bevy counterparts so you can compare the lighting, materials and silhouettes from the same camera.

**Play on Windows** · Extract the [Windows ZIP](https://github.com/regiellis/koenji/releases/latest/download/koenji-windows.zip) and open `2026.cmd` or `2126.cmd`. You’ll need Vulkan and an NVIDIA RTX GPU. Click inside the window to start.

| Move | Look | Change year | Black hole | Settings | Restart |
| :---: | :---: | :---: | :---: | :---: | :---: |
| WASD | Mouse | T | H | Tab | R |

**Explore in a browser** · Extract the [offline showcase](https://github.com/regiellis/koenji/releases/latest/download/koenji-pages.zip) and open `index.html`. If you cloned the repository, open [pages/koenji/index.html](pages/koenji/index.html) instead. Drag the divider to compare scenes, then open **Code** to try the glass calculator.

## Follow the light

[![Sunlight catches drifting dust and reflects in puddles beneath the broken roof](pages/koenji/media/air-shafts.webp)](pages/koenji/media/summer.mp4?raw=1)

*Watch the paving beside the vending machines as the leaves move overhead.* [Summer in 2126 · 6 s, MP4](pages/koenji/media/summer.mp4?raw=1)

Start with a single speck of dust in [the particle shader](assets/koenji/embers.wesl). It traces a ray towards the sun. A beam or a branch in the way cuts the speck’s brightness to 11%. Try changing `0.11` to `1.0` and see how much harder it becomes to spot the gaps in the roof.

| Look for | Start here |
| --- | --- |
| Leaves and moving shadows | [Wind waves](assets/koenji/wind.wesl) and [shadow groups](demos/koenji/src/leaves.rs) |
| Sunbeams and drifting dust | [Light scattering](assets/koenji/air.wesl) and [particles](assets/koenji/embers.wesl) |
| Where a drop meets the water | [Shared clock](assets/koenji/drips.wesl) and [ripples](assets/koenji/water.wesl) |
| Glass at a grazing angle | [Material settings](demos/koenji/src/glass.rs) and [reflection shader](assets/koenji/glass.wesl) |
| The transition between years | [Scene switching](demos/koenji/src/era.rs) and [transition shader](assets/koenji/film.wesl) |

## Build from source

The native demo targets Windows with an NVIDIA RTX GPU and Vulkan. Install Rust 1.97.1 or later with the MSVC build tools, Git, PowerShell 7, just, Node.js with npm, Python 3 and Chrome. For Edge, set `$env:KOENJI_BROWSER = 'msedge'` before baking.

Run these commands from the repository root. The first three steps download the SDKs and scans, then build the station models and textures locally. See [the SDK script](scripts/setup-sdk.ps1) for the NVIDIA licence notice.

```powershell
just setup
just assets koenji
just bake-koenji
just play koenji
```

To isolate the cost of moving shadows, compare `just play koenji 2126` with `just play koenji 2126 still-shade`. The second run keeps the leaves moving and freezes their shadows.

## Tests and packaging

Run `just test` for unit tests. Use `just shot koenji 240 2126` to capture a frame and check the renderer log. Use `just package koenji` to build the Windows ZIP in `site/media/`.

To recapture the showcase after baking, install FFmpeg and run `node pages/koenji/original.mjs` with Chrome available, then `just page koenji`. Use `pwsh ./scripts/export-koenji.ps1` to create a static copy in `target/koenji-pages.zip`. The optional `-WindowsUrl` argument enables the download button when you have a release URL.

<details>
<summary>Private previews and GitHub Pages</summary>

Open **Actions → Kōenji Pages → Run workflow** on the main branch. Leave **Publish the showcase publicly on GitHub Pages** unchecked. Download the **koenji-preview** artifact from the completed run, extract it and open `index.html`. The preview stays available to repository readers for seven days.

The workflow runs only when started manually. Pushes never publish the site. For a future public launch, first enable GitHub Pages with **GitHub Actions** as the source on a plan that supports Pages for private repositories. Then run the workflow on `main` with the publish option checked. Visitors will see the showcase and its shader excerpts. The demo source and Windows archive stay out of the site export.

</details>

## Credits and licences

See [asset sources](assets/koenji/SOURCE.md), [the original MIT licence](demos/koenji/package/LICENSE-tokyo-platform.txt), [Three.js](pages/koenji/three-LICENSE.txt), [font licences](pages/koenji/fonts) and [the DLSS dependency patch](vendor/dlss_wgpu/PATCHES.md).

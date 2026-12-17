# Kōenji Station · 高円寺

A personal rendering experiment by [Regi Ellis](https://regiellis.com/) · [Playlogic](https://playlogic.io/)

[**Live showcase**](https://regiellis.github.io/koenji/) · [**Windows demo**](https://github.com/regiellis/koenji/releases/latest/download/koenji-windows.zip) · [**Offline showcase**](https://github.com/regiellis/koenji/releases/latest/download/koenji-pages.zip) · [**Explore the shaders**](#follow-the-light) · [**Build from source**](#build-from-source)

[![A black hole bends the evening sky above the platform and overhead wires at Kōenji](demos/koenji/pages/media/hole-2026-1200.webp)](demos/koenji/pages/media/event.mp4?raw=1)

*Tokyo, 2026. The first train brakes. The platform lights go out one by one.* [Watch the blackout · 20 s, MP4](demos/koenji/pages/media/event.mp4?raw=1)

## One platform, a century apart

Stand under the station sign and press **T**. The barriers fall away, water rises over the rails and trees reach through the roof. Click either frame to inspect the same view at full resolution.

| Evening · 2026 | Summer · 2126 |
| :---: | :---: |
| [![Sunlight on the platform gates and vending machines](demos/koenji/pages/media/start-2026-1200.webp)](demos/koenji/pages/media/start-2026-2400.webp) | [![A tree arches over the flooded tracks beside the same station sign](demos/koenji/pages/media/start-2126-1200.webp)](demos/koenji/pages/media/start-2126-2400.webp) |

I’m playing with Bevy to learn how to render scenes in real time. I adapted [norio’s tokyo-platform](https://github.com/norio/tokyo-platform) so I could try things like tracing sunlight through the broken roof and watching the shadows shift as the leaves move.

The matching views show what changed in my version. I’m not trying to rank Bevy and Three.js. I want to run more rendering experiments in Bevy, then use what I learn to build something of my own.

**Play on Windows** · Extract the [Windows ZIP](https://github.com/regiellis/koenji/releases/latest/download/koenji-windows.zip) and open `2026.cmd` or `2126.cmd`. You’ll need Vulkan and an NVIDIA RTX GPU. Click inside the window to start.

| Move | Look | Change year | Black hole | Settings | Restart |
| :---: | :---: | :---: | :---: | :---: | :---: |
| WASD | Mouse | T | H | Tab | R |

**Explore in a browser** · Extract the [offline showcase](https://github.com/regiellis/koenji/releases/latest/download/koenji-pages.zip) and open `index.html`. If you cloned the repository, open [pages/index.html](demos/koenji/pages/index.html) instead. Drag the divider to compare scenes, then open **Code** to try the glass calculator.

## Follow the light

[![Sunlight catches drifting dust and reflects in puddles beneath the broken roof](demos/koenji/pages/media/air-shafts.webp)](demos/koenji/pages/media/summer.mp4?raw=1)

*Watch the paving beside the vending machines as the leaves move overhead.* [Summer in 2126 · 6 s, MP4](demos/koenji/pages/media/summer.mp4?raw=1)

Start with a single speck of dust in [the particle shader](demos/koenji/assets/embers.wesl). It traces a ray towards the sun. A beam or a branch in the way cuts the speck’s brightness to 11%. Try changing `0.11` to `1.0` and see how much harder it becomes to spot the gaps in the roof.

| Look for | Start here |
| --- | --- |
| Leaves and moving shadows | [Wind waves](demos/koenji/assets/wind.wesl) and [shadow groups](demos/koenji/src/leaves.rs) |
| Sunbeams and drifting dust | [Light scattering](demos/koenji/assets/air.wesl) and [particles](demos/koenji/assets/embers.wesl) |
| Where a drop meets the water | [Shared clock](demos/koenji/assets/drips.wesl) and [ripples](demos/koenji/assets/water.wesl) |
| Glass at a grazing angle | [Material settings](demos/koenji/src/glass.rs) and [reflection shader](demos/koenji/assets/glass.wesl) |
| The train, paper and black hole | [Timing](demos/koenji/src/hole.rs), [debris](demos/koenji/src/debris.rs) and [shockwaves](demos/koenji/assets/shock.wesl) |
| The transition between years | [Scene switching](demos/koenji/src/era.rs) and [transition shader](demos/koenji/assets/film.wesl) |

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

Run `cargo test --locked -p koenji` for unit tests. Use `just shot koenji 240 2126` to capture a frame and check the renderer log. Use `just package koenji` to build the Windows ZIP in `site/media/`.

To recapture the showcase after baking, install FFmpeg and run `node demos/koenji/pages/original.mjs` with Chrome available, then `just page koenji`. Use `pwsh ./demos/koenji/scripts/export-koenji.ps1` to create a static copy in `target/koenji-pages.zip`. The optional `-WindowsUrl` argument enables the download button when you have a release URL.

<details>
<summary>Previews and GitHub Pages</summary>

Open **Actions → Kōenji Pages → Run workflow** on the main branch. Leave **Publish the showcase publicly on GitHub Pages** unchecked. Download the **koenji-preview** artifact from the completed run, extract it and open `index.html`. Anyone signed in to GitHub can download the preview for seven days from a public repository.

Check **Link to the latest Windows release** only once visitors can access the Windows download. The workflow runs only when started manually. Pushes never publish the site. To publish, enable GitHub Pages with **GitHub Actions** as the source in the repository settings. Then run the workflow on `main` with the publish option checked. Visitors will see the showcase and its shader excerpts. The demo source and Windows archive stay out of the site export.

</details>

## Credits and licences

See [asset sources](demos/koenji/assets/SOURCE.md), [the original MIT licence](demos/koenji/package/LICENSE-tokyo-platform.txt), [Three.js](demos/koenji/pages/three-LICENSE.txt), [font licences](demos/koenji/pages/fonts) and [the DLSS dependency patch](vendor/dlss_wgpu/PATCHES.md).

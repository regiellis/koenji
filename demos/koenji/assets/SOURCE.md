# Sources

The idea, the layout and the model of the station and the town come from norio's
[`tokyo-platform`](https://github.com/norio/tokyo-platform), at commit
`7108fac20b84eff79ce883fa3d9161f4b738f5e5`. `just bake-koenji` fetches that commit, runs its own
model builders and writes `scans/station.glb`, which git ignores. On the way out it rounds the
edges of painted parts near the walk. The station in 2126 comes the same way, from the original's
own ruin and growth code (`roofDecay`, `afterStation`, `afterRails`, `afterCity`, `overgrowth`,
`pond`, `rivergrass`), into `scans/ruins.glb`, `fittings.glb` and `wild.glb`. Where its water lies
and how it ripples follows the original's `waterline.ts` and `ripples.ts`, ported to
`demos/koenji/src/water.rs`. Its signs and posters are drawn by the same code, and two
posters carry the CC0 photographs its `CREDITS.md` lists.

The rest was made for this project, in `demos/koenji/`. The train (`art/rolling_stock.ts`) keeps the
original's underframe, pantograph, lettering and timetable. The trees (`art/trees.ts`) stand where
the original's did. The rooftop plant, street vehicles and smaller grass clumps come from `art/detail.ts`.
It converts the original wreck's panel colours into a texture and retains the attachment
points of the original loose cables. `art/bake_surfaces.py` bakes the platform floor, from a scan below, and the grime
on the paint. The lighting, the shaders and the walk are ours too. The black
hole is the original's idea, traced here along the paths light takes instead of drawn. So are the
embers and the tickets it lifts and the bend of its shockwave; the ticket itself is our own design,
drawn by `art/ticket.py` in Yu Gothic, which Windows ships. The evening paper, the receipt and the
zelkova leaves the wind also lifts (`newsprint.png`, `receipt.png`, `leaf.png`) are drawn by
`art/litter.py` the same way; the paper's name and the shop are made up. How moss creeps over 2126 (`moss.wesl`)
and how the front of a crossing burns between the years (`film.wesl`) follow the original's
`patina.ts` and `chronology.ts`; the words on screen take the sizes and colours of its `index.html`.

The face on screen is Noto Sans JP, from [noto-cjk](https://github.com/notofonts/noto-cjk)
(`Sans/SubsetOTF/JP`), under the SIL Open Font License in `fonts/OFL.txt`. `fonts/` holds the
Regular and Bold weights cut down to Latin, the punctuation and the few kanji and kana the demo
writes; a subset may be shipped under the same licence beside it.

The sounds in `sound/` were generated for this project with ElevenLabs' sound effects model on a
Creator plan, which licenses them for commercial use. Each was made from a text prompt describing
the moment (the evening, the lamp hum, the lamps failing, the jolt, the sky tearing, the hole's
drone, its collapse, the power returning, the train braking, the overgrown station in summer, the
platform, a train running past, the platform chime), then cut to its beat and converted to Ogg
Vorbis with ffmpeg. `announcement.ogg` is the chime followed by two lines from ElevenLabs' text to
speech on the same plan, with its phone filter and street reverb: 「まもなく、電車が通過します。
あぶないですから、黄色い線の内側まで、お下がりください。」 in Kumaco, a Japanese voice from its shared
library, then "A train is passing through. Please stand behind the yellow line." in its premade
Matilda.

Everything below is a Poly Haven scan, released under CC0. `polyhaven.json` lists them and
`just assets koenji` fetches them into `scans/`.

| What | Scan |
| --- | --- |
| Sky | `qwantani_sunrise_puresky` |
| Sky in 2126 | `kloofendal_48d_partly_cloudy_puresky` |
| Platform pavers and walls | `concrete_floor` |
| Scratches on painted steel | `concrete_floor_worn_001` |
| Asphalt, and the grain moss grows in | `asphalt_02` |
| Moss | `concrete_moss` |
| Leaf litter | `forest_floor` |
| Corrugated roofs | `corrugated_iron` |
| Track bed | `gravel_stones` |
| Tree bark | `japanese_zelkova_bark` |

## Licence of tokyo-platform

A download of this demo has to carry this notice.

```text
MIT License

Copyright (c) 2026 norio

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

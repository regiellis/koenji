// The train: ten-odd commuter cars with curved steel bodies, cut windows and furnished insides.
// It keeps the timetable, the lettering and the underframe of tokyo-platform's own train.
import * as T from 'three'
import { box, paint, rod, slab } from '../src/parts'
import { group, sheet } from '../src/stationArt'
import { chassis, count, screens } from '../src/train'

const steel = paint(0xb9bcba, .34, .85)
const seam = paint(0x6d7070, .5, .6)
const roofing = paint(0x8d9190, .62, .35)
const white = paint(0xe6e6e0, .28, .05)
const orange = paint(0xe2560f, .36, .02)
const rubber = paint(0x17191a, .7, 0)
const mask = paint(0x07090b, .05, 0)
const door = paint(0xc3c6c4, .3, .8)
const lining = paint(0xe4e1d6, .5, 0)
const lino = paint(0x77716a, .6, 0)
const moquette = paint(0x9c4a3c, .92, 0)
const rail = paint(0xd2d6d6, .16, .95)
const grip = paint(0xf0eee6, .45, 0)
const tube = paint(0xfff2dc, .46, .07, 2.2)
const blind = paint(0xa8a594, .85, 0)
// Glass tinted against the sun, so that looking through both sides of a car shows little. Each side of a car has its own, a shade
// apart, so that each becomes its own mesh and Bevy draws the far side first.
const panes = [0x24393b, 0x24393c].map(color => new T.MeshStandardMaterial({
  color, roughness: .05, metalness: 0, transparent: true, opacity: .72, side: T.DoubleSide,
}))

const LENGTH = 19.5, HALF = LENGTH / 2
const DOORS = [-7.5, -2.5, 2.5, 7.5], BAYS = [-5, 0, 5]
const SILL = -.1, EAVES = 2.3, CROWN = 2.83

type Bend = (across: number, up: number, out: number) => T.Vector3

// Half the width of the body at a height: fullest at the waist, and leaning in above it.
function girth(y: number) {
  return y < .8 ? 1.465 - .045 * ((.8 - y) / .9) ** 2 : 1.465 - .07 * ((y - .8) / 1.5) ** 2
}

// Lays a flat drawing on one side of the car. `across` runs to the right, seen from outside.
const flank = (side: number): Bend => (across, up, out) =>
  new T.Vector3(side * (girth(up) + out), up, -side * across)

function rounded(x: number, y: number, w: number, h: number, r: number) {
  const s = new T.Shape()
  const [l, b, t, u] = [x - w / 2, y - h / 2, x + w / 2, y + h / 2]
  s.moveTo(l + r, b)
  s.lineTo(t - r, b); s.absarc(t - r, b + r, r, -Math.PI / 2, 0, false)
  s.lineTo(t, u - r); s.absarc(t - r, u - r, r, 0, Math.PI / 2, false)
  s.lineTo(l + r, u); s.absarc(l + r, u - r, r, Math.PI / 2, Math.PI, false)
  s.lineTo(l, b + r); s.absarc(l + r, b + r, r, Math.PI, Math.PI * 1.5, false)
  return s
}

// Cuts every edge longer than `most`, counting only its height where the sheet bends only that way.
// The choice depends on the edge alone, so neighbours agree
// and no cracks open when the sheet is bent.
function refine(points: T.Vector2[], faces: number[][], most: number, upright: boolean) {
  const middles = new Map<string, number>()
  const middle = (a: number, b: number) => {
    const long = upright ? Math.abs(points[a].y - points[b].y) : points[a].distanceTo(points[b])
    if (long <= most) return -1
    const key = Math.min(a, b) + '/' + Math.max(a, b)
    if (!middles.has(key)) {
      middles.set(key, points.length)
      points.push(points[a].clone().add(points[b]).multiplyScalar(.5))
    }
    return middles.get(key)!
  }
  for (let again = true; again;) {
    again = false
    const next: number[][] = []
    for (const f of faces) {
      const m = [0, 1, 2].map(i => middle(f[i], f[(i + 1) % 3]))
      const cut = m.filter(i => i >= 0).length
      if (!cut) { next.push(f); continue }
      again = true
      if (cut === 3) {
        next.push([f[0], m[0], m[2]], [m[0], f[1], m[1]], [m[2], m[1], f[2]], [m[0], m[1], m[2]])
        continue
      }
      // Turn the triangle so that its first edge is cut and, when two are, the second is too.
      const k = cut === 1 ? m.findIndex(i => i >= 0) : (m.findIndex(i => i < 0) + 1) % 3
      const [a, b, c] = [f[k], f[(k + 1) % 3], f[(k + 2) % 3]]
      const [ab, bc] = [m[k], m[(k + 1) % 3]]
      if (cut === 1) next.push([a, ab, c], [ab, b, c])
      else next.push([ab, b, bc], [a, ab, bc], [a, bc, c])
    }
    faces = next
  }
  return faces
}

// A drawing bent into a sheet, with edges `thick` deep wherever it is cut.
function skin(parent: T.Object3D, material: T.Material, shape: T.Shape, bend: Bend,
              out = 0, thick = 0, most = 0) {
  // The sides of a car are straight along it.
  const upright = !most
  if (upright) most = .3
  const drawn = shape.extractPoints(6)
  // The triangulator drops a repeated point from the list it is given, and the count goes out.
  const clean = (line: T.Vector2[]) => line.filter((p, i) => p.distanceTo(line.at(i - 1)!) > 1e-5)
  const contour = clean(drawn.shape), holes = drawn.holes.map(clean)
  if (T.ShapeUtils.isClockWise(contour)) contour.reverse()
  for (const hole of holes) if (!T.ShapeUtils.isClockWise(hole)) hole.reverse()
  const points = [contour, ...holes].flat().map(p => p.clone())
  const faces = refine(points, T.ShapeUtils.triangulateShape(contour, holes), most, upright)
  const position: number[] = [], normal: number[] = [], index: number[] = []
  const facing = (x: number, y: number) => {
    const d = .002
    const u = bend(x + d, y, out).sub(bend(x - d, y, out))
    return u.cross(bend(x, y + d, out).sub(bend(x, y - d, out))).normalize()
  }
  for (const { x, y } of points) {
    position.push(...bend(x, y, out).toArray())
    normal.push(...facing(x, y).toArray())
  }
  for (const f of faces) index.push(...f)
  if (thick) for (const ring of [contour, ...holes]) {
    ring.forEach((p, i) => {
      const q = ring[(i + 1) % ring.length]
      const steps = Math.max(1, Math.ceil((upright ? Math.abs(p.y - q.y) : p.distanceTo(q)) / most))
      for (let k = 0; k < steps; k++) {
        const [a, b] = [k / steps, (k + 1) / steps].map(t => p.clone().lerp(q, t))
        const corners = [bend(a.x, a.y, out), bend(a.x, a.y, out - thick),
          bend(b.x, b.y, out - thick), bend(b.x, b.y, out)]
        const n = corners[1].clone().sub(corners[0]).cross(corners[3].clone().sub(corners[0])).normalize()
        const first = position.length / 3
        for (const c of corners) { position.push(...c.toArray()); normal.push(...n.toArray()) }
        index.push(first, first + 1, first + 2, first, first + 2, first + 3)
      }
    })
  }
  const g = new T.BufferGeometry()
  g.setAttribute('position', new T.Float32BufferAttribute(position, 3))
  g.setAttribute('normal', new T.Float32BufferAttribute(normal, 3))
  g.setIndex(index)
  parent.add(new T.Mesh(g, material))
}

function ring(x: number, y: number, w: number, h: number, r: number, wide: number) {
  const s = rounded(x, y, w + 2 * wide, h + 2 * wide, r + wide)
  s.holes.push(rounded(x, y, w, h, r))
  return s
}

function band(low: number, high: number, openings: T.Shape[] = []) {
  const s = new T.Shape([[-HALF, low], [HALF, low], [HALF, high], [-HALF, high]]
    .map(([x, y]) => new T.Vector2(x, y)))
  s.holes.push(...openings)
  return s
}

function stripes(g: T.Object3D, bend: Bend, low: number, high: number) {
  // A stripe stops at each doorway.
  const edges = [-HALF, ...DOORS.flatMap(x => [x - .68, x + .68]), HALF]
  for (let i = 0; i < edges.length; i += 2) {
    const [a, b] = [edges[i], edges[i + 1]]
    skin(g, orange, rounded((a + b) / 2, (low + high) / 2, b - a, high - low, .001), bend, .0012)
  }
}

function wall(g: T.Object3D, side: number, i: number, art: ReturnType<typeof screens>) {
  const bend = flank(side), pane = panes[side < 0 ? 0 : 1]
  const cab = i === 0 || i === count - 1
  // The cab has a door of its own where passengers have a window, at whichever end leads.
  const cabEnd = cab ? side * (i === 0 ? -1 : 1) : 0
  const ends = [-9.02, 9.02].filter(x => Math.sign(x) !== cabEnd)
  const openings = () => [
    ...DOORS.map(x => rounded(x, 1.0, 1.32, 2.06, .05)),
    ...BAYS.flatMap(x => [rounded(x - .77, 1.33, 1.42, 1.0, .07), rounded(x + .77, 1.33, 1.42, 1.0, .07)]),
    ...ends.map(x => rounded(x, 1.33, .72, 1.0, .07)),
    ...(cabEnd ? [rounded(cabEnd * 9.1, 1.42, .52, .82, .06)] : []),
  ]
  skin(g, steel, band(SILL, EAVES, openings()), bend, 0, .045)
  skin(g, lining, band(0, 2.2, openings()), (a, u, o) => bend(a, u, -.09 - o), 0, 0)
  stripes(g, bend, .5, .7)
  stripes(g, bend, 2.155, 2.2)
  for (const x of [...BAYS.flatMap(x => [x - 1.62, x + 1.62]), -8.5, 8.5]) {
    skin(g, seam, rounded(x, 1.1, .004, 2.36, .0015), bend, .0006)
  }
  for (const [x, w, h, y] of [
    ...BAYS.flatMap(x => [[x - .77, 1.42, 1.0, 1.33], [x + .77, 1.42, 1.0, 1.33]]),
    ...ends.map(x => [x, .72, 1.0, 1.33]),
    ...(cabEnd ? [[cabEnd * 9.1, .52, .82, 1.42]] : []),
  ]) {
    skin(g, rubber, ring(x, y, w - .03, h - .03, .06, .026), bend, .004, .02)
    skin(g, pane, rounded(x, y, w - .02, h - .02, .06), bend, -.012)
    // Some passengers pulled the blind down, against the low sun or for a nap.
    const chance = Math.abs(Math.sin(x * 12.9 + side * 4.1 + i * 7.7) * 43758.5) % 1
    if (w < .6 || chance < .45) continue
    const drop = chance > .85 ? .9 : chance > .65 ? .62 : .34
    skin(g, blind, rounded(x, y + h / 2 - drop / 2, w, drop, .01), bend, -.06, .004)
    skin(g, rail, rounded(x, y + h / 2 - drop, w, .022, .008), bend, -.056, .014)
  }
  for (const x of DOORS) {
    // Two leaves, set back, meeting on a rubber seal.
    for (const d of [-1, 1]) {
      const leaf = rounded(x + d * .332, 1.0, .65, 2.04, .012)
      leaf.holes.push(rounded(x + d * .332, 1.33, .46, 1.06, .07))
      skin(g, door, leaf, bend, -.032, .03)
      skin(g, rubber, ring(x + d * .332, 1.33, .435, 1.035, .06, .02), bend, -.029, .012)
      skin(g, pane, rounded(x + d * .332, 1.33, .45, 1.05, .06), bend, -.044)
      skin(g, rubber, rounded(x + d * .59, .86, .03, .17, .012), bend, -.0305)
    }
    skin(g, rubber, rounded(x, 1.0, .02, 2.03, .004), bend, -.028)
    skin(g, rail, rounded(x, -.04, 1.36, .035, .01), bend, .012, .03)
    const lamp = bend(x, 2.245, .012)
    slab(g, paint(0xd47345, .26, .32), lamp.x, lamp.y, lamp.z, .035, .05, .075, .008)
  }
  // A gutter under the roof.
  for (const s of [-1, 1]) {
    const a = bend(-HALF, EAVES - .03, .012), b = bend(HALF, EAVES - .03, .012)
    if (s > 0) rod(g, steel, a.x, a.y, a.z, b.x, b.y, b.z, .014, 12)
  }
  const signs = group(g, side * (girth(2.0) + .004), 0, 0, side * Math.PI / 2)
  box(signs, rubber, 4.38, 2.02, -.004, 1.0, .2, .012)
  sheet(signs, art.destination, 4.38, 2.02, .004, .96, .168)
  sheet(signs, art.notice, -5.77, .97, .036, .3, .187)
}

function roof(g: T.Object3D, i: number) {
  const eaves = girth(EAVES)
  // Round shoulders, then a shallow arch.
  const outline: T.Vector2[] = []
  for (let k = 0; k <= 32; k++) {
    const t = Math.PI * k / 32
    const [c, s] = [Math.cos(t), Math.sin(t)]
    outline.push(new T.Vector2(eaves * Math.sign(c) * Math.abs(c) ** .62, EAVES + (CROWN - EAVES) * s ** .78))
  }
  const position: number[] = [], index: number[] = []
  for (const z of [-HALF, HALF]) for (const p of outline) position.push(p.x, p.y, z)
  for (let k = 0; k < 32; k++) index.push(k, k + 33, k + 1, k + 1, k + 33, k + 34)
  const shell = new T.BufferGeometry()
  shell.setAttribute('position', new T.Float32BufferAttribute(position, 3))
  shell.setIndex(index)
  shell.computeVertexNormals()
  // Wound so that the outside is up.
  if (shell.attributes.normal.getY(16) < 0) {
    for (let k = 0; k < index.length; k += 3) [index[k], index[k + 1]] = [index[k + 1], index[k]]
    shell.setIndex(index)
    shell.computeVertexNormals()
  }
  g.add(new T.Mesh(shell, roofing))
  for (const x of [-.62, .62]) box(g, roofing, x, CROWN - .015, 0, .03, .05, LENGTH - 1)

  // The air conditioner, with a fan under each grille.
  slab(g, roofing, 0, 2.95, 0, 1.9, .3, 4.3, .07)
  for (const z of [-1.1, 1.1]) {
    rod(g, rubber, 0, 3.098, z, 0, 3.104, z, .4, 24)
    for (let k = -5; k <= 5; k++) {
      const half = Math.sqrt(.17 - (k * .07) ** 2)
      box(g, steel, 0, 3.108, z + k * .07, half * 2, .01, .012)
    }
  }
  for (let k = -11; k <= 11; k++) for (const s of [-1, 1]) {
    box(g, rubber, s * .951, 2.95, k * .16, .006, .16, .1)
  }
  for (const z of [-6.2, 6.2]) if (i % 3 !== 2 || z < 0) slab(g, roofing, 0, 2.87, z, .7, .12, 1.0, .03)
}

function inside(g: T.Object3D) {
  box(g, lino, 0, -.01, 0, 2.7, .03, LENGTH - .1)
  box(g, lining, 0, 2.24, 0, 2.6, .03, LENGTH - .1)
  for (const z of [-HALF + .06, HALF - .06]) {
    for (const s of [-1, 1]) box(g, lining, s * .92, 1.1, z, .9, 2.24, .05)
    box(g, lining, 0, 2.1, z, 1, .25, .05)
  }
  for (const s of [-1, 1]) {
    rod(g, tube, s * .5, 2.2, -HALF + .4, s * .5, 2.2, HALF - .4, .03, 12)
    for (const z of BAYS) {
      slab(g, moquette, s * 1.08, .42, z, .5, .13, 3.2, .045)
      slab(g, moquette, s * 1.3, .72, z, .11, .5, 3.2, .04, 0, 0, s * -.12)
      box(g, lining, s * 1.2, .17, z, .28, .34, 3.2)
      for (const d of [-1, 1]) {
        slab(g, lining, s * 1.12, .78, z + d * 1.64, .48, .95, .035, .015)
        rod(g, rail, s * .88, .02, z + d * 1.64, s * .88, 2.22, z + d * 1.64, .017, 12)
      }
      rod(g, rail, s * .88, 1.92, z - 1.64, s * .88, 1.92, z + 1.64, .015, 12)
      // The luggage rack.
      for (const x of [1.0, 1.1, 1.2, 1.3]) rod(g, rail, s * x, 1.98, z - 1.6, s * x, 1.98, z + 1.6, .008, 8)
      for (let k = -4; k <= 4; k++) {
        const at = z + k * .36
        box(g, grip, s * .88, 1.83, at, .006, .17, .022)
        const loop = new T.Mesh(new T.TorusGeometry(.048, .008, 6, 14), grip)
        loop.position.set(s * .88, 1.7, at)
        loop.rotation.y = .15 * Math.sin(k * 7 + z)
        g.add(loop)
      }
    }
  }
}

// The cab end. Its outline is the body's own, drawn in over a rounded edge.
function face(g: T.Object3D, lead: boolean, art: ReturnType<typeof screens>) {
  const n = group(g, 0, 0, 0, lead ? 0 : Math.PI)
  const eaves = girth(EAVES)
  const outline: T.Vector2[] = []
  for (let k = 0; k <= 40; k++) {
    const t = Math.PI * k / 40
    const [c, s] = [Math.cos(t), Math.sin(t)]
    outline.push(new T.Vector2(eaves * Math.sign(c) * Math.abs(c) ** .62, EAVES + (CROWN - EAVES) * s ** .78))
  }
  for (let k = 1; k <= 12; k++) outline.push(new T.Vector2(-girth(EAVES - k * .2), EAVES - k * .2))
  for (let k = 12; k >= 1; k--) outline.push(new T.Vector2(girth(EAVES - k * .2), EAVES - k * .2))
  // Bowed across, and leaning back above the waist.
  const bow = (x: number, y: number) => .13 * (x / 1.46) ** 2 + .11 * Math.max(0, (y - .9) / 1.9) ** 1.6
  const FRONT = HALF + .48, EDGE = .16
  const front: Bend = (x, y, out) => new T.Vector3(x, y, FRONT - bow(x, y) + out)
  const inset = (p: T.Vector2, by: number) => new T.Vector2(
    p.x * (1 - by / 1.46), 1.15 + (p.y - 1.15) * (1 - by / 1.6))

  const rings = 9, many = outline.length
  const position: number[] = [], index: number[] = []
  for (let k = 0; k <= rings; k++) {
    const t = k === 0 ? 0 : (k - 1) / (rings - 1) * Math.PI / 2
    for (const p of outline) {
      const q = inset(p, EDGE * (1 - Math.cos(t)))
      const z = k === 0 ? HALF : FRONT - EDGE + EDGE * Math.sin(t) - bow(q.x, q.y)
      position.push(q.x, q.y, z)
    }
  }
  for (let k = 0; k < rings; k++) for (let j = 0; j < many; j++) {
    const [a, b] = [k * many + j, k * many + (j + 1) % many]
    index.push(a, b, a + many, b, b + many, a + many)
  }
  const edge = new T.BufferGeometry()
  edge.setAttribute('position', new T.Float32BufferAttribute(position, 3))
  edge.setIndex(index)
  edge.computeVertexNormals()
  n.add(new T.Mesh(edge, white))

  const lit = (across: number, w: number) => rounded(across, 2.27, w, .13, .06)
  const black = rounded(0, 1.69, 2.4, 1.46, .2)
  const panel = new T.Shape(outline.map(p => inset(p, EDGE)))
  panel.holes.push(black)
  skin(n, white, panel, front, 0, 0, .12)
  skin(n, rubber, ring(0, 1.69, 2.37, 1.43, .18, .016), front, .003, .02, .12)
  skin(n, mask, rounded(0, 1.69, 2.38, 1.44, .19), front, -.004, 0, .12)
  skin(n, orange, rounded(0, .6, 2.52, .2, .004), front, .0015, 0, .12)
  skin(n, orange, rounded(0, .43, 2.52, .035, .004), front, .0015, 0, .12)
  // The gap round the emergency door.
  skin(n, rubber, ring(-.42, 1.2, .74, 2.1, .03, .004), front, .0035, 0, .12)

  const glow = lead ? paint(0xffefd0, .2, .0, 9) : paint(0xe01505, .2, .0, 5)
  for (const s of [-1, 1]) {
    skin(n, glow, lit(s * .98, .26), front, .0015, 0, .06)
    // A wiper, parked.
    const a = front(s * .3 + .28, 1.06, .02), b = front(s * .3 + .02, 1.55, .02)
    rod(n, rubber, a.x, a.y, a.z, b.x, b.y, b.z, .009, 8)
    const c = front(s * .3 + .1, 1.3, .012), d = front(s * .3 - .1, 1.86, .012)
    rod(n, rubber, c.x, c.y, c.z, d.x, d.y, d.z, .006, 8)
    // Handrails and steps beside the coupler.
    rod(n, rail, s * 1.2, .05, FRONT - .08, s * 1.2, .34, FRONT - .07, .012, 12)
    slab(n, seam, s * .9, -.36, FRONT - .22, .8, .5, .1, .04, .12)
  }
  const board = front(0, 2.27, .006)
  const tilt = -Math.atan(.11 * 1.6 / 1.9 * ((2.27 - .9) / 1.9) ** .6)
  const sign = group(n, board.x, board.y, board.z)
  sign.rotation.x = tilt
  sheet(sign, art.destination, 0, 0, 0, 1.2, .205)
  const at = front(.78, 1.1, .006)
  const plate = group(n, at.x, at.y, at.z, .26 * .78 / 1.46 ** 2)
  sheet(plate, art.number, 0, 0, .006, .4, .12)
  slab(n, seam, 0, -.3, FRONT - .1, .3, .28, .5, .05)
  rod(n, rubber, 0, -.3, FRONT + .14, 0, -.3, FRONT + .2, .1, 20)
}

function gangway(g: T.Object3D, end: number) {
  for (let k = 0; k < 4; k++) {
    slab(g, rubber, 0, 1.05, end * (HALF + .03 + k * .062), 1.3 - (k % 2) * .07, 2.2 - (k % 2) * .07, .045, .02)
  }
}

// Where each car stands behind the nose of the train, and its design, which is the number of the
// first car like it. The file and the traced scene then hold each design once.
export const formation = Array.from({ length: count }, (_, i) => ({
  z: -10 - i * 20,
  design: i === 0 || i === count - 1 ? i : i % 3 === 2 ? 2 : 1,
}))

export function buildCar(i: number) {
  const g = new T.Group()
  const art = screens()
  // Their underframe and pantograph, without the box they used for a roof.
  const under = new T.Group()
  chassis(under, i % 3 === 2)
  for (const o of [...under.children]) {
    if (o.position.y < 0 || (o.position.y > 2.85 && o.position.z > 4)) g.add(o)
  }
  for (const side of [-1, 1]) wall(g, side, i, art)
  roof(g, i)
  inside(g)
  for (const end of [-1, 1]) {
    const cab = (i === 0 && end === 1) || (i === count - 1 && end === -1)
    if (cab) {
      face(g, end === 1, art)
      continue
    }
    const s = rounded(0, 1.2, 2.8, 2.56, .3)
    s.holes.push(rounded(0, 1.05, .9, 1.95, .05))
    skin(g, steel, s, (a, u, o) => new T.Vector3(end * a, u, end * (HALF + o)), 0, .04)
    gangway(g, end)
  }
  return g
}

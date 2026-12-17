// Makes the original's plants into what Solari can take. Solari traces no holes and drops vertex
// colours, and the original draws its leaves as pictures with holes on cards, coloured per vertex.
//
// Cards stay cards, drawn with their holes and left out of the traced scene. Each crown also gets a
// stand-in that is traced and never drawn: the kept part of its picture, shrunk until the leaves run
// together, traced into outlines and cut into triangles. That is the shade the crown throws. Plants
// with no holes are traced as they are. Vertex colours become a few shades of material.
import * as T from 'three'
import { summerSun } from '../src/daylight'

// The kept part of a picture, as triangles in its UV space, filed by where they lie.
type Cutout = { id: string, uv: Float32Array, cells: Map<number, number[]> }

const GRID = 32
const cutouts = new Map<string, Cutout>()

// The picture is first shrunk by `scale`. `tolerance` is how far, in pixels of the shrunk picture, an
// outline may stray from the pixels it follows.
function cutoutOf(map: T.Texture, threshold: number, scale: number, tolerance: number): Cutout {
  const id = map.uuid + '/' + threshold + '/' + scale + '/' + tolerance
  if (cutouts.has(id)) return cutouts.get(id)!
  const image = map.image as HTMLCanvasElement
  const shrunk = document.createElement('canvas')
  const [w, h] = [Math.round(image.width * scale), Math.round(image.height * scale)]
  shrunk.width = w
  shrunk.height = h
  const draw = shrunk.getContext('2d', { willReadFrequently: true })!
  draw.imageSmoothingQuality = 'high'
  draw.drawImage(image, 0, 0, w, h)
  const pixels = draw.getImageData(0, 0, w, h).data
  const kept = new Uint8Array(w * h)
  for (let i = 0; i < w * h; i++) kept[i] = pixels[i * 4 + 3] >= threshold * 255 ? 1 : 0
  const at = (x: number, y: number) => x >= 0 && y >= 0 && x < w && y < h && kept[x + y * w] === 1

  // Edges between kept and dropped pixels, each walked with the kept side on its left.
  const next = new Map<number, number[]>()
  const key = (x: number, y: number) => x + y * (w + 1)
  const edge = (x0: number, y0: number, x1: number, y1: number) => {
    const from = key(x0, y0)
    if (!next.has(from)) next.set(from, [])
    next.get(from)!.push(key(x1, y1))
  }
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    if (!at(x, y)) continue
    if (!at(x, y - 1)) edge(x + 1, y, x, y)
    if (!at(x, y + 1)) edge(x, y + 1, x + 1, y + 1)
    if (!at(x - 1, y)) edge(x, y, x, y + 1)
    if (!at(x + 1, y)) edge(x + 1, y + 1, x + 1, y)
  }
  const loops: T.Vector2[][] = []
  for (const [start, outs] of next) {
    while (outs.length) {
      const loop: number[] = []
      let from = start, to = outs.pop()!
      while (true) {
        loop.push(from)
        if (to === start) break
        const options = next.get(to)!
        // Where two kept pixels meet only at a corner, keep them apart: turn so the kept side
        // stays tight on the left.
        let pick = 0
        if (options.length > 1) {
          const [fx, fy] = [from % (w + 1), Math.floor(from / (w + 1))]
          const [tx, ty] = [to % (w + 1), Math.floor(to / (w + 1))]
          const [dx, dy] = [tx - fx, ty - fy]
          pick = options.findIndex(o => {
            const [ox, oy] = [o % (w + 1) - tx, Math.floor(o / (w + 1)) - ty]
            return ox === dy && oy === -dx
          })
          if (pick < 0) pick = 0
        }
        from = to
        to = options.splice(pick, 1)[0]
      }
      const points = loop.map(k => new T.Vector2(k % (w + 1), Math.floor(k / (w + 1))))
      if (Math.abs(T.ShapeUtils.area(points)) >= 4) loops.push(simplify(points, tolerance))
    }
  }

  // An outline inside an odd number of others is a hole in the one that holds it most closely.
  const outer: T.Vector2[][] = [], holes = new Map<T.Vector2[], T.Vector2[][]>()
  const areas = loops.map(l => Math.abs(T.ShapeUtils.area(l)))
  const boxes = loops.map(l => new T.Box2().setFromPoints(l))
  const inside = loops.map((l, i) => loops
    .map((_, j) => j)
    .filter(j => j !== i && areas[j] > areas[i] && boxes[j].containsBox(boxes[i]) && contains(loops[j], l[0])))
  loops.forEach((l, i) => {
    if (inside[i].length % 2 === 0) {
      outer.push(l)
      holes.set(l, [])
    }
  })
  loops.forEach((l, i) => {
    if (inside[i].length % 2 === 0) return
    const holder = inside[i].filter(j => inside[j].length % 2 === 0).sort((a, b) => areas[a] - areas[b])[0]
    if (holder !== undefined) holes.get(loops[holder])!.push(l)
  })

  const uv: number[] = []
  for (const contour of outer) {
    const inner = holes.get(contour)!
    const all = [contour, ...inner].flat()
    for (const face of T.ShapeUtils.triangulateShape(contour, inner)) {
      for (const i of face) uv.push(all[i].x / w, 1 - all[i].y / h)
    }
  }
  const cells = new Map<number, number[]>()
  for (let t = 0; t < uv.length / 6; t++) {
    const us = [uv[t * 6], uv[t * 6 + 2], uv[t * 6 + 4]], vs = [uv[t * 6 + 1], uv[t * 6 + 3], uv[t * 6 + 5]]
    for (let gx = cell(Math.min(...us)); gx <= cell(Math.max(...us)); gx++) {
      for (let gy = cell(Math.min(...vs)); gy <= cell(Math.max(...vs)); gy++) {
        const k = gx + gy * GRID
        if (!cells.has(k)) cells.set(k, [])
        cells.get(k)!.push(t)
      }
    }
  }
  const out = { id, uv: new Float32Array(uv), cells }
  cutouts.set(id, out)
  return out
}

function cell(u: number) {
  return Math.min(GRID - 1, Math.max(0, Math.floor(u * GRID)))
}

function contains(loop: T.Vector2[], p: T.Vector2) {
  let inside = false
  for (let i = 0, j = loop.length - 1; i < loop.length; j = i++) {
    const a = loop[i], b = loop[j]
    if ((a.y > p.y) !== (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x) inside = !inside
  }
  return inside
}

// Douglas-Peucker on a closed outline, split at its two farthest-apart points.
function simplify(loop: T.Vector2[], tolerance: number) {
  if (loop.length < 8) return loop
  let far = 0
  for (let i = 1; i < loop.length; i++) if (loop[i].distanceToSquared(loop[0]) > loop[far].distanceToSquared(loop[0])) far = i
  const half = (a: T.Vector2[]) => {
    const keep = new Uint8Array(a.length)
    keep[0] = keep[a.length - 1] = 1
    const stack = [[0, a.length - 1]]
    while (stack.length) {
      const [s, e] = stack.pop()!
      let worst = -1, index = -1
      const dx = a[e].x - a[s].x, dy = a[e].y - a[s].y, len = Math.hypot(dx, dy) || 1
      for (let i = s + 1; i < e; i++) {
        const d = Math.abs(dy * (a[i].x - a[s].x) - dx * (a[i].y - a[s].y)) / len
        if (d > worst) { worst = d; index = i }
      }
      if (worst > tolerance) {
        keep[index] = 1
        stack.push([s, index], [index, e])
      }
    }
    return a.filter((_, i) => keep[i])
  }
  const first = half(loop.slice(0, far + 1)), second = half([...loop.slice(far), loop[0]])
  return [...first.slice(0, -1), ...second.slice(0, -1)]
}

// Clips a convex polygon in UV space to the side of the line a→b that `inside` is on.
function clip(poly: number[][], a: number[], b: number[], sign: number) {
  const side = (p: number[]) => sign * ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]))
  const out: number[][] = []
  for (let i = 0; i < poly.length; i++) {
    const p = poly[i], q = poly[(i + 1) % poly.length]
    const sp = side(p), sq = side(q)
    if (sp >= 0) out.push(p)
    if ((sp >= 0) !== (sq >= 0)) {
      const t = sp / (sp - sq)
      out.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t])
    }
  }
  return out
}

type Triangle = { fan?: T.Vector3, p: T.Vector3[], n: T.Vector3[], uv: number[][], colour: T.Color }

// The pieces of leaf on a card triangle with these UVs, each corner as weights of the card's three.
// Cards share a few UV triangles between them, so each is cut once.
const pieces = new Map<string, Float32Array>()

function piecesOn(cut: Cutout, uv: number[][]) {
  const key = cut.id + ':' + uv.flat().map(x => x.toFixed(5)).join(',')
  if (pieces.has(key)) return pieces.get(key)!
  const [a, b, c] = uv
  const det = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
  const out: number[] = []
  if (Math.abs(det) > 1e-12) {
    const sign = Math.sign(det)
    const us = [a[0], b[0], c[0]], vs = [a[1], b[1], c[1]]
    const seen = new Set<number>()
    const weights = (q: number[]) => {
      const wb = ((q[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (q[1] - a[1])) / det
      const wc = ((b[0] - a[0]) * (q[1] - a[1]) - (q[0] - a[0]) * (b[1] - a[1])) / det
      return [1 - wb - wc, wb, wc]
    }
    for (let gx = cell(Math.min(...us)); gx <= cell(Math.max(...us)); gx++) {
      for (let gy = cell(Math.min(...vs)); gy <= cell(Math.max(...vs)); gy++) {
        for (const s of cut.cells.get(gx + gy * GRID) ?? []) {
          if (seen.has(s)) continue
          seen.add(s)
          let poly = [0, 1, 2].map(k => [cut.uv[s * 6 + k * 2], cut.uv[s * 6 + k * 2 + 1]])
          poly = clip(clip(clip(poly, a, b, sign), b, c, sign), c, a, sign)
          for (let k = 1; k + 1 < poly.length; k++) {
            for (const q of [poly[0], poly[k], poly[k + 1]]) out.push(...weights(q))
          }
        }
      }
    }
  }
  const weights = new Float32Array(out)
  pieces.set(key, weights)
  return weights
}

// The pieces of leaf on each card triangle, as a geometry. Written straight into arrays: a crown
// comes to millions of pieces, too many to hold one object each.
function cutLeaves(cards: Triangle[], cut: Cutout) {
  let count = 0
  for (const t of cards) count += piecesOn(cut, t.uv).length / 3
  const position = new Float32Array(count * 3), normal = new Float32Array(count * 3)
  const uv = new Float32Array(count * 2)
  const n = new T.Vector3()
  let at = 0
  for (const t of cards) {
    const w = piecesOn(cut, t.uv)
    for (let i = 0; i < w.length; i += 3, at++) {
      const [wa, wb, wc] = [w[i], w[i + 1], w[i + 2]]
      for (const [k, list] of [[0, 'x'], [1, 'y'], [2, 'z']] as const) {
        position[at * 3 + k] = t.p[0][list] * wa + t.p[1][list] * wb + t.p[2][list] * wc
      }
      n.set(0, 0, 0).addScaledVector(t.n[0], wa).addScaledVector(t.n[1], wb).addScaledVector(t.n[2], wc).normalize()
      normal.set([n.x, n.y, n.z], at * 3)
      uv.set([0, 1].map(j => t.uv[0][j] * wa + t.uv[1][j] * wb + t.uv[2][j] * wc), at * 2)
    }
  }
  const g = new T.BufferGeometry()
  g.setAttribute('position', new T.BufferAttribute(position, 3))
  g.setAttribute('normal', new T.BufferAttribute(normal, 3))
  g.setAttribute('uv', new T.BufferAttribute(uv, 2))
  return g
}

function triangles(geometry: T.BufferGeometry): Triangle[] {
  if (!geometry.attributes.normal) geometry.computeVertexNormals()
  const { position, normal, uv, color } = geometry.attributes
  const count = geometry.index?.count ?? position.count
  const out: Triangle[] = []
  for (let i = 0; i < count; i += 3) {
    const j = [0, 1, 2].map(k => geometry.index?.getX(i + k) ?? i + k)
    const colour = new T.Color(0, 0, 0)
    if (color) for (const v of j) colour.r += color.getX(v) / 3, colour.g += color.getY(v) / 3, colour.b += color.getZ(v) / 3
    else colour.setRGB(1, 1, 1)
    out.push({
      p: j.map(v => new T.Vector3().fromBufferAttribute(position, v)),
      n: j.map(v => new T.Vector3().fromBufferAttribute(normal, v)),
      uv: j.map(v => uv ? [uv.getX(v), uv.getY(v)] : [0, 0]),
      colour,
    })
  }
  return out
}

// Groups triangles into a few shades, by k-means on their colours.
function shades(list: Triangle[], count: number, seed = 1) {
  let s = seed
  const rand = () => ((s = (s * 16807) % 2147483647) - 1) / 2147483646
  const sample = list.length > 20000 ? Array.from({ length: 20000 }, () => list[Math.floor(rand() * list.length)]) : list
  const centres: T.Color[] = [sample[Math.floor(rand() * sample.length)].colour.clone()]
  const gap = (a: T.Color, b: T.Color) => (a.r - b.r) ** 2 + (a.g - b.g) ** 2 + (a.b - b.b) ** 2
  while (centres.length < count && centres.length < sample.length) {
    const far = sample.map(t => Math.min(...centres.map(c => gap(c, t.colour))))
    const total = far.reduce((a, b) => a + b, 0)
    if (total === 0) break
    let pick = rand() * total, i = 0
    while ((pick -= far[i]) > 0 && i < far.length - 1) i++
    centres.push(sample[i].colour.clone())
  }
  const nearest = (c: T.Color) => {
    let best = 0
    for (let i = 1; i < centres.length; i++) if (gap(centres[i], c) < gap(centres[best], c)) best = i
    return best
  }
  for (let round = 0; round < 8; round++) {
    const sums = centres.map(() => [0, 0, 0, 0])
    for (const t of sample) {
      const k = nearest(t.colour)
      sums[k][0] += t.colour.r; sums[k][1] += t.colour.g; sums[k][2] += t.colour.b; sums[k][3]++
    }
    sums.forEach((sum, k) => { if (sum[3]) centres[k].setRGB(sum[0] / sum[3], sum[1] / sum[3], sum[2] / sum[3]) })
  }
  const groups = centres.map(colour => ({ colour, triangles: [] as Triangle[] }))
  for (const t of list) groups[nearest(t.colour)].triangles.push(t)
  return groups.filter(g => g.triangles.length)
}

// One shade's triangles as a geometry, in the space they came in.
function build(list: Triangle[]) {
  const position: number[] = [], normal: number[] = [], uv: number[] = []
  for (const t of list) for (let k = 0; k < 3; k++) {
    position.push(t.p[k].x, t.p[k].y, t.p[k].z)
    normal.push(t.n[k].x, t.n[k].y, t.n[k].z)
    uv.push(t.uv[k][0], t.uv[k][1])
  }
  const g = new T.BufferGeometry()
  g.setAttribute('position', new T.Float32BufferAttribute(position, 3))
  g.setAttribute('normal', new T.Float32BufferAttribute(normal, 3))
  g.setAttribute('uv', new T.Float32BufferAttribute(uv, 2))
  return g
}

type Standard = T.MeshStandardMaterial

/** Shades for each material's vertex colours. */
const SHADES = 8
/** How far crowns' pictures shrink before their shade is cut, and how much of a pixel must be leaf. */
const SHRINK = 1 / 24
const DENSE = .4
const UP = new T.Vector3(0, 1, 0)
/** How far in metres a crown's shade stands off behind its leaves, away from the sun. */
const BEHIND = .06

// A leaf lit from behind would go black, so both sides of one take the face toward the summer sun,
// turned halfway to the sky.
export const toSun = (n: T.Vector3) => n.multiplyScalar(Math.sign(n.dot(summerSun)) || 1).add(UP).normalize()
const THROUGH = 1.8

// Keep each spray of leaves intact. The narrow side of each patch follows the
// direction of phase change in wind.wesl. Limit the number of ray instances by
// keeping the far skyline and the understory below the wind in one static mesh.
type Patch = {
  name: 'CrownShade' | 'GrassShade', anchor: T.Vector3, geometry: T.BufferGeometry, material: Standard
}

// The first coordinate is the very same dot product used in wind.wesl.
// The second is perpendicular, so a group can stretch farther that way
// without combining leaves at very different points in a gust. The last
// coordinate groups grass by root height to keep its shear near the soil.
function patchKey(p: T.Vector3, grass: boolean) {
  return [Math.floor((.47 * p.x + .8 * p.z) / 1.7), Math.floor((.8 * p.x - .47 * p.z) / 5),
    Math.round(p.y / (grass ? .10 : 4))].join('/')
}

function crownShade(list: Triangle[], cut: Cutout, material: Standard, patches: Patch[]) {
  const groups = new Map<string, Triangle[]>()
  for (const t of list) {
    const p = t.fan!
    const key = Math.abs(p.x) < 15 && Math.abs(p.z) < 64 && p.y > 1.4 ? patchKey(p, false) : ''
    if (!groups.has(key)) groups.set(key, [])
    groups.get(key)!.push(t)
  }
  const behind = summerSun.clone().multiplyScalar(-BEHIND)
  for (const [key, group] of groups) {
    if (!key) continue
    const geometry = cutLeaves(group, cut).translate(...behind.toArray())
    const anchor = new T.Vector3()
    for (const t of group) anchor.add(t.fan!)
    anchor.divideScalar(group.length)
    patches.push({ name: 'CrownShade', anchor, geometry, material })
  }
  return cutLeaves(groups.get('') ?? [], cut).translate(...behind.toArray())
}

// A tapered blade per grass card on the platform. Keep gaps for light instead of casting
// the rectangle of the whole atlas tile. Its first triangle gives both roots
// and one tip. The root of each patch is also the origin for its wind shear.
function grassShade(list: Triangle[], patches: Patch[]) {
  const groups = new Map<string, { anchor: T.Vector3, count: number, points: number[] }>()
  for (const { p: [a, b, c], uv } of list) {
    if (Math.abs(uv[0][0] - .505) > .001 || uv[0][1] > .01 || uv[1][1] > .01) continue
    const root = a.clone().lerp(b, .5)
    if (Math.abs(root.x) > 4.3 || Math.abs(root.z) > 55 || root.y < -.12) continue
    const key = patchKey(root, true)
    if (!groups.has(key)) groups.set(key, { anchor: new T.Vector3(), count: 0, points: [] })
    const group = groups.get(key)!
    group.anchor.add(root)
    group.count++
    const rise = c.clone().sub(a)
    const tip = root.clone().addScaledVector(rise, .85)
    group.points.push(
      ...a.clone().lerp(b, .36).toArray(),
      ...a.clone().lerp(b, .64).toArray(),
      ...tip.toArray(),
    )
  }
  if (!groups.size) throw Error('Missing grass roots for shadows')
  const material = new T.MeshStandardMaterial({ color: 0x475521, roughness: 1 })
  material.userData.finish = 'shade'
  for (const { anchor, count, points } of groups.values()) {
    const geometry = new T.BufferGeometry()
    geometry.setAttribute('position', new T.Float32BufferAttribute(points, 3))
    geometry.computeVertexNormals()
    geometry.translate(...summerSun.clone().multiplyScalar(-.012).toArray())
    patches.push({ name: 'GrassShade', anchor: anchor.divideScalar(count), geometry, material })
  }
}

// Replaces the plants under `root` with what is described at the top. The original's fish and falling
// leaves are left out: they move.
export function regrow(root: T.Object3D) {
  root.updateMatrixWorld(true)
  const patches: Patch[] = []
  const found: T.Mesh[] = []
  root.traverse(o => {
    if (!(o instanceof T.Mesh) || Array.isArray(o.material)) return
    const m = o.material as Standard
    if (m.userData.swim || m.userData.finish === 'windfall') found.push(o)
    else if (m.vertexColors || (m.userData.organic && m.alphaTest > 0)) found.push(o)
  })
  const placed = new Map<Standard, Triangle[]>(), local = new Map<T.BufferGeometry, Triangle[]>()
  for (const mesh of found) {
    mesh.removeFromParent()
    const m = mesh.material as Standard
    if (m.userData.swim || m.userData.finish === 'windfall') continue
    if (!local.has(mesh.geometry)) local.set(mesh.geometry, triangles(mesh.geometry))
    if (!placed.has(m)) placed.set(m, [])
    const list = placed.get(m)!
    // A leaf lets through about as much light as it throws back, which Solari cannot trace. Lit as
    // one face toward the sun, the side of a thin plant away from it shows the light through it.
    const thin = m.side === T.DoubleSide && !!m.userData.organic
    const open = (n: T.Vector3) => thin ? toSun(n) : n
    const place = (matrix: T.Matrix4, tint?: T.Color) => {
      const turn = new T.Matrix3().getNormalMatrix(matrix)
      const order = matrix.determinant() < 0 ? [0, 2, 1] : [0, 1, 2]
      const fan = m.userData.finish === 'crown' ? new T.Vector3(0, .5, 0).applyMatrix4(matrix) : undefined
      for (const t of local.get(mesh.geometry)!) {
        list.push({
          fan,
          p: order.map(k => t.p[k].clone().applyMatrix4(matrix)),
          n: order.map(k => open(t.n[k].clone().applyMatrix3(turn).normalize())),
          uv: order.map(k => t.uv[k]),
          colour: tint ? t.colour.clone().multiply(tint) : t.colour,
        })
      }
    }
    if (mesh instanceof T.InstancedMesh) {
      for (let i = 0; i < mesh.count; i++) {
        const matrix = new T.Matrix4()
        mesh.getMatrixAt(i, matrix)
        const tint = mesh.instanceColor ? new T.Color().fromBufferAttribute(mesh.instanceColor, i) : undefined
        place(matrix.premultiply(mesh.matrixWorld), tint)
      }
    } else place(mesh.matrixWorld)
  }
  const into = root.matrixWorld.clone().invert()
  const add = (geometry: T.BufferGeometry, material: Standard) => {
    const mesh = new T.Mesh(geometry, material)
    mesh.applyMatrix4(into)
    root.add(mesh)
  }
  for (const [m, list] of placed) {
    const cards = m.alphaTest > 0 && !!m.map
    console.log('regrowing', m.userData.finish || 'plants', list.length, 'triangles')
    for (const { colour, triangles } of shades(list, SHADES)) {
      const out = m.clone()
      out.vertexColors = false
      out.color.multiply(colour)
      // What a thin leaf lets through is added to what it throws back, as in trees.ts.
      if (m.userData.organic && m.side === T.DoubleSide) out.color.multiplyScalar(THROUGH)
      // The ground atlas gives the wind shader a root and tip on each blade.
      if (m.userData.organic && m.userData.finish !== 'groundcover') {
        out.userData = { ...m.userData, finish: cards ? 'cards' : 'foliage' }
      }
      add(build(triangles), out)
    }
    if (cards && m.userData.finish === 'groundcover') grassShade(list, patches)
    if (cards && m.userData.finish === 'crown') {
      const cut = cutoutOf(m.map!, DENSE, SHRINK, .75)
      const shade = new T.MeshStandardMaterial({ color: m.color.clone().multiply(average(list)), roughness: 1 })
      shade.userData.finish = 'shade'
      // A leaf's ray to the sun would start on its own stand-in, where rounding decides whether it
      // hits. Stood off away from the sun, the stand-in lies behind every leaf it copies.
      const shadow = crownShade(list, cut, shade, patches)
      if (shadow.attributes.position.count) add(shadow, shade)
    }
  }
  return patches
}

function average(list: Triangle[]) {
  const sum = new T.Color(0, 0, 0)
  for (const t of list) sum.add(t.colour)
  return sum.multiplyScalar(1 / Math.max(list.length, 1))
}

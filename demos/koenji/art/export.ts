// Writes tokyo-platform's station as glTF, by running its own building code. scripts/bake-koenji.ps1
// copies this beside that project's scripts and opens it in Chrome.
//
// Each material becomes one mesh in world space. A material's name tells Bevy what to do with it:
//   paint          one colour, with UVs in metres for a scan to lie over
//   clean          the same, on what gets washed
//   floor          the platform, laid out for what bake_surfaces.py makes
//   scan:<name>    a Poly Haven surface, which Bevy loads at a higher resolution
//   print          drawn by the original
//   leaf           has holes
//   foliage        leaves cut out for real, seen from both sides
//   cards          leaves drawn with holes on cards, seen from both sides
//   groundcover    grass and trailing plants anchored by their atlas UVs
//   wreck          enamel and rust sampled from the original panels' vertex grids
//   shade          what a crown of cards stands in for, traced and never drawn
//   decal          printed on the ground, with nothing around the print
//   glass          see-through, perhaps with dirt and lettering on it
import * as T from 'three'
import { RoundedBoxGeometry } from 'three/addons/geometries/RoundedBoxGeometry.js'
import { GLTFExporter } from 'three/addons/exporters/GLTFExporter.js'
import { mergeVertices } from 'three/addons/utils/BufferGeometryUtils.js'
import { buildModel } from '../src/model'
import { damageRoof } from '../src/roofDecay'
import { afterStation } from '../src/afterStation'
import { afterRails } from '../src/afterRails'
import { afterCity } from '../src/afterCity'
import { reclaim } from '../src/overgrowth'
import { pondPlants } from '../src/pond'
import { riverGrass } from '../src/rivergrass'
import { regrow, toSun } from './cutout'
import { obstacles } from '../src/parts'
import { loadSurfaces } from '../src/surface'
import { buildCar, formation } from './rolling_stock'
import { weatherTrain, skyline, looseCables, traffic, fringe } from './detail'
import { growTrees, HEIGHT } from './trees'

type Standard = T.MeshStandardMaterial
type Part = { geometry: T.BufferGeometry, matrix: T.Matrix4 }
type Batch = { material: Standard, parts: Part[] }

const surfaces = new Set<T.Texture>()

function kind(m: Standard) {
  if (['floor', 'foliage', 'cards', 'groundcover', 'shade', 'wreck'].includes(m.userData.finish)) return m.userData.finish
  if (m.map && surfaces.has(m.map)) return 'scan:' + m.map.name
  if (m.alphaTest > 0) return 'leaf'
  if (m.transparent) return m.map && m.opacity < 1 ? 'decal' : 'glass'
  return m.map ? 'print' : 'paint'
}

const images = new Map<unknown, number>()
function image(t: T.Texture | null) {
  if (!t) return 0
  if (!images.has(t.image ?? t)) images.set(t.image ?? t, images.size + 1)
  return images.get(t.image ?? t)
}

// Nothing made by hand has a perfectly sharp edge, and it is the edges that catch the light. Parts
// the walker can come near get theirs rounded, and round ones get more sides.
const NEAR = 9
const turned = new Map<number, T.BufferGeometry>()
const softened = new Map<string, T.BufferGeometry>()

function refine(geometry: T.BufferGeometry, matrix: T.Matrix4, name: string): Part {
  const { elements: e } = matrix
  if (Math.abs(e[12]) > NEAR) return { geometry, matrix }
  if (geometry instanceof T.CylinderGeometry) {
    const { radiusTop, radiusBottom, height, radialSegments: sides } = geometry.parameters
    // Six sides are a bolt.
    if (sides < 8 || sides >= 24 || radiusTop !== 1 || radiusBottom !== 1) return { geometry, matrix }
    if (!turned.has(height)) turned.set(height, new T.CylinderGeometry(1, 1, height, 24))
    return { geometry: turned.get(height)!, matrix }
  }
  if (geometry instanceof RoundedBoxGeometry) {
    // RoundedBoxGeometry adds radius at runtime. Its type inherits BoxGeometry's parameters.
    const { width, height, depth, radius } = geometry.parameters as typeof geometry.parameters & { radius: number }
    const key = [width, height, depth, radius].join()
    if (!softened.has(key)) softened.set(key, new RoundedBoxGeometry(width, height, depth, radius < .015 ? 1 : 3, radius))
    return { geometry: softened.get(key)!, matrix }
  }
  if (name !== 'paint' || !(geometry instanceof T.BoxGeometry)) return { geometry, matrix }
  const axes = [0, 4, 8].map(i => Math.hypot(e[i], e[i + 1], e[i + 2]))
  const { width, height, depth } = geometry.parameters
  const half = [axes[0] * width / 2, axes[1] * height / 2, axes[2] * depth / 2]
  const smallest = Math.min(...half)
  if (smallest < .0015) return { geometry, matrix }
  const unscaled = matrix.clone().scale(new T.Vector3(...axes.map(a => 1 / a) as [number, number, number]))
  return { geometry: rounded(half, Math.min(smallest * .3, .004)), matrix: unscaled }
}

// A box with its edges cut. Each corner keeps the normal of its own face, so light rolls over the
// cut and the faces stay flat.
function rounded(half: number[], cut: number) {
  const position: number[] = [], normal: number[] = [], index: number[] = []
  const corner = (signs: number[], axis: number) => {
    for (let i = 0; i < 3; i++) {
      position.push(signs[i] * (half[i] - (i === axis ? 0 : cut)))
      normal.push(i === axis ? signs[i] : 0)
    }
    return position.length / 3 - 1
  }
  const at = new Map<string, number>()
  const key = (s: number[], axis: number) => s.join() + '/' + axis
  const signs = [-1, 1].flatMap(x => [-1, 1].flatMap(y => [-1, 1].map(z => [x, y, z])))
  for (const s of signs) for (let axis = 0; axis < 3; axis++) at.set(key(s, axis), corner(s, axis))
  const facing = (a: number, b: number, c: number, out: number[]) => {
    const p = (i: number) => new T.Vector3().fromArray(position, i * 3)
    const n = p(b).sub(p(a)).cross(p(c).sub(p(a)))
    index.push(...(n.dot(new T.Vector3(...out as [number, number, number])) > 0 ? [a, b, c] : [a, c, b]))
  }
  for (let axis = 0; axis < 3; axis++) {
    const [u, v] = [(axis + 1) % 3, (axis + 2) % 3]
    for (const s of [-1, 1]) {
      const pick = (a: number, b: number) => {
        const c = [0, 0, 0]
        c[axis] = s; c[u] = a; c[v] = b
        return c
      }
      const out = [0, 0, 0]
      out[axis] = s
      const [a, b, c, d] = [pick(-1, -1), pick(1, -1), pick(1, 1), pick(-1, 1)].map(c => at.get(key(c, axis))!)
      facing(a, b, c, out); facing(a, c, d, out)
      // The edge this face shares with the next axis's.
      for (const t of [-1, 1]) {
        const slope = [0, 0, 0]
        slope[axis] = s; slope[u] = t
        const [p, q] = [pick(t, -1), pick(t, 1)]
        const [a, b, c, d] = [key(p, axis), key(q, axis), key(q, u), key(p, u)].map(k => at.get(k)!)
        facing(a, b, c, slope); facing(a, c, d, slope)
      }
    }
  }
  for (const s of signs) facing(at.get(key(s, 0))!, at.get(key(s, 1))!, at.get(key(s, 2))!, s)
  const out = new T.BufferGeometry()
  out.setAttribute('position', new T.Float32BufferAttribute(position, 3))
  out.setAttribute('normal', new T.Float32BufferAttribute(normal, 3))
  out.setIndex(index)
  return out
}

function collect(root: T.Object3D) {
  const batches = new Map<string, Batch>()
  root.updateMatrixWorld(true)
  root.traverseVisible(o => {
    if (!(o instanceof T.Mesh)) return
    if (Array.isArray(o.material)) throw Error('a mesh with several materials: ' + o.name)
    const m = o.material as Standard
    const glow = m.emissiveIntensity > 0 ? m.emissive.getHex() + '*' + m.emissiveIntensity : ''
    const key = [kind(m), m.color.getHex(), image(m.map), glow, image(m.emissiveMap), m.roughness,
      m.metalness, m.opacity, m.alphaTest, m.side, m.vertexColors].join('/')
    if (!batches.has(key)) batches.set(key, { material: m, parts: [] })
    const parts = batches.get(key)!.parts
    if (o instanceof T.InstancedMesh) {
      for (let i = 0; i < o.count; i++) {
        const matrix = new T.Matrix4()
        o.getMatrixAt(i, matrix)
        parts.push({ geometry: o.geometry, matrix: matrix.premultiply(o.matrixWorld) })
      }
    } else parts.push(refine(o.geometry, o.matrixWorld.clone(), kind(m)))
  })
  return batches
}

// The face of a box in metres, for a surface that was never given UVs worth keeping.
function metres(p: T.Vector3, n: T.Vector3) {
  const [x, y, z] = [Math.abs(n.x), Math.abs(n.y), Math.abs(n.z)]
  if (y >= x && y >= z) return [p.x, -p.z * Math.sign(n.y)]
  return x >= z ? [-p.z * Math.sign(n.x), p.y] : [p.x * Math.sign(n.z), p.y]
}

function merge({ material, parts }: Batch, onPlatform: boolean) {
  const position: number[] = [], normal: number[] = [], uv: number[] = [], tangent: number[] = []
  const scan = kind(material) === 'paint'
  const leaf = kind(material) === 'leaf'
  const floor = kind(material) === 'floor'
  const tiled = floor || kind(material).startsWith('scan:')
  const p = [0, 1, 2].map(() => new T.Vector3()), n = [0, 1, 2].map(() => new T.Vector3())
  const t = [0, 1, 2].map(() => new T.Vector2())
  const face = new T.Vector3(), e1 = new T.Vector3(), e2 = new T.Vector3(), along = new T.Vector3()
  const up = new T.Vector3(), side = new T.Vector3()
  for (const { geometry, matrix } of parts) {
    if (!geometry.attributes.normal) geometry.computeVertexNormals()
    const turn = new T.Matrix3().getNormalMatrix(matrix)
    const { position: from, normal: fromNormal, uv: fromUv } = geometry.attributes
    const count = geometry.index?.count ?? from.count
    const mirrored = matrix.determinant() < 0
    for (let i = 0; i < count; i += 3) {
      const corners = mirrored ? [0, 2, 1] : [0, 1, 2]
      corners.forEach((c, k) => {
        const j = geometry.index?.getX(i + c) ?? i + c
        p[k].fromBufferAttribute(from, j).applyMatrix4(matrix)
        n[k].fromBufferAttribute(fromNormal, j).applyMatrix3(turn).normalize()
        if (fromUv) t[k].fromBufferAttribute(fromUv as T.BufferAttribute, j)
        if (fromUv && material.map && !tiled) t[k].applyMatrix3(material.map.matrix)
      })
      e1.subVectors(p[1], p[0]); e2.subVectors(p[2], p[0])
      face.crossVectors(e1, e2)
      if (face.lengthSq() < 1e-16) continue
      face.normalize()
      // The undersides of what lies on the platform.
      if (onPlatform && face.y < -.9 && Math.max(p[0].y, p[1].y, p[2].y) < .012 && Math.abs(p[0].x) < 4.3 && p[0].y > -.05) continue
      // A tree is rounder than the cards it is drawn on. Nobody sees one but from the platform, so
      // every leaf faces there and up. The ivy of 2126 grows on the platform too, and faces the sun.
      if (leaf) for (const out of n) ruins2126 ? toSun(out) : out.set(-Math.sign(p[0].x), .7, 0).normalize()
      if (scan) for (let k = 0; k < 3; k++) t[k].fromArray(metres(p[k], face))
      if (floor) for (let k = 0; k < 3; k++) t[k].set(p[k].x / 5.94 + .5, -p[k].z / 23.76)
      const [u1, v1, u2, v2] = [t[1].x - t[0].x, t[1].y - t[0].y, t[2].x - t[0].x, t[2].y - t[0].y]
      const area = u1 * v2 - u2 * v1
      along.set(0, 0, 0)
      if (Math.abs(area) > 1e-12) {
        along.copy(e1).multiplyScalar(v2).addScaledVector(e2, -v1).divideScalar(area)
        up.copy(e2).multiplyScalar(u1).addScaledVector(e1, -u2).divideScalar(area)
      }
      for (let k = 0; k < 3; k++) {
        side.copy(along).addScaledVector(n[k], -along.dot(n[k]))
        if (side.lengthSq() < 1e-12) side.set(1, 0, 0).cross(n[k])
        if (side.lengthSq() < 1e-6) side.set(0, 0, 1).cross(n[k])
        side.normalize()
        const hand = Math.abs(area) > 1e-12 && face.crossVectors(n[k], side).dot(up) < 0 ? -1 : 1
        position.push(...p[k].toArray())
        normal.push(...n[k].toArray())
        tangent.push(...side.toArray(), hand)
        // Image files start at the top, and these UVs at the bottom. The exporter turns drawn
        // images over itself.
        uv.push(t[k].x, scan || tiled ? -t[k].y : t[k].y)
      }
    }
  }
  const out = new T.BufferGeometry()
  out.setAttribute('position', new T.Float32BufferAttribute(position, 3))
  out.setAttribute('normal', new T.Float32BufferAttribute(normal, 3))
  out.setAttribute('uv', new T.Float32BufferAttribute(uv, 2))
  out.setAttribute('tangent', new T.Float32BufferAttribute(tangent, 4))
  const merged = mergeVertices(out, 1e-4)
  // Solari reads 32-bit indices only.
  merged.setIndex(new T.BufferAttribute(new Uint32Array(merged.index!.array), 1))
  return merged
}

function finish(m: Standard) {
  const name = kind(m)
  const drawn = ['print', 'leaf', 'foliage', 'cards', 'groundcover', 'decal', 'wreck'].includes(name) || (name === 'glass' && m.map)
  const out = new T.MeshStandardMaterial({
    name, color: m.color, roughness: m.roughness, metalness: m.metalness,
    // Preserve the town atlas's glass, metal and matte tiled walls.
    metalnessMap: drawn ? m.metalnessMap : null, roughnessMap: drawn ? m.roughnessMap : null,
    map: drawn ? m.map : null, side: m.side, alphaTest: name === 'decal' ? 0.5 : m.alphaTest,
    transparent: name === 'glass', opacity: m.opacity,
  })
  if (m.emissiveIntensity > 0 && m.emissive.getHex()) {
    out.emissive.copy(m.emissive)
    out.emissiveIntensity = m.emissiveIntensity
    out.emissiveMap = drawn ? m.emissiveMap : null
  }
  return out
}

function flatten(name: string, root: T.Object3D) {
  const group = new T.Group()
  group.name = name
  let triangles = 0
  const kinds = new Map<string, number>()
  for (const batch of collect(root).values()) {
    const geometry = merge(batch, name === 'Station' || name === 'Ruins')
    const count = geometry.index!.count / 3
    if (!count) continue
    const material = finish(batch.material)
    if (name === 'Car' && material.name === 'paint') material.name = 'clean'
    kinds.set(material.name, (kinds.get(material.name) ?? 0) + count)
    const mesh = new T.Mesh(geometry, material)
    mesh.name = name + ' ' + material.name
    group.add(mesh)
    triangles += count
  }
  console.log(name, group.children.length, 'meshes', triangles, 'triangles')
  for (const [k, count] of [...kinds].sort((a, b) => b[1] - a[1])) console.log('  ', k, count)
  return group
}

// Takes out the original's trees, and says where they stood.
function fell(model: T.Object3D) {
  const planted: { at: T.Vector3, height: number }[] = [], cut: T.Object3D[] = []
  model.updateMatrixWorld(true)
  model.traverse(o => {
    if (!(o instanceof T.Mesh)) return
    const m = o.material as Standard
    if (m.userData?.finish === 'crown') cut.push(o)
    else if (m.color?.getHex() === 0x45372a) {
      cut.push(o)
      // Trunks are the thick ones, and reach 0.81 of the way up.
      if (Math.abs(o.scale.x - .18) > .001) return
      const at = o.getWorldPosition(new T.Vector3())
      at.y -= o.scale.y / 2
      planted.push({ at, height: o.scale.y / .81 })
    }
  })
  for (const o of cut) o.removeFromParent()
  return planted
}

const ruins2126 = location.search === '?ruins'

async function run() {
  await loadSurfaces(async name => {
    const t = new T.Texture()
    t.name = name
    surfaces.add(t)
    return t
  })
  if (ruins2126) await ruins()
  else await present()
  await (window as unknown as { exported(): Promise<void> }).exported()
}

// The station in 2126, as the original's futureModel and the plants it adds after.
async function ruins() {
  const model = await buildModel()
  damageRoof(model)
  afterStation(model)
  afterRails(model)
  afterCity(model)
  const cables = looseCables(model)
  weatherTrain(model)
  skyline(model)
  await reclaim(model)
  fringe(model)
  pondPlants(model)
  await riverGrass(model)
  // Nothing has power, so only what lives glows.
  const dead = new Map<Standard, Standard>()
  model.traverse(o => {
    if (!(o instanceof T.Mesh) || !(o.material instanceof T.MeshStandardMaterial)) return
    const source = o.material
    if (!dead.has(source)) {
      const m = source.clone()
      if (!m.userData.organic) {
        if (source.emissiveIntensity > 1.8 && source.emissiveMap) m.color.multiplyScalar(.038)
        if (source.emissiveIntensity > 1 && !source.map) m.color.setHex(0x8e8b79)
        m.emissiveIntensity = 0
        m.emissiveMap = null
      }
      dead.set(source, m)
    }
    o.material = dead.get(source)!
  })
  const patches = regrow(model)
  const ruined = flatten('Ruins', model)
  model.clear()
  dead.clear()
  // In three files, as Chrome writes none much past 250 MB: what has grown, the bare structure, and
  // everything fitted to it.
  const [wild, bare, fittings] = [new T.Scene(), new T.Scene(), new T.Scene()]
  for (const { pivot, pieces } of cables) {
    const cord = flatten('LooseCable', pieces)
    cord.position.copy(pivot)
    fittings.add(cord)
  }
  for (const mesh of [...ruined.children]) {
    const { name } = (mesh as T.Mesh).material as Standard
    if (name === 'foliage' || name === 'cards' || name === 'shade') wild.add(mesh)
    else if (name === 'paint') bare.add(mesh)
    else fittings.add(mesh)
  }
  // These meshes are already in world space. Re-centre each one on its
  // wind sample and keep its node separate so only its instance has to move.
  const shadows = new Map<Standard, Standard>()
  for (const { name, anchor, geometry, material } of patches) {
    if (!shadows.has(material)) shadows.set(material, finish(material))
    const part = { geometry, matrix: new T.Matrix4().makeTranslation(-anchor.x, -anchor.y, -anchor.z) }
    const local = merge({ material, parts: [part] }, false)
    if (!local.index!.count) continue
    const mesh = new T.Mesh(local, shadows.get(material))
    mesh.name = name
    mesh.position.copy(anchor)
    const scene = name === 'GrassShade' ? fittings : wild
    scene.add(mesh)
  }
  console.log(patches.length, 'wind patches')
  mark(fittings)
  await save('wild', wild)
  await save('ruins', bare)
  await save('fittings', fittings)
}

// What the walker keeps clear of, as half sizes.
function mark(scene: T.Scene) {
  for (const { x, z, w, d } of obstacles) {
    const o = new T.Object3D()
    o.name = 'Obstacle'
    o.position.set(x, 0, z)
    o.scale.set(w, 1, d)
    scene.add(o)
  }
  console.log(obstacles.length, 'obstacles')
}

async function present() {
  let scene = new T.Scene()
  const model = await buildModel()
  const planted = fell(model)
  skyline(model)
  scene.add(flatten('Station', model))
  for (const { body, at, direction } of traffic()) {
    const car = flatten('StreetCar', body)
    car.position.copy(at)
    if (direction < 0) car.rotation.y = Math.PI
    scene.add(car)
  }
  mark(scene)
  await save('station', scene)
  scene = new T.Scene()
  const train = new T.Group()
  train.name = 'Train'
  const designs = new Map<number, T.Group>()
  for (const { z, design } of formation) {
    if (!designs.has(design)) designs.set(design, flatten('Car', buildCar(design)))
    const car = designs.get(design)!.clone()
    car.position.z = z
    train.add(car)
  }
  scene.add(train)
  await save('train', scene)
  scene = new T.Scene()
  const bark = new T.Texture()
  bark.name = 'japanese_zelkova_bark'
  surfaces.add(bark)
  const trees = growTrees(bark, 4).map(tree => flatten('Tree', tree))
  planted.forEach(({ at, height }, i) => {
    const tree = trees[i % trees.length].clone()
    tree.position.copy(at)
    tree.scale.setScalar(height / HEIGHT)
    scene.add(tree)
  })
  console.log(planted.length, 'trees')
  await save('trees', scene)
}

async function save(name: string, scene: T.Scene) {
  const glb = await new GLTFExporter().parseAsync(scene, { binary: true, maxTextureSize: 8192 }) as ArrayBuffer
  // Chrome gives nothing back, and no error, for a file much past 250 MB.
  if (!glb) throw Error('Chrome could not hold ' + name)
  // In pieces, because Playwright makes a string of each request, and a string has a limit.
  const piece = 8 << 20
  for (let at = 0; at < glb.byteLength; at += piece) {
    const sent = await fetch(`/save/${name}.glb`, {
      method: at ? 'PATCH' : 'PUT', body: glb.slice(at, at + piece),
    })
    if (!sent.ok) throw Error('could not save ' + name)
  }
}
run().catch(e => setTimeout(() => { throw e }))

// Street trees: Japanese zelkova, the tree of Tokyo's avenues, with every branch and leaf modelled.
// Their trunks fork low into steep limbs, which opens the crown like a vase.
import * as T from 'three'
import { random } from '../src/parts'

type Random = () => number

export const HEIGHT = 9
const LIMBS = 5
const SUN = new T.Vector3(.55, .245, -.8).normalize()
const UP = new T.Vector3(0, 1, 0)
const KINDS = 16

// Sixteen leaves side by side, each a little different, with its veins.
function leafage(rand: Random) {
  const canvas = document.createElement('canvas')
  canvas.width = 2048
  canvas.height = 512
  const c = canvas.getContext('2d')!
  const wide = canvas.width / KINDS
  for (let i = 0; i < KINDS; i++) {
    const old = rand() < .16
    // Bright for a leaf: what it would let through is added to what it throws back.
    const [hue, rich, light] = old ? [54 + rand() * 12, 50, 46] : [76 + rand() * 18, 40 + rand() * 14, 34 + rand() * 11]
    c.fillStyle = `hsl(${hue} ${rich}% ${light}%)`
    c.fillRect(i * wide, 0, wide, 512)
    for (let k = 0; k < 260; k++) {
      c.fillStyle = rand() < .5 ? 'rgba(255,255,170,.05)' : 'rgba(20,24,0,.07)'
      c.beginPath()
      c.arc((i + rand()) * wide, rand() * 512, 3 + rand() * 16, 0, 7)
      c.fill()
    }
    c.save()
    c.beginPath()
    c.rect(i * wide, 0, wide, 512)
    c.clip()
    c.strokeStyle = `hsl(${hue - 8} ${rich}% ${light + 15}%)`
    c.lineWidth = 5
    c.strokeRect((i + .5) * wide, -10, 0, 540)
    c.lineWidth = 1.8
    for (let y = 30; y < 512; y += 42) for (const s of [-1, 1]) {
      c.beginPath()
      c.moveTo((i + .5) * wide, y + 26)
      c.lineTo((i + .5 + s * .5) * wide, y - 16)
      c.stroke()
    }
    c.restore()
  }
  const map = new T.CanvasTexture(canvas)
  map.colorSpace = T.SRGBColorSpace
  const m = new T.MeshStandardMaterial({ map, roughness: .6, side: T.DoubleSide })
  m.userData.finish = 'foliage'
  return m
}

class Shape {
  position: number[] = []
  normal: number[] = []
  uv: number[] = []
  index: number[] = []

  vertex(p: T.Vector3, n: T.Vector3, u: number, v: number) {
    this.position.push(p.x, p.y, p.z)
    this.normal.push(n.x, n.y, n.z)
    this.uv.push(u, v)
    return this.position.length / 3 - 1
  }

  build() {
    const g = new T.BufferGeometry()
    g.setAttribute('position', new T.Float32BufferAttribute(this.position, 3))
    g.setAttribute('normal', new T.Float32BufferAttribute(this.normal, 3))
    g.setAttribute('uv', new T.Float32BufferAttribute(this.uv, 2))
    g.setIndex(this.index)
    return g
  }
}

// A branch as a tapering tube through its points.
function tube(wood: Shape, path: T.Vector3[], radii: number[]) {
  const sides = radii[0] > .07 ? 14 : radii[0] > .02 ? 7 : 4
  const round = Math.max(1, Math.round(radii[0] * 2 * Math.PI / .8))
  const across = new T.Vector3(1, 0, .3), out = new T.Vector3()
  let along = 0
  const rings = path.map((p, i) => {
    const way = path[Math.min(i + 1, path.length - 1)].clone().sub(path[Math.max(i - 1, 0)]).normalize()
    across.addScaledVector(way, -across.dot(way)).normalize()
    const other = way.clone().cross(across)
    if (i) along += p.distanceTo(path[i - 1])
    return Array.from({ length: sides + 1 }, (_, k) => {
      const a = k / sides * Math.PI * 2
      out.copy(across).multiplyScalar(Math.cos(a)).addScaledVector(other, Math.sin(a))
      return wood.vertex(p.clone().addScaledVector(out, radii[i]), out, k / sides * round, along / .8)
    })
  })
  for (let i = 1; i < rings.length; i++) for (let k = 0; k < sides; k++) {
    const [a, b, c, d] = [rings[i - 1][k], rings[i - 1][k + 1], rings[i][k + 1], rings[i][k]]
    wood.index.push(a, b, c, a, c, d)
  }
}

function leaf(green: Shape, at: T.Vector3, way: T.Vector3, rand: Random) {
  const long = .095 + rand() * .06, half = long * .27
  const face = new T.Vector3(rand() - .5, .75, rand() - .5).normalize()
  const side = way.clone().cross(face).normalize()
  face.copy(side).cross(way).normalize()
  const tip = at.clone().addScaledVector(way, long)
  const middle = at.clone().addScaledVector(way, long * .42).addScaledVector(face, half * .35)
  // A leaf lets through about as much light as it throws back, which a traced surface cannot. Most
  // are lit on the side the sun is on, whichever side is seen.
  const lit = face.clone()
  if (lit.dot(SUN) < 0 && rand() < .85) lit.negate()
  const kind = Math.floor(rand() * KINDS)
  const u = (t: number) => (kind + .04 + t * .92) / KINDS
  const left = lit.clone().addScaledVector(side, -.3).normalize()
  const right = lit.clone().addScaledVector(side, .3).normalize()
  const a = green.vertex(at, lit, u(.5), 0), b = green.vertex(tip, lit, u(.5), 1)
  const c = green.vertex(middle.clone().addScaledVector(side, -half), left, u(0), .45)
  const d = green.vertex(middle.clone().addScaledVector(side, half), right, u(1), .45)
  green.index.push(a, d, b, a, b, c)
}

function grow(wood: Shape, green: Shape, rand: Random, from: T.Vector3, heading: T.Vector3,
              length: number, radius: number, level: number) {
  const steps = level < 2 ? 6 : 4
  const path = [from.clone()], radii = [radius * (level ? 1 : 1.5)]
  const way = heading.clone()
  const end = radius * (level ? .62 : .8)
  for (let i = 1; i <= steps; i++) {
    const loose = level ? .13 : .035
    way.add(new T.Vector3(rand() - .5, rand() - .5, rand() - .5).multiplyScalar(loose * 2))
    // Limbs reach for the light, and the outer twigs hang a little.
    way.addScaledVector(UP, level < 4 ? .05 : -.07).normalize()
    path.push(path[i - 1].clone().addScaledVector(way, length / steps))
    radii.push(T.MathUtils.lerp(radius, end, i / steps))
  }
  tube(wood, path, radii)
  const turn = rand() * 6.28
  const branch = (at: T.Vector3, i: number, count: number, spread: number, shrink: number, r: number) => {
    const a = turn + i / count * Math.PI * 2 + (rand() - .5) * .7
    const flat = new T.Vector3(Math.cos(a), 0, Math.sin(a))
    flat.addScaledVector(way, -flat.dot(way)).normalize()
    const next = way.clone().multiplyScalar(Math.cos(spread)).addScaledVector(flat, Math.sin(spread)).normalize()
    grow(wood, green, rand, at, next, length * shrink * (.85 + rand() * .3), r, level + 1)
  }
  if (level < LIMBS) {
    const count = level === 0 ? 5 : 3
    for (let i = 0; i < count; i++) {
      branch(path[steps], i, count, level === 0 ? .5 + rand() * .18 : .36 + rand() * .3,
        level === 0 ? .86 : .72, end * (level === 0 ? .62 : .72))
    }
    // Shoots from the sides fill the crown.
    if (level > 1) branch(path[2], .5 + rand(), 2, .8, .6, end * .5)
  }
  if (level < LIMBS - 1) return
  const count = level === LIMBS ? 58 : 30
  for (let i = 0; i < count; i++) {
    const t = (.1 + .9 * rand()) * steps
    const k = Math.min(steps - 1, Math.floor(t))
    const at = path[k].clone().lerp(path[k + 1], t - k)
    const a = rand() * 6.28
    const off = new T.Vector3(Math.cos(a), (rand() - .5) * .9, Math.sin(a)).normalize()
    at.addScaledVector(off, rand() ** 1.3 * .3)
    leaf(green, at, off.addScaledVector(way, .6).add(new T.Vector3(0, -.25, 0)).normalize(), rand)
  }
}

// A few different trees, each standing at the origin and `HEIGHT` tall.
export function growTrees(bark: T.Texture, count: number) {
  const wooden = new T.MeshStandardMaterial({ map: bark })
  const leafy = leafage(random(77))
  return Array.from({ length: count }, (_, i) => {
    const rand = random(4021 + i * 977)
    const wood = new Shape(), green = new Shape()
    grow(wood, green, rand, new T.Vector3(), UP, 2.3, .15, 0)
    let top = 0
    for (let k = 1; k < green.position.length; k += 3) top = Math.max(top, green.position[k])
    const g = new T.Group()
    for (const [shape, material] of [[wood, wooden], [green, leafy]] as const) {
      const mesh = new T.Mesh(shape.build(), material)
      mesh.scale.setScalar(HEIGHT / top)
      g.add(mesh)
    }
    return g
  })
}

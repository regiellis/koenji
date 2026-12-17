// Extra detail for the Kōenji bake. All positions are metres in station space.
import * as T from 'three'
import { box, paint, random, rod, slab } from '../src/parts'
import { waterMargin } from '../src/waterline'

// The perforated panels in wreck.ts still have the original regular vertex grid.
// Pack those grids into one atlas BEFORE regrow reduces colours to triangle averages.
// Bilinear sampling interpolates across the diagonal of every quad. Duplicate the
// perimeter for filtering, including on the roof and the remaining door leaves.
export function weatherTrain(model: T.Group) {
  const size = 1024, pad = 4
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = size
  const ctx = canvas.getContext('2d')!
  const image = ctx.createImageData(size, size)
  const map = new T.CanvasTexture(canvas)
  map.flipY = false
  map.colorSpace = T.SRGBColorSpace
  const enamel = new T.MeshStandardMaterial({
    map, roughness: .77, metalness: .16, side: T.DoubleSide,
  })
  enamel.userData.finish = 'wreck'
  let x = pad, y = pad, row = 0, count = 0
  const rgb = new T.Color()
  model.traverseVisible(o => {
    if (!(o instanceof T.Mesh) || !(o.geometry instanceof T.PlaneGeometry)) return
    const { color, uv } = o.geometry.attributes
    if (!color || !o.material.vertexColors || o.material.userData.organic || o.material.map) return
    const w = o.geometry.parameters.widthSegments + 1, h = o.geometry.parameters.heightSegments + 1
    if (x + w + pad > size) { x = pad; y += row + pad * 2; row = 0 }
    if (y + h + pad > size) throw Error('Wreck paint atlas is full')
    for (let j = -pad; j < h + pad; j++) for (let i = -pad; i < w + pad; i++) {
      // Clamp to the nearest border vertex in the padding. The GPU blends
      // neighbouring texels, so an empty gutter would leave dark panel seams.
      const vertex = T.MathUtils.clamp(j, 0, h - 1) * w + T.MathUtils.clamp(i, 0, w - 1)
      rgb.fromBufferAttribute(color as T.BufferAttribute, vertex).convertLinearToSRGB()
      const at = 4 * ((y + j) * size + x + i)
      image.data.set([255 * rgb.r, 255 * rgb.g, 255 * rgb.b, 255], at)
      // The half-pixel offset points each UV at the centre of its texel.
      if (i >= 0 && j >= 0 && i < w && j < h) uv.setXY(vertex, (x + i + .5) / size, (y + j + .5) / size)
    }
    x += w + pad * 2
    row = Math.max(row, h)
    o.geometry.deleteAttribute('color')
    o.material = enamel
    count++
  })
  if (!count) throw Error('No wreck panels found')
  ctx.putImageData(image, 0, 0)
  console.log(count, 'wreck panels')
}

// Service floors, rooftop plant and aerials break up the box silhouettes beyond
// the two detailed rows of shops. Keep the low gap along the sunset sightline.
export function skyline(model: T.Group) {
  const rng = random(4012)
  const zinc = paint(0x959692, .48, .55), shade = paint(0x46494b, .73, .22)
  const coping = paint(0xbab7ac, .65, .15)
  for (const tower of [...model.children]) {
    if (!(tower instanceof T.Mesh) || !(tower.geometry instanceof T.BoxGeometry)
      || tower.scale.y < 11 || tower.scale.x < 11 || !tower.material.map) continue
    const { x, z } = tower.position
    const { x: w, y: h, z: d } = tower.scale
    const top = tower.position.y + h / 2
    box(model, coping, x, top + .14, z, w + .36, .34, d + .36)
    if (rng() < .55) {
      const y = top - h * (rng() < .5 ? 1 : 3) / 12
      box(model, shade, x, y, z, w + .25, .72, d + .25)
      box(model, zinc, x, y + .38, z, w + .55, .12, d + .55)
    }
    const sx = x - Math.sign(x) * (w / 2 - 1.8)
    for (let i = -1; i <= 1; i++) {
      const sz = z + i * 2.45
      box(model, zinc, sx, top + 1, sz, 1.8, 1.47, 2.06)
      box(model, shade, sx - Math.sign(x) * .92, top + 1.15, sz, .1, .78, 1.74)
    }
    if (rng() < .63) {
      const height = 4 + rng() * 4
      rod(model, shade, sx, top, z, sx, top + height, z, .077, 6)
      for (const offset of [-1, 1]) {
        rod(model, zinc, sx, top + height - .85, z, sx, top + height - .85, z + offset * .83, .05, 5)
        box(model, coping, sx, top + height - .9, z + offset * .83, .27, 1.78, .24)
      }
    }
  }
}

// Each pair of loose strands in afterRails.ts hangs from one break in a
// 30 m span. Retain its suspension point when batching the rigid segments.
export function looseCables(model: T.Group) {
  const groups = new Map<string, { pivot: T.Vector3, pieces: T.Group }>()
  for (const part of [...model.children]) {
    if (!(part instanceof T.Mesh) || !(part.geometry instanceof T.CylinderGeometry)
      || part.material.color.getHex() !== 0x352820 || part.scale.y > .6
      || ![.009, .017].includes(part.scale.x)) continue
    const { x, z } = part.position
    if (Math.abs(Math.abs(x) - 5.99) > 1) continue
    const key = Math.sign(x) + '/' + Math.floor(z / 15)
    // Rods run in either direction, so take the higher endpoint.
    const half = new T.Vector3(0, part.scale.y / 2, 0).applyQuaternion(part.quaternion)
    const end = part.position.clone().addScaledVector(half, half.y > 0 ? 1 : -1)
    if (!groups.has(key)) groups.set(key, { pivot: end.clone(), pieces: new T.Group() })
    const group = groups.get(key)!
    if (end.y > group.pivot.y) group.pivot.copy(end)
    group.pieces.add(part)
  }
  if (!groups.size) throw Error('No suspension points found')
  for (const { pivot, pieces } of groups.values()) {
    for (const child of pieces.children) child.position.sub(pivot)
  }
  console.log(groups.size, 'loose cables')
  return groups.values()
}

// Low outlying shoots soften the abrupt edges of the taller grass clumps.
// Use their own atlas and keep the stairwell and standing water clear.
export function fringe(model: T.Group) {
  const rng = random(3127)
  const source = model.children.find(o => o instanceof T.Mesh && o.material.userData.finish === 'groundcover')
  if (!(source instanceof T.Mesh)) throw Error('Groundcover atlas missing')
  const { position, uv } = source.geometry.attributes
  const p: number[] = [], tex: number[] = [], colors: number[] = [], indices: number[] = []
  for (let i = 0; i < position.count; i++) {
    // Grass occupies the bottom right quarter of the atlas, two vertices at the root.
    if (uv.getX(i) < .9 || uv.getY(i) > .01 || Math.abs(position.getY(i)) > .05) continue
    const cx = (position.getX(i) + position.getX(i - 1)) / 2
    const cz = (position.getZ(i) + position.getZ(i - 1)) / 2
    if (Math.abs(cx) > 3.9 || Math.abs(cz) > 53 || rng() > .32) continue
    const heading = rng() * Math.PI * 2
    const reach = .12 + .33 * rng()
    for (let j = 0; j < 4; j++) {
      const t = (j + rng()) / 4
      const x = cx + reach * t * Math.cos(heading) + .11 * (rng() - .5)
      const z = cz + reach * t * Math.sin(heading) + .11 * (rng() - .5)
      if (Math.abs(x) > 4.12 || (Math.abs(x) < 1.18 && z > -20 && z < -11.7) || waterMargin(x,z) > .02) continue
      const angle = heading + j * 2.4
      const h = (.08 + rng() * .16) * (1 - .58 * t)
      const tint = new T.Color(rng() < .15 ? 0xa28a54 : 0x788935).multiplyScalar(.44 + .6 * rng())
      const first = p.length / 3
      for (const lift of [0, 1]) for (const side of [-1, 1]) {
        const width = side * h * .66
        p.push(x + width * Math.cos(angle) + lift * h * .36, h * lift - .012, z + width * Math.sin(angle))
        colors.push(tint.r, tint.g, tint.b)
        tex.push(side < 0 ? .505 : .995, lift ? .497 : .003)
      }
      indices.push(first,first+1,first+2, first+1,first+3,first+2)
    }
  }
  if (!p.length) throw Error('No grass roots found in the lower right atlas tile')
  const geo = new T.BufferGeometry()
  geo.setIndex(indices)
  geo.setAttribute('position', new T.Float32BufferAttribute(p,3))
  geo.setAttribute('color', new T.Float32BufferAttribute(colors,3))
  geo.setAttribute('uv', new T.Float32BufferAttribute(tex,2))
  geo.computeVertexNormals()
  console.log(p.length / 12, 'fringe grasses')
  model.add(new T.Mesh(geo,source.material))
}

// The two one-lane directions in cityStreet.ts, with +Z traffic on the east
// side of each road. The headlamps are shaded independently of station power.
export function* traffic() {
  const trim = paint(0x242729,.68), glass = paint(0x243540,.19,.46)
  for (const centre of [13.95, -21.45]) for (const direction of [-1, 1]) {
    for (const [i, z] of [-78, -21, 32, 91].entries()) {
      const body = new T.Group()
      const shell = paint([0xdddcd3, 0x4b5054, 0xeeeae4, 0x874339][i], .28, .39)
      const van = i === 2
      slab(body, shell, 0, .61, 0, 1.71, .79, 4.08, .16)
      slab(body, glass, 0, 1.17, -.13, 1.57, van ? 1.15 : .67, van ? 3.63 : 2.58, .21)
      slab(body, shell, 0, van ? 1.74 : 1.5, -.13, 1.52, .12, van ? 3.37 : 2.27, .05)
      for (const side of [-1,1]) {
        box(body, shell, side * .78, 1.16, -.33, .04, .69, .105)
        box(body, paint(0xffeed1,.2,0,1.4), side*.58,.7,2.04,.38,.15,.03)
        box(body, paint(0xc22a13,.24,0,.56), side*.61,.72,-2.04,.31,.17,.03)
        for (const axle of [-1.28,1.28]) {
          rod(body,trim,side*.71,.31,axle,side*.877,.31,axle,.31,16)
        }
      }
      const at = new T.Vector3(centre + 1.52 * direction,-7.49,z + direction * 12 + (centre > 0 ? 0 : 22))
      yield { body, at, direction }
    }
  }
}

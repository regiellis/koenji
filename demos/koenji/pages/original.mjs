// Captures norio's tokyo-platform from the places the demo starts at, with its interface hidden, for
// the page's comparisons. Needs the reference clone and its packages, which `just bake-koenji`
// installs, and Chrome. Run from the repo root: node demos/koenji/pages/original.mjs
import { createRequire } from 'node:module'
import { mkdirSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const root = resolve('target/reference/tokyo-platform')
const out = resolve('target/page-film/koenji/original')
mkdirSync(out, { recursive: true })
const { chromium } = createRequire(resolve(root, 'package.json'))('playwright-core')
const { createServer } = await import(pathToFileURL(resolve(root, 'node_modules/vite/dist/node/index.js')).href)

// The original's ?at=x,z,yaw,pitch for each of the demo's VIEWS.
const places = {
  start: '2.36,10.26,.046,-.036',
  seats: '2.2,-.6,.62,-.16',
  drinks: '1.75,5.1,1.25,-.12',
  town: '3.2,-9,-1.05,.02',
  back: '2.6,-18,3,-.05',
}
const server = await createServer({ root, server: { host: '127.0.0.1', port: 5392, watch: null, hmr: false } })
await server.listen()
const browser = await chromium.launch({ channel: 'chrome', args: ['--enable-gpu', '--use-angle=d3d11'] })

async function take(name, query, wait) {
  const page = await browser.newPage({ viewport: { width: 1200, height: 675 }, deviceScaleFactor: 2 })
  await page.goto('http://127.0.0.1:5392/?' + query)
  await page.waitForFunction(() => document.body.classList.contains('ready'), null, { timeout: 180000 })
  await wait(page)
  await page.addStyleTag({ content: 'body > :not(canvas):not(:has(canvas)) { visibility: hidden !important }' })
  await page.waitForTimeout(300)
  await page.screenshot({ path: `${out}/${name}.png` })
  await page.close()
}

for (const [place, at] of Object.entries(places)) {
  await take(`${place}-2026`, `at=${at}`, page => page.waitForTimeout(2500))
  await take(`${place}-2126`, `year=2126&at=${at}`, page => page.waitForTimeout(2500))
}
// The walk begins with a click; the first train brings the hole, fully open about 12 seconds in.
await take('hole-2026', 'at=3,-4.6,-.5,.1', async page => {
  await page.waitForTimeout(1500)
  await page.mouse.click(600, 340)
  await page.waitForTimeout(12000)
})
await browser.close()
await server.close()

// Opens export.html in Chrome and saves the models it posts back into the folder named on the
// command line. A second word, `ruins`, exports the station in 2126 instead. Run from
// tokyo-platform's root.
import { createWriteStream } from 'node:fs'
import { basename, join } from 'node:path'
import { pipeline } from 'node:stream/promises'
import { chromium } from 'playwright-core'
import { createServer } from 'vite'

// Not downloads: Chrome cancels one when the next starts too soon after it.
const receiver = {
  name: 'receive-models',
  configureServer(server) {
    server.middlewares.use('/save', async (request, response) => {
      try {
        const path = join(process.argv[2], basename(request.url))
        await pipeline(request, createWriteStream(path, { flags: request.method === 'PUT' ? 'w' : 'a' }))
      } catch (e) {
        console.error(e)
        response.statusCode = 500
      }
      response.end()
    })
  },
}
const server = await createServer({
  plugins: [receiver],
  server: { host: '127.0.0.1', port: 5391, strictPort: true, watch: null, hmr: false },
})
await server.listen()
let browser
try {
  browser = await chromium.launch({ channel: process.env.KOENJI_BROWSER || 'chrome', headless: true })
  const page = await browser.newPage()
  page.on('console', message => console.log(message.text()))
  const ended = new Promise((resolve, reject) => {
    page.once('pageerror', reject)
    page.once('crash', () => reject(new Error('the page crashed')))
    page.exposeFunction('exported', resolve).catch(reject)
  })
  await page.goto('http://127.0.0.1:5391/scripts/export.html' + (process.argv[3] ? '?' + process.argv[3] : ''))
  await ended
} finally {
  await browser?.close()
  await server.close()
}

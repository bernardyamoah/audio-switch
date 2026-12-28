// node check.mjs
import assert from 'node:assert'
import { readdirSync, readFileSync } from 'node:fs'
import { runInNewContext } from 'node:vm'

const read = (name) => readFileSync(new URL(`public/${name}`, import.meta.url), 'utf8')
const code = read('main.js')
const { systemOf, isShortcut, matching, nextAfter, moveIn } = runInNewContext(`${code};({ systemOf, isShortcut, matching, nextAfter, moveIn })`, {
  navigator: {},
  document: { documentElement: { classList: { add() {} } } },
})

assert.equal(systemOf({ userAgent: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)' }), 'mac')
assert.equal(systemOf({ userAgent: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)', maxTouchPoints: 5 }), 'phone')
assert.equal(systemOf({ userAgent: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)', maxTouchPoints: 10 }), 'windows')
assert.equal(systemOf({ userAgent: 'Mozilla/5.0 (X11; Linux x86_64)' }), 'other')
assert.equal(systemOf({ userAgent: 'Mozilla/5.0 (Linux; Android 16; Pixel 10)' }), 'phone')
assert.equal(systemOf({ userAgentData: { platform: 'Windows' }, userAgent: 'Macintosh' }), 'windows')

const keys = { ctrlKey: true, altKey: true, code: 'KeyO', key: 'ø' }
assert(isShortcut(keys))
assert(isShortcut({ ...keys, code: 'KeyS', key: 'O' }))
for (const wrong of [{ ctrlKey: false }, { altKey: false }, { shiftKey: true }, { metaKey: true }, { code: 'KeyP', key: 'p' }]) assert(!isShortcut({ ...keys, ...wrong }))

const devices = [{ id: 'a', name: 'Écran', side: 'Output' }, { id: 'b', name: 'Studio Headphones', side: 'Output' }, { id: 'c', name: 'Studio Headphones', side: 'Input' }]
const ids = (search) => matching(devices, search).map(({ id }) => id).join('')
assert.equal(ids(''), 'abc')
assert.equal(ids('ecran'), 'a')
assert.equal(ids(' phones  stu'), 'bc')
assert.equal(ids('studio input'), 'c')
assert.equal(ids('x'), '')
assert.equal(nextAfter(devices, 'a').id + nextAfter(devices, 'c').id, 'ba')

// as in the demo: two outputs, a microphone, three apps
const rows = [[{ id: 'a' }, { id: 'b' }], [{ id: 'c' }], [{ id: 'd' }, { id: 'e' }, { id: 'f' }]]
const moves = (id) => ['Right', 'Left', 'Down', 'Up'].map((way) => moveIn(rows, id, `Arrow${way}`).id).join('')
assert.equal(moves('a'), 'bfcd')
assert.equal(moves('b'), 'cace')
assert.equal(moves('c'), 'dbda')
assert.equal(moves('f'), 'aebc')

const pages = readdirSync(new URL('public', import.meta.url)).filter((name) => name.endsWith('.html'))
for (const page of pages) assert(read(page).match(/<footer[^]*<\/footer>/)?.[0].includes('href="/whats-new"'), page)
assert(read('sitemap.xml').includes('<loc>https://audioswitch.bernardyamoah.com/whats-new</loc>'))

const news = read('whats-new.html')
const versions = [...news.matchAll(/<article class="version" id="v(\d+)-(\d+)">\s*<div class="when"><h2>([\d.]+)<\/h2><time datetime="([^"]+)">([^<]+)<\/time>/g)]
assert(versions.length && versions.length === news.split('<article').length - 1)
versions.forEach(([, major, minor, name, date, shown], at) => {
  assert.equal(name, `${major}.${minor}`)
  // an impossible day throws or becomes another one
  const day = new Date(`${date}T00:00Z`)
  assert.equal(day.toISOString().slice(0, 10), date)
  assert.equal(day.toLocaleDateString('en-GB', { dateStyle: 'long', timeZone: 'UTC' }), shown)
  const older = versions[at + 1]
  if (older) assert((major - older[1] || minor - older[2]) > 0 && date >= older[4], `${name} is above ${older[3]}`)
})

// the pictures' symbols are copies of the home page's
const symbols = (page) => new Map([...page.matchAll(/<symbol id="([^"]+)".*<\/symbol>/g)].map(([all, id]) => [id, all]))
const [copies, originals] = [symbols(news), symbols(read('index.html'))]
for (const [id, symbol] of copies) assert.equal(symbol, originals.get(id))
for (const [, id] of news.matchAll(/<use href="#([^"]+)"/g)) assert(copies.has(id), id)
console.log('ok')

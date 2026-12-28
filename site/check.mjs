// node check.mjs
import assert from 'node:assert'
import { readFileSync } from 'node:fs'
import { runInNewContext } from 'node:vm'

const code = readFileSync(new URL('public/main.js', import.meta.url), 'utf8')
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
console.log('ok')

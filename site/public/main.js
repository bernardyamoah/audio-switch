// Runs in the head, so no visitor sees another system's keys first. check.mjs tests these functions.

const systemOf = ({ userAgentData, userAgent = '', maxTouchPoints = 0 }) => {
  const name = userAgentData?.platform || userAgent
  if (/android|iphone|ipad|ipod/i.test(name) || userAgentData?.mobile) return 'phone'
  // an iPad says it is a Mac
  if (/mac/i.test(name)) return maxTouchPoints > 1 ? 'phone' : 'mac'
  return /windows/i.test(name) ? 'windows' : 'other'
}

// Option turns the letter into another one, so the key's place counts too
const isShortcut = ({ ctrlKey, altKey, shiftKey, metaKey, code, key }) =>
  ctrlKey && altKey && !shiftKey && !metaKey && (code === 'KeyO' || key?.toLowerCase() === 'o')

const plain = (text) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()
const matching = (devices, search) => {
  const words = plain(search).split(/\s+/)
  return devices.filter(({ name, side }) => words.every((word) => plain(`${name} ${side}`).includes(word)))
}

// the one after the current, so opening the window and pressing Return switches
const nextAfter = (devices, id) => devices[(devices.findIndex((device) => device.id === id) + 1) % devices.length]

// left and right go through every card, up and down keep the column; past the last comes the first
const moveIn = (rows, id, key) => {
  if (key === 'ArrowRight') return nextAfter(rows.flat(), id)
  if (key === 'ArrowLeft') return nextAfter(rows.flat().reverse(), id)
  const at = rows.findIndex((row) => row.some((card) => card.id === id))
  const next = rows.at((at + (key === 'ArrowDown' ? 1 : -1)) % rows.length)
  return next[Math.min(rows[at].findIndex((card) => card.id === id), next.length - 1)]
}

const soft = (from, to, x) => {
  const part = Math.max(0, Math.min(1, (x - from) / (to - from)))
  return part * part * (3 - 2 * part)
}
// how much of a dot may show at a place in its canvas: nothing behind words. With a footer it is the canvas at the end of the page
const clearAt = ({ width, height, footer }, x, y) => {
  const small = width <= 760
  const aside = Math.abs(x - width / 2)
  const half = (Math.min(width, 1200) - 48) / 2
  if (footer) {
    const between = small ? 0 : half - 230 - aside
    return soft(0, 140, y) * soft(0, 40, Math.max(height - footer + 38 - y, between, aside - half - 8))
  }
  const calm = soft(0.72, 1.5, Math.hypot(aside / (small ? 215 : 430), (y - (small ? 250 : 235)) / (small ? 215 : 200)))
  const words = soft(0, 70, Math.max(aside - (small ? 999 : 320), Math.abs(y - 255) - 165))
  return calm * words * soft(height, height - 220, y) * soft(56, 130, y)
}

document.documentElement.classList.add(`on-${systemOf(navigator)}`)

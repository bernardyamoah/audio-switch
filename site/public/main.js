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

document.documentElement.classList.add(`on-${systemOf(navigator)}`)

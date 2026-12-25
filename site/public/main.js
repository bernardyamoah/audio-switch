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

document.documentElement.classList.add(`on-${systemOf(navigator)}`)

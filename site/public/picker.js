// The demo: Audio Switch's window as a web page. It plays by itself until a visitor uses it.
{
  const get = (id) => document.getElementById(id)
  const [demo, picker, search, list, none, use, hotkey, enter, pause, status] = ['demo', 'picker', 'search', 'devices', 'none', 'use', 'hotkey', 'return', 'pause', 'status'].map(get)
  const system = document.documentElement.classList
  const onWindows = system.contains('on-windows') || system.contains('on-other')
  const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches

  // made up; as in the apps, only the Mac knows the battery
  const all = onWindows
    ? [
        { id: 'speakers', side: 'Output', icon: 'speaker', name: 'Speakers (Realtek Audio)', volume: '64%' },
        { id: 'headphones', side: 'Output', icon: 'headphones', name: 'Studio Headphones', volume: '35%' },
        { id: 'display', side: 'Output', icon: 'speaker', name: 'Desk Display', volume: 'Muted' },
        { id: 'microphone', side: 'Input', icon: 'microphone', name: 'Microphone Array' },
        { id: 'headset', side: 'Input', icon: 'microphone', name: 'Studio Headphones' },
      ]
    : [
        { id: 'speakers', side: 'Output', icon: 'laptop', name: 'MacBook Pro Speakers', volume: '45%' },
        { id: 'headphones', side: 'Output', icon: 'headphones', name: 'Studio Headphones', battery: '80%', volume: '60%' },
        { id: 'display', side: 'Output', icon: 'speaker', name: 'Desk Display' },
        { id: 'microphone', side: 'Input', icon: 'microphone', name: 'MacBook Pro Microphone' },
        { id: 'headset', side: 'Input', icon: 'microphone', name: 'Studio Headphones', battery: '80%' },
      ]
  const help = get('help')
  const current = { Output: 'speakers', Input: 'microphone' }
  let chosen = 'headphones'

  const icon = (name) => `<svg class="solar" aria-hidden="true" viewBox="0 0 24 24"><use href="#${name}"/></svg>`
  const row = ({ id, side, icon: picture, name, battery, volume }) => {
    const inUse = current[side] === id
    const details = [inUse && 'in use', battery && `battery ${battery}`, volume && `volume ${volume}`].filter(Boolean)
    return `<div class="row" role="option" id="device-${id}" aria-label="${[name, ...details].join(', ')}">
      <span class="tile">${icon(picture)}</span><span class="device">${name}</span>
      ${inUse ? '<span>In use</span>' : ''}${battery ? `<span class="level battery">${icon('battery')}${battery}</span>` : ''}${volume ? `<span class="level">${icon('volume')}${volume}</span>` : ''}</div>`
  }
  const mark = () => {
    const device = all.find(({ id }) => id === chosen)
    for (const option of list.querySelectorAll('.row')) option.setAttribute('aria-selected', option.id === `device-${chosen}`)
    if (device) search.setAttribute('aria-activedescendant', `device-${chosen}`)
    else search.removeAttribute('aria-activedescendant')
    use.hidden = !device
    if (device) use.firstElementChild.textContent = `Use for ${device.side}`
  }
  const render = () => {
    const shown = matching(all, search.value)
    list.innerHTML = ['Output', 'Input'].map((side) => {
      const rows = shown.filter((device) => device.side === side)
      return rows.length ? `<div role="group" aria-labelledby="side-${side}"><div class="side" id="side-${side}">${side}</div>${rows.map(row).join('')}</div>` : ''
    }).join('')
    list.hidden = !shown.length
    none.hidden = !list.hidden
    search.setAttribute('aria-expanded', !list.hidden)
    if (list.hidden) status.textContent = none.textContent = `No device matches “${search.value}”`
    mark()
  }

  let open = true
  // ghost: the demo plays by itself, so screen readers are not told and the focus stays where it is
  let ghost = true
  let paused = reduced
  let visible = false
  let timer, before, tried

  const press = (button) => {
    button.classList.add('down')
    clearTimeout(button.lift)
    button.lift = setTimeout(() => button.classList.remove('down'), 260)
  }
  const update = () => {
    demo.classList.toggle('open', open)
    hotkey.setAttribute('aria-expanded', open && !ghost)
    picker.inert = ghost
    // for browsers without inert
    picker.setAttribute('aria-hidden', ghost)
    search.tabIndex = ghost ? -1 : 0
  }
  const show = () => {
    open = true
    search.value = ''
    chosen = nextAfter(all.filter(({ side }) => side === 'Output'), current.Output).id
    render()
    update()
  }
  const hide = () => {
    open = false
    if (picker.contains(document.activeElement)) {
      const back = before && before !== document.body ? before : hotkey
      back.focus({ preventScroll: true })
    }
    before = null
    update()
  }
  const choose = () => {
    const device = all.find(({ id }) => id === chosen)
    if (!device) return
    const changed = current[device.side] !== device.id
    current[device.side] = device.id
    demo.dataset.now = current.Output
    // light.js answers with a ripple
    if (changed) demo.dataset.switches = +(demo.dataset.switches || 0) + 1
    hide()
    if (!ghost) status.textContent = `${device.side}: ${device.name}, in use.`
  }

  // the next step depends only on what is on screen, so the story can go on from anywhere
  const schedule = () => {
    clearTimeout(timer)
    const running = !paused && visible && !document.hidden && !help.open
    demo.classList.toggle('halt', !running)
    if (running && (ghost || !open)) timer = setTimeout(play, ghost ? 1500 : 12000)
  }
  const play = () => {
    ghost = true
    if (open) {
      press(enter)
      choose()
    } else {
      press(hotkey)
      show()
    }
    schedule()
  }

  // a visitor takes over; what is already open stays open
  const take = (how) => {
    clearTimeout(timer)
    ghost = false
    status.textContent = ''
    update()
    if (tried) return
    tried = true
    window.umami?.track('Try it', { how })
  }
  const toggle = (how) => {
    const adopt = ghost && open
    take(how)
    if (open && !adopt) hide()
    else {
      if (!open) show()
      if (!visible) demo.scrollIntoView({ block: 'center', behavior: reduced ? 'auto' : 'smooth' })
      // on a phone the keyboard would cover the demo
      if (!system.contains('on-phone') && !picker.contains(document.activeElement)) {
        before = document.activeElement
        search.focus({ preventScroll: true })
      }
    }
    schedule()
  }
  const chooseNow = () => {
    choose()
    schedule()
  }
  const how = ({ pointerType }) => (pointerType === 'touch' ? 'tap' : 'click')

  hotkey.addEventListener('click', (event) => {
    press(hotkey)
    toggle(how(event))
  })
  enter.addEventListener('click', (event) => {
    const finish = () => {
      press(enter)
      chooseNow()
    }
    take(how(event))
    if (open) return finish()
    // Return does nothing without the window, so the hotkey comes first
    press(hotkey)
    show()
    timer = setTimeout(finish, reduced ? 0 : 700)
  })
  use.addEventListener('click', chooseNow)

  const pick = ({ target }) => {
    const option = target.closest('.row')
    if (option) chosen = option.id.slice('device-'.length)
    return option
  }
  list.addEventListener('click', (event) => pick(event) && chooseNow())
  list.addEventListener('pointermove', (event) => {
    // only a moved pointer picks a row, as in the app
    if (!ghost && event.pointerType !== 'touch' && (event.movementX || event.movementY) && pick(event)) mark()
  })

  search.addEventListener('input', () => {
    status.textContent = ''
    chosen = matching(all, search.value)[0]?.id
    render()
  })
  // Safari ends an input method's word before its last key, which then only has this code
  const composing = ({ isComposing, keyCode }) => isComposing || keyCode === 229
  search.addEventListener('keydown', (event) => {
    if (composing(event)) return
    if (event.key === 'Enter') {
      if (!event.repeat) chooseNow()
    } else if ((event.key === 'ArrowDown' || event.key === 'ArrowUp') && !(event.shiftKey || event.ctrlKey || event.altKey || event.metaKey)) {
      const shown = matching(all, search.value)
      if (event.key === 'ArrowUp') shown.reverse()
      if (shown.length) chosen = nextAfter(shown, chosen).id
      mark()
    } else return
    event.preventDefault()
  })

  // the page's own keys: the shortcut always, Esc only while a visitor has the window open
  const caps = { Control: 'control', Alt: 'alt', Enter: 'enter' }
  const cap = ({ key, code }) => get(`key-${caps[key] ?? (code === 'KeyO' ? 'o' : '')}`)
  const lift = () => document.querySelectorAll('kbd.down').forEach((key) => key.classList.remove('down'))
  document.addEventListener('keydown', (event) => {
    // a held Enter would press a button, or the link the focus went back to, again and again
    if (event.repeat && event.key === 'Enter') event.preventDefault()
    if (help.open) return
    if (event.key !== 'Enter' || (open && !ghost)) cap(event)?.classList.add('down')
    if (isShortcut(event)) {
      event.preventDefault()
      if (!event.repeat) toggle('shortcut')
    } else if (event.key === 'Escape' && open && !ghost && !composing(event)) {
      event.preventDefault()
      if (search.value) {
        search.value = ''
        search.dispatchEvent(new Event('input'))
      } else {
        hide()
        schedule()
      }
    }
  }, true)
  document.addEventListener('keyup', (event) => cap(event)?.classList.remove('down'), true)
  addEventListener('blur', lift)

  // a swipe is never a click, so scrolling past does not stop the demo
  demo.addEventListener('click', (event) => {
    if (!ghost || event.target.closest('.keys, .pause')) return
    event.stopPropagation()
    take(how(event))
    // the window was inert when it was clicked, so look again
    const target = document.elementFromPoint(event.clientX, event.clientY)
    if (open && !picker.contains(target)) hide()
    else if (open && (pick({ target }) || use.contains(target))) choose()
    else if (open && (target === search || !system.contains('on-phone'))) search.focus({ preventScroll: true })
    schedule()
  }, true)
  // a finger closes the window when it lifts; a swipe ends in pointercancel instead
  for (const type of ['pointerdown', 'pointerup']) {
    document.addEventListener(type, ({ pointerType, target }) => {
      if ((pointerType === 'touch') !== (type === 'pointerup') || ghost || !open || target.closest('#picker, .keys, .pause')) return
      hide()
      schedule()
    })
  }
  picker.addEventListener('focusout', ({ relatedTarget }) => {
    if (ghost || !open || !relatedTarget || relatedTarget.closest('#picker, .keys, .pause')) return
    // the focus has already moved on
    before = null
    hide()
    schedule()
  })

  // sent beside the click, never before it, so a slow Umami cannot hold a download
  for (const link of document.querySelectorAll('[data-track]')) {
    const { track, trackSystem } = link.dataset
    link.addEventListener('click', () => window.umami?.track(track, trackSystem && { system: trackSystem }))
  }

  const showPaused = () => {
    demo.classList.toggle('paused', paused)
    pause.setAttribute('aria-label', paused ? 'Play the demo' : 'Pause the demo')
  }
  pause.addEventListener('click', () => {
    paused = !paused
    if (!paused) ghost = true
    showPaused()
    update()
    schedule()
  })

  picker.classList.toggle('windows-look', onWindows)
  render()
  update()
  showPaused()
  ;[hotkey, enter, pause].forEach((button) => (button.disabled = false))
  document.addEventListener('visibilitychange', () => {
    lift()
    schedule()
  })
  new MutationObserver(schedule).observe(help, { attributeFilter: ['open'] })
  new IntersectionObserver(([entry]) => {
    visible = entry.isIntersecting
    schedule()
  }, { threshold: 0.4 }).observe(demo)
}

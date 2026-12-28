// The demo: Audio Switch's window as a web page. It plays by itself until a visitor uses it.
{
  const get = (id) => document.getElementById(id)
  const [demo, stage, tray, picker, inside, back, search, pane, glide, list, none, hotkey, enter, pause, status] = ['demo', 'stage', 'tray', 'picker', 'inside', 'back', 'search', 'pane', 'glide', 'devices', 'none', 'hotkey', 'return', 'pause', 'status'].map(get)
  const system = document.documentElement.classList
  const onWindows = system.contains('on-windows')
  const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches

  // made-up devices; as in the apps, only the Mac knows the battery
  const outputs = [
    { id: 'speakers', side: 'Output', icon: onWindows ? 'speaker' : 'laptop', name: onWindows ? 'Desktop Speakers' : 'MacBook Speakers', short: 'Speakers', volume: '45%' },
    { id: 'headphones', side: 'Output', icon: 'headphones', name: 'Studio Headphones', short: 'Headphones', battery: onWindows ? undefined : '80%', volume: '60%' },
  ]
  const microphone = { id: 'microphone', side: 'Input', icon: 'microphone', name: onWindows ? 'Desk Microphone' : 'MacBook Microphone' }
  // without a speaker of its own, an app follows the computer
  const apps = [['Spotify', 'default'], ['VLC', 'headphones'], ['Chrome', 'default']].map(([name, output]) => ({ id: name.toLowerCase(), side: 'Apps', name, output }))
  const all = [...outputs, microphone, ...apps]
  const help = get('help')
  const current = { Output: 'speakers', Input: 'microphone' }
  const follow = { id: 'default', side: '', icon: 'volume', name: 'Default', short: 'Default' }
  let chosen = 'headphones'
  // the app a speaker is being chosen for, in the second view
  let app = null
  const rows = () => (app ? [follow, ...outputs] : all)
  const isInUse = ({ id, side }) => (app ? app.output : current[side]) === id

  const icon = (name, size) => `<svg class="solar" aria-hidden="true" width="${size}" height="${size}"><use href="#${name}"/></svg>`
  const ring = (battery) => `<svg class="ring" aria-hidden="true" viewBox="0 0 40 40"><circle cx="20" cy="20" r="18" stroke-opacity=".2"/><circle cx="20" cy="20" r="18" transform="rotate(-90 20 20)" stroke-linecap="round" pathLength="100" stroke-dasharray="${parseInt(battery)} 100"/></svg>`
  const using = '<span class="using"><i class="ping"></i>In use</span>'
  // outputs are large, the microphone and the apps small
  const card = (item) => {
    const { id, side, icon: picture, name, battery = '', volume, output } = item
    const inUse = isInUse(item)
    const set = output && [follow, ...outputs].find((speaker) => speaker.id === output)
    const details = [set && `App, set to ${set.name}`, inUse && 'in use', battery && `battery ${battery}`, volume && `volume ${volume}`].filter(Boolean)
    const option = `role="option" id="device-${id}" aria-label="${[name, ...details].join(', ')}"`
    if (side === 'Apps') return `<div class="low" ${option}><img src="/v4/${id}.webp" width="32" height="32" alt="" decoding="sync"><span class="words"><span class="label">${name}</span><span class="set">${set.short}</span></span></div>`
    if (side === 'Input') return `<div class="low" ${option}><span class="picture">${icon(picture, 22)}</span><span class="words"><span class="label">${name}</span>${inUse ? using : ''}</span></div>`
    return `<div class="card" ${option}>
      <span class="tops"><span class="power"><span class="picture">${battery ? ring(battery) : ''}${icon(picture, 24)}</span>${battery}</span>${inUse ? using : '<span class="enter">↩&#xFE0E;</span>'}</span>
      <span class="words"><span class="label">${name}</span>${volume ? `<svg class="level" height="5"><rect width="${volume}" height="5" rx="2.5"/></svg>` : ''}</span></div>`
  }
  // one shape slides from card to card; after typing it is there at once
  const mark = (slides = true) => {
    const options = [...list.querySelectorAll('[role=option]')]
    const option = options.find(({ id }) => id === `device-${chosen}`)
    for (const other of options) other.setAttribute('aria-selected', other === option)
    glide.hidden = !option
    if (!option) return search.removeAttribute('aria-activedescendant')
    search.setAttribute('aria-activedescendant', option.id)
    glide.classList.toggle('still', !slides)
    glide.style.transform = `translate(${option.offsetLeft}px, ${option.offsetTop}px)`
    glide.style.width = `${option.offsetWidth}px`
    glide.style.height = `${option.offsetHeight}px`
  }
  const signs = { Output: 'speaker', Input: 'microphone', Apps: 'window-sign' }
  const group = (side, items) => {
    const cards = `<div class="cards" role="none" data-side="${side}">${items.map(card).join('')}</div>`
    return side ? `<div role="group" aria-labelledby="side-${side}"><div class="side" id="side-${side}" aria-hidden="true">${icon(signs[side], 15)}${side}</div>${cards}</div>` : cards
  }
  const render = () => {
    const shown = matching(rows(), search.value)
    const sides = Object.keys(signs).map((side) => [side, shown.filter((item) => item.side === side)])
    list.innerHTML = (app ? [['', shown]] : sides).map(([side, items]) => (items.length ? group(side, items) : '')).join('')
    list.hidden = !shown.length
    none.hidden = !list.hidden
    back.hidden = !app
    search.setAttribute('aria-expanded', !list.hidden)
    search.placeholder = app ? app.name : 'Search'
    search.setAttribute('aria-label', app ? `Search speakers for ${app.name}` : 'Search sound devices')
    list.setAttribute('aria-label', app ? `Speakers for ${app.name}` : 'Sound devices')
    if (list.hidden) status.textContent = none.textContent = `Nothing called “${search.value}”`
    mark(false)
  }
  // one view comes for another: a copy of the old one fades from however far it had come
  const swap = () => {
    const { opacity, filter, transform } = getComputedStyle(pane)
    const old = pane.cloneNode(true)
    for (const element of [old, ...old.querySelectorAll('[id]')]) element.removeAttribute('id')
    old.classList.add('leaving')
    old.setAttribute('aria-hidden', true)
    pane.before(old)
    const away = reduced ? { opacity: 0 } : { opacity: 0, filter: 'blur(6px)', transform: 'scale(0.97)' }
    const timing = { duration: reduced ? 150 : 300, easing: 'ease-out' }
    old.animate([{ opacity, filter, transform }, away], timing).onfinish = () => old.remove()
    pane.animate([away, {}], timing)
  }
  // the cards row by row as they stand now, which depends on the search and on the page's width
  const laidOut = () => {
    const lines = []
    let top
    for (const { id, offsetTop } of list.querySelectorAll('[role=option]')) {
      if (offsetTop !== top) lines.push([])
      top = offsetTop
      lines.at(-1).push({ id: id.slice('device-'.length) })
    }
    return lines
  }

  let open = true
  // ghost: the demo plays by itself, so screen readers are not told and the focus stays where it is
  let ghost = true
  let paused = reduced
  let visible = false
  let appNext = false
  let timer, before, tried
  // the second half of a double click was for the view before
  let turned = 0
  const tooSoon = () => performance.now() - turned < 400

  const press = (button) => {
    button.classList.add('down')
    clearTimeout(button.lift)
    button.lift = setTimeout(() => button.classList.remove('down'), 260)
  }
  const update = () => {
    demo.classList.toggle('open', open)
    for (const button of [hotkey, tray]) button.setAttribute('aria-expanded', open && !ghost)
    picker.inert = ghost
    // for browsers without inert
    picker.setAttribute('aria-hidden', ghost)
    search.tabIndex = ghost ? -1 : 0
  }
  const show = () => {
    open = true
    app = null
    search.value = ''
    chosen = nextAfter(outputs, current.Output).id
    render()
    update()
  }
  // the speakers for an app, or with none the first view again
  const view = (next) => {
    turned = performance.now()
    const from = app
    swap()
    app = next
    search.value = ''
    chosen = app ? rows().find((item) => !isInUse(item)).id : from.id
    if (!ghost) status.textContent = app ? `Speaker for ${app.name}` : ''
    render()
    if (!ghost && !system.contains('on-phone')) search.focus({ preventScroll: true })
  }
  const hide = () => {
    open = false
    const focused = picker.contains(document.activeElement)
    // first, because the open window can hide the icon the focus goes back to
    update()
    if (focused) {
      const last = before && before !== document.body ? before : hotkey
      last.focus({ preventScroll: true })
    }
    before = null
  }
  const choose = () => {
    const item = rows().find(({ id }) => id === chosen)
    if (!item) return
    if (item.side === 'Apps') return view(item)
    // the demo takes turns: an app, then the whole computer
    appNext = !app
    const what = app ? app.name : item.side
    if (app) {
      // the window stays, to show the app's new speaker
      app.output = item.id
      view(null)
      chosen = nextAfter(outputs, current.Output).id
      mark()
    } else {
      current[item.side] = item.id
      document.documentElement.dataset.now = current.Output
      hide()
    }
    if (!ghost) status.textContent = `${what}: ${item.name}, in use.`
  }

  // the next step depends only on what is on screen, so the story can go on from anywhere
  const schedule = (wait = 1300) => {
    clearTimeout(timer)
    const running = !paused && visible && !document.hidden && !help.open
    demo.classList.toggle('halt', !running)
    if (running && (ghost || !open)) timer = setTimeout(play, ghost ? wait : 12000)
  }
  const play = () => {
    ghost = true
    if (!open) {
      press(hotkey)
      show()
      return schedule()
    }
    const goal = app ? (app.output === 'default' ? 'headphones' : 'default') : appNext ? 'vlc' : chosen
    if (chosen !== goal) {
      chosen = nextAfter(rows(), chosen).id
      mark()
      return schedule(chosen === goal ? 700 : 260)
    }
    press(enter)
    choose()
    // closed: time to look at the room
    schedule(open ? 1000 : 2200)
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
  tray.addEventListener('click', (event) => toggle(how(event)))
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
  back.addEventListener('click', () => tooSoon() || view(null))

  const pick = ({ target }) => {
    const option = target.closest('[role=option]')
    if (option) chosen = option.id.slice('device-'.length)
    return option
  }
  list.addEventListener('click', (event) => !tooSoon() && pick(event) && chooseNow())
  list.addEventListener('pointermove', (event) => {
    // only a moved pointer picks a row, as in the app
    if (!ghost && event.pointerType !== 'touch' && (event.movementX || event.movementY) && pick(event)) mark()
  })

  search.addEventListener('input', () => {
    status.textContent = ''
    chosen = matching(rows(), search.value)[0]?.id
    render()
  })
  // Safari ends an input method's word before its last key, which then only has this code
  const composing = ({ isComposing, keyCode }) => isComposing || keyCode === 229
  search.addEventListener('keydown', (event) => {
    if (composing(event)) return
    if (event.key === 'Enter') {
      if (!event.repeat) chooseNow()
    } else if (/^Arrow/.test(event.key) && !(event.shiftKey || event.ctrlKey || event.altKey || event.metaKey)) {
      if (chosen) chosen = moveIn(laidOut(), chosen, event.key).id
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
    } else if ((event.key === 'Escape' || (event.key === 'Backspace' && app && event.target === search && !search.value)) && open && !ghost && !composing(event)) {
      event.preventDefault()
      if (search.value) {
        search.value = ''
        search.dispatchEvent(new Event('input'))
      } else if (app) {
        // a key still held down was for the search it has just emptied
        if (!event.repeat) view(null)
      } else {
        hide()
        schedule()
      }
    }
  }, true)
  document.addEventListener('keyup', (event) => cap(event)?.classList.remove('down'), true)
  addEventListener('blur', lift)

  // a swipe is never a click, so scrolling past does not stop the demo
  stage.addEventListener('click', (event) => {
    // the icon opens a closed window itself, and to a keyboard this one is still closed
    if (!ghost || (tray.contains(event.target) && (!open || !event.detail))) return
    event.stopPropagation()
    take(how(event))
    // the window was inert when it was clicked, so look again
    const target = document.elementFromPoint(event.clientX, event.clientY)
    if (open && !picker.contains(target)) hide()
    else if (open && back.contains(target)) view(null)
    else if (open && pick({ target })) choose()
    else if (open && (target === search || !system.contains('on-phone'))) search.focus({ preventScroll: true })
    schedule()
  }, true)
  const ours = '#picker, #tray, .keys'
  // a finger closes the window when it lifts; a swipe ends in pointercancel instead
  for (const type of ['pointerdown', 'pointerup']) {
    document.addEventListener(type, ({ pointerType, target }) => {
      if ((pointerType === 'touch') !== (type === 'pointerup') || ghost || !open || tooSoon() || target.closest(ours)) return
      hide()
      schedule()
    })
  }
  picker.addEventListener('focusout', ({ relatedTarget }) => {
    if (ghost || !open || !relatedTarget || relatedTarget.closest(ours)) return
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
    // the rings further down stop too
    system.toggle('paused', paused)
    pause.classList.toggle('paused', paused)
    pause.setAttribute('aria-label', paused ? 'Play the demo' : 'Pause the demo')
  }
  pause.addEventListener('click', () => {
    paused = !paused
    if (!paused) ghost = true
    showPaused()
    update()
    schedule()
  })

  // the window is as high as what is in it, and springs there when that changes
  new ResizeObserver(() => {
    picker.style.setProperty('--tall', `${inside.offsetHeight}px`)
    mark(false)
  }).observe(inside)
  render()
  update()
  showPaused()
  ;[hotkey, tray, enter, pause].forEach((button) => (button.disabled = false))
  document.addEventListener('visibilitychange', () => {
    lift()
    schedule()
  })
  new MutationObserver(() => schedule()).observe(help, { attributeFilter: ['open'] })
  new IntersectionObserver(([entry]) => {
    visible = entry.isIntersecting
    schedule()
  }, { threshold: 0.3 }).observe(stage)

  // the two rooms, which know nothing of the window above
  for (const button of document.querySelectorAll('.move')) {
    const place = () => {
      const { room } = button.closest('.room').dataset
      button.setAttribute('aria-label', `Move ${button.textContent} to ${outputs.find(({ id }) => id !== room).name}`)
      return outputs.find(({ id }) => id === room).name
    }
    place()
    button.disabled = false
    button.addEventListener('click', () => {
      const from = button.closest('.room')
      const to = document.querySelector(`.rooms .room:not([data-room=${from.dataset.room}])`)
      to.querySelector('.apps').append(button)
      for (const room of [from, to]) room.querySelector('.device').classList.toggle('off', !room.querySelector('.move'))
      status.textContent = `${button.textContent}: ${place()}`
      // a button that moves in the page loses the focus
      button.focus({ preventScroll: true })
    })
  }
  const mics = document.querySelectorAll('#mics button')
  for (const mic of mics) {
    mic.disabled = false
    mic.addEventListener('click', () => mics.forEach((other) => other.setAttribute('aria-pressed', other === mic)))
  }
}

// The demo: Audio Switch's window as a web page. It plays by itself until a visitor uses it.
{
  const get = (id) => document.getElementById(id)
  const [demo, picker, search, list, none, use, hotkey, enter, pause, status, apart, note] = ['demo', 'picker', 'search', 'devices', 'none', 'use', 'hotkey', 'return', 'pause', 'status', 'apart', 'note'].map(get)
  const system = document.documentElement.classList
  const onWindows = system.contains('on-windows') || system.contains('on-other')
  const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches

  // made up; as in the apps, only the Mac knows the battery
  const all = onWindows
    ? [
        { id: 'speakers', side: 'Output', icon: 'speaker', name: 'Speakers (Realtek Audio)', volume: '64%' },
        { id: 'headphones', side: 'Output', icon: 'headphones', name: 'Studio Headphones', volume: '35%' },
        { id: 'microphone', side: 'Input', icon: 'microphone', name: 'Microphone Array' },
      ]
    : [
        { id: 'speakers', side: 'Output', icon: 'laptop', name: 'MacBook Pro Speakers', volume: '45%' },
        { id: 'headphones', side: 'Output', icon: 'headphones', name: 'Studio Headphones', battery: '80%', volume: '60%' },
        { id: 'microphone', side: 'Input', icon: 'microphone', name: 'MacBook Pro Microphone' },
      ]
  // without a speaker of its own, an app follows the computer
  all.push(...['Chrome', 'Racing Game', 'Spotify'].map((name) => ({ id: name.replace(' ', '-'), side: 'Apps', icon: 'app', name, output: 'default' })))
  const help = get('help')
  const current = { Output: 'speakers', Input: 'microphone' }
  const outputs = all.filter(({ side }) => side === 'Output')
  const follow = { id: 'default', side: '', icon: 'speaker', name: 'Default' }
  let chosen = 'headphones'
  // the app a speaker is being chosen for, in the second view
  let app = null
  const rows = () => (app ? [follow, ...outputs] : all)
  const isInUse = ({ id, side }) => (app ? app.output : current[side]) === id

  const icon = (name) => `<svg class="solar" aria-hidden="true" viewBox="0 0 24 24"><use href="#${name}"/></svg>`
  const row = (item) => {
    const { id, side, icon: picture, name, battery, volume, output } = item
    const inUse = isInUse(item)
    const set = output && [follow, ...outputs].find((speaker) => speaker.id === output).name
    const details = [set && `App, set to ${set}`, inUse && 'in use', battery && `battery ${battery}`, volume && `volume ${volume}`].filter(Boolean)
    return `<div class="row" role="option" id="device-${id}" aria-label="${[name, ...details].join(', ')}">
      <span class="tile">${icon(picture)}</span><span class="device">${name}</span>
      ${set ? `<span class="set">${set}</span>` : ''}${inUse ? '<span>In use</span>' : ''}${battery ? `<span class="level battery">${icon('battery')}${battery}</span>` : ''}${volume ? `<span class="level">${icon('volume')}${volume}</span>` : ''}</div>`
  }
  const mark = () => {
    const item = rows().find(({ id }) => id === chosen)
    for (const option of list.querySelectorAll('.row')) option.setAttribute('aria-selected', option.id === `device-${chosen}`)
    if (item) search.setAttribute('aria-activedescendant', `device-${chosen}`)
    else search.removeAttribute('aria-activedescendant')
    use.hidden = !item
    if (item) use.firstElementChild.textContent = item.side === 'Apps' ? 'Choose speaker' : `Use for ${app ? app.name : item.side}`
  }
  const render = () => {
    const shown = matching(rows(), search.value)
    const sections = app ? [[app.name, shown]] : ['Output', 'Input', 'Apps'].map((side) => [side, shown.filter((item) => item.side === side)])
    list.innerHTML = sections.map(([title, items], n) => items.length ? `<div role="group" aria-labelledby="side-${n}"><div class="side" id="side-${n}">${title}</div>${items.map(row).join('')}</div>` : '').join('')
    list.hidden = !shown.length
    none.hidden = !list.hidden
    search.setAttribute('aria-expanded', !list.hidden)
    search.placeholder = app ? 'Search speakers…' : 'Search sound devices…'
    search.setAttribute('aria-label', app ? `Search speakers for ${app.name}` : 'Search sound devices')
    list.setAttribute('aria-label', app ? `Speakers for ${app.name}` : 'Sound devices')
    note.hidden = !app
    if (list.hidden) status.textContent = none.textContent = `No device${app ? '' : ' or app'} matches “${search.value}”`
    mark()
  }

  let open = true
  // ghost: the demo plays by itself, so screen readers are not told and the focus stays where it is
  let ghost = true
  let paused = reduced
  let visible = false
  let appNext = true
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
    app = null
    search.value = ''
    chosen = nextAfter(outputs, current.Output).id
    render()
    update()
  }
  // the speakers for an app, or with none the first view again
  const view = (next) => {
    const from = app
    app = next
    search.value = ''
    chosen = app ? rows().find((item) => !isInUse(item)).id : from.id
    if (!ghost) status.textContent = app ? `Speaker for ${app.name}.${onWindows ? ` ${note.textContent}` : ''}` : ''
    render()
    if (!ghost && !system.contains('on-phone')) search.focus({ preventScroll: true })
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
    const item = rows().find(({ id }) => id === chosen)
    if (!item) return
    if (item.side === 'Apps') return view(item)
    const changed = !isInUse(item)
    if (app) app.output = item.id
    else current[item.side] = item.id
    // the demo takes turns: an app, then the whole computer
    appNext = !app
    demo.dataset.now = current.Output
    apart.innerHTML = all.filter(({ output }) => output && output !== 'default' && output !== current.Output)
      .map(({ name, output }) => `<span>${icon(outputs.find(({ id }) => id === output).icon)}${name}</span>`).join('')
    // light.js answers with a ripple
    if (changed) demo.dataset.switches = +(demo.dataset.switches || 0) + 1
    hide()
    if (!ghost) status.textContent = `${app ? app.name : item.side}: ${item.name}, in use.`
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
    const goal = app ? (app.output === 'default' ? 'headphones' : 'default') : appNext ? 'Racing-Game' : chosen
    if (chosen !== goal) {
      chosen = nextAfter(rows(), chosen).id
      mark()
      return schedule(chosen === goal ? 700 : 260)
    }
    press(enter)
    choose()
    // still open: the second view, with little to read
    schedule(open ? 1000 : 1300)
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
    chosen = matching(rows(), search.value)[0]?.id
    render()
  })
  // Safari ends an input method's word before its last key, which then only has this code
  const composing = ({ isComposing, keyCode }) => isComposing || keyCode === 229
  search.addEventListener('keydown', (event) => {
    if (composing(event)) return
    if (event.key === 'Enter') {
      if (!event.repeat) chooseNow()
    } else if ((event.key === 'ArrowDown' || event.key === 'ArrowUp') && !(event.shiftKey || event.ctrlKey || event.altKey || event.metaKey)) {
      const shown = matching(rows(), search.value)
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
  note.textContent = onWindows ? 'If the sound stays put, restart the app.' : 'Esc goes back'
  // a phone has no Esc
  if (!onWindows) note.addEventListener('click', () => view(null))
  render()
  update()
  showPaused()
  ;[hotkey, enter, pause].forEach((button) => (button.disabled = false))
  document.addEventListener('visibilitychange', () => {
    lift()
    schedule()
  })
  new MutationObserver(() => schedule()).observe(help, { attributeFilter: ['open'] })
  new IntersectionObserver(([entry]) => {
    visible = entry.isIntersecting
    schedule()
  }, { threshold: 0.4 }).observe(demo)
}

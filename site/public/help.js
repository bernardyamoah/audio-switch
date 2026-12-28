// The first-opening help: a dialog that acts out each system's own steps, a beat at a time.
{
  const help = document.getElementById('help')
  const scene = help.querySelector('.acts')
  const cursor = help.querySelector('.cursor')
  const toggle = help.querySelector('.pause')
  const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches

  // what is on screen, the step it belongs to; still: the step's picture without motion
  const stories = {
    mac: [
      { act: 'desk', step: 0 },
      { act: 'blocked', step: 0, still: true },
      { act: 'settings', step: 1, still: true },
      { act: 'confirm', step: 2 },
      { act: 'password', step: 2, still: true },
    ],
    windows: [
      { act: 'desk', step: 0 },
      { act: 'protected', step: 0, still: true },
      { act: 'more', step: 1, still: true },
    ],
  }
  let system = document.documentElement.classList.contains('on-windows') ? 'windows' : 'mac'
  let beat = 0
  let paused = reduced
  let timers = []

  const later = (wait, then) => timers.push(setTimeout(then, wait))
  const stop = () => {
    timers.forEach(clearTimeout)
    timers = []
  }
  const show = () => {
    stop()
    const { act, step } = stories[system][beat]
    help.querySelectorAll('.pressed').forEach((element) => element.classList.remove('pressed'))
    for (const element of scene.querySelectorAll('.act')) element.classList.toggle('shown', element.dataset.act === act && (element.dataset.for ?? system) === system)
    for (const list of help.querySelectorAll('ol')) {
      list.hidden = list.dataset.for !== system
      ;[...list.children].forEach((item, i) => (i === step ? item.firstElementChild.setAttribute('aria-current', 'step') : item.firstElementChild.removeAttribute('aria-current')))
    }
    const target = scene.querySelector('.shown [data-press]')
    const point = () => {
      const [on, box] = [target, scene].map((element) => element.getBoundingClientRect())
      cursor.style.transform = `translate(${on.left - box.left + on.width * 0.6}px, ${on.top - box.top + on.height * 0.6}px)`
    }
    if (paused) {
      point()
      target.classList.add('pressed')
      return
    }
    later(700, point)
    later(1900, () => target.classList.add('pressed'))
    later(2600, () => {
      beat = (beat + 1) % stories[system].length
      show()
    })
  }
  const start = (name) => {
    system = name
    beat = paused ? stories[system].findIndex(({ still }) => still) : 0
    for (const button of help.querySelectorAll('[data-system]')) button.setAttribute('aria-pressed', button.dataset.system === system)
    show()
  }
  const showPaused = () => {
    toggle.classList.toggle('paused', paused)
    toggle.setAttribute('aria-label', paused ? 'Play the steps' : 'Pause the steps')
  }

  document.getElementById('help-open').addEventListener('click', () => {
    help.showModal()
    start(system)
    window.umami?.track('Help', { system: system === 'mac' ? 'Mac' : 'Windows' })
  })
  help.addEventListener('click', ({ target }) => {
    const button = target.closest('button')
    // the dialog itself is only hit beside its content
    if (target === help || button?.classList.contains('close')) help.close()
    else if (button?.dataset.system) start(button.dataset.system)
    else if (button?.dataset.step) {
      beat = stories[system].findIndex(({ step, still }) => step === +button.dataset.step && (still || !paused))
      show()
    } else if (button === toggle) {
      paused = !paused
      showPaused()
      show()
    }
  })
  help.addEventListener('close', stop)
  addEventListener('resize', () => help.open && show())
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) stop()
    else if (help.open) show()
  })
  showPaused()
}

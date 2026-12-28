// The dots behind the first screen and the end of the page: waves that beat from the device in use.
{
  const root = document.documentElement
  const help = document.getElementById('help')
  const footer = document.querySelector('footer')
  const dark = matchMedia('(prefers-color-scheme: dark)')
  const still = matchMedia('(prefers-reduced-motion: reduce)')
  const onScreen = new Set()
  // 0 beside the speakers, 1 beside the headphones
  let side = 0
  let time = 0
  let last = 0
  let frame

  const paint = (canvas) => {
    const { clientWidth: width, clientHeight: height } = canvas
    const ratio = Math.min(devicePixelRatio, 2)
    // a new size also clears it
    canvas.width = Math.round(width * ratio)
    canvas.height = Math.round(height * ratio)
    const context = canvas.getContext('2d')
    context.scale(ratio, ratio)
    const area = { width, height, footer: canvas.matches('.low-dots') && footer.offsetHeight }
    const small = width <= 760
    const gap = small ? 10 : 12
    const [from, to] = dark.matches ? [[255, 116, 51], [126, 217, 196]] : [[255, 106, 38], [30, 160, 134]]
    const colour = from.map((value, at) => Math.round(value + (to[at] - value) * side))
    const deviceX = width / 2 + (Math.min(width, 1200) - 48) * (side * 0.54 - 0.27)
    const deviceY = area.footer ? height - 360 : small ? 720 : 700
    // eight strengths, so eight fills and not one for each dot
    const levels = Array.from({ length: 8 }, () => new Path2D())
    for (let y = gap / 2; y < height; y += gap) {
      for (let x = (width % gap) / 2; x < width; x += gap) {
        const clear = clearAt(area, x, y)
        if (!clear) continue
        const far = Math.hypot(x - deviceX, y - deviceY)
        const beat = (0.5 + 0.5 * Math.sin(far * (small ? 0.034 : 0.024) - time * 2.1 + 0.5 * Math.sin(x * 0.011 + time * 0.4))) ** 3
        const strength = (0.1 + 0.9 * beat) * clear * soft(small ? 760 : 1250, 160, far)
        if (strength < 0.02) continue
        const radius = 0.6 + strength * (small ? 2 : 2.6)
        const level = levels[Math.min(7, Math.floor(strength * 8))]
        level.moveTo(x + radius, y)
        level.arc(x, y, radius, 0, 7)
      }
    }
    levels.forEach((level, at) => {
      context.fillStyle = `rgba(${colour}, ${0.14 + at * 0.115})`
      context.fill(level)
    })
  }

  const wave = (now) => {
    frame = 0
    const goal = root.dataset.now === 'headphones' ? 1 : 0
    const quiet = still.matches || root.classList.contains('paused') || help.open
    if (!quiet && onScreen.size) wake()
    // 30 pictures a second are enough
    if (!quiet && now - last < 32) return
    const step = Math.min(now - last, 60) / 1000
    last = now
    if (!quiet) time += step
    side = quiet ? goal : side + (goal - side) * Math.min(1, step * 5)
    onScreen.forEach(paint)
  }
  // a browser asks for no frames in a hidden tab
  const wake = () => (frame ||= requestAnimationFrame(wave))

  const sight = new IntersectionObserver((entries) => {
    for (const { target, isIntersecting } of entries) onScreen[isIntersecting ? 'add' : 'delete'](target)
    wake()
  })
  const size = new ResizeObserver(wake)
  for (const canvas of document.querySelectorAll('.dots')) {
    sight.observe(canvas)
    size.observe(canvas)
  }
  const changes = new MutationObserver(wake)
  changes.observe(root, { attributeFilter: ['class', 'data-now'] })
  changes.observe(help, { attributeFilter: ['open'] })
  dark.addEventListener('change', wake)
  still.addEventListener('change', wake)
}

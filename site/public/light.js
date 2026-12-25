// The light behind the window: slow bands that move like a sound wave, and one ripple when the device changes.
// picker.js marks the stage with .halt while nothing should move.
{
  const stage = document.getElementById('demo')
  const canvas = document.getElementById('light')
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches

  const vertex = 'attribute vec2 at; void main() { gl_Position = vec4(at, 0., 1.); }'
  const fragment = `
    precision highp float;
    uniform vec2 size;
    uniform float time, since;
    const vec3 ground = vec3(11., 12., 15.) / 255.;
    const vec3 ember = vec3(.40, .15, .04), glow = vec3(1., .69, .36);

    // a fold catches the light on its upper edge and lets it fall away below
    float fold(float d) { return d > 0. ? exp(-d * 13.) : exp(d * 2.7); }

    void main() {
      vec2 at = gl_FragCoord.xy / size * 2. - 1.;
      vec2 p = vec2(at.x * size.x / size.y, at.y);
      float reach = length(p * vec2(.8, 1.));

      // the ripple is a ring that widens and dies away
      float r = (reach - .25 - since * 1.15) * 3.6;
      float ring = exp(-r * r) * exp(-since * 1.1) * smoothstep(0., .15, since);

      float light = 0.;
      for (int i = 0; i < 4; i++) {
        float n = float(i);
        // each band is a carrier wave inside a slower swell, as in a drawing of a sound
        float swell = .16 + .15 * sin(p.x * .9 - time * .23 + n * 1.9);
        float wave = swell * sin(p.x * (1.7 + n * .23) + time * (.34 - n * .05) + n * 1.3);
        float middle = .52 - n * .34;
        float d = p.y - middle - wave - ring * .22 * sin(reach * 9. - since * 8.);
        light += fold(d) * (.62 + .38 * sin(time * .19 + n * 2.1 + p.x * .8));
      }
      light = light * .58 + ring * .4;

      vec2 edge = 1. - smoothstep(vec2(.62, .2), vec2(1.), abs(at));
      light *= edge.x * edge.y;
      vec3 color = ground + mix(ember, glow, smoothstep(.1, 1.1, light)) * light * .8;

      // less than one shade of noise, against banding
      float noise = fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453);
      gl_FragColor = vec4(color + (noise - .5) * 1.5 / 255., 1.);
    }`

  const never = 99
  let gl, uniforms, frame
  let time = 8, since = never, last = 0
  let switches = stage.dataset.switches

  const start = () => {
    // a computer that would draw this without its graphics chip keeps the CSS gradient
    gl = canvas.getContext('webgl', { alpha: false, antialias: false, depth: false, powerPreference: 'low-power', failIfMajorPerformanceCaveat: true })
    if (!gl) return
    const program = gl.createProgram()
    for (const [type, source] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]]) {
      const shader = gl.createShader(type)
      gl.shaderSource(shader, source)
      gl.compileShader(shader)
      gl.attachShader(program, shader)
    }
    gl.linkProgram(program)
    // the CSS gradient underneath stays
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return void (gl = null)
    gl.useProgram(program)
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer())
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW)
    const at = gl.getAttribLocation(program, 'at')
    gl.enableVertexAttribArray(at)
    gl.vertexAttribPointer(at, 2, gl.FLOAT, false, 0, 0)
    uniforms = ['size', 'time', 'since'].map((name) => gl.getUniformLocation(program, name))
    resize()
    stage.classList.add('lit')
    run()
  }

  const draw = () => {
    gl.uniform2f(uniforms[0], canvas.width, canvas.height)
    gl.uniform1f(uniforms[1], time)
    gl.uniform1f(uniforms[2], since)
    gl.drawArrays(gl.TRIANGLES, 0, 3)
  }
  // soft light needs no more than half a pixel for each CSS pixel
  const resize = () => {
    if (!gl) return
    canvas.width = Math.ceil(canvas.clientWidth / 2)
    canvas.height = Math.ceil(canvas.clientHeight / 2)
    gl.viewport(0, 0, canvas.width, canvas.height)
    draw()
  }

  const tick = (at) => {
    frame = requestAnimationFrame(tick)
    // about 30 frames a second
    if (at - last < 30) return
    const passed = Math.min(at - last, 60) / 1000
    last = at
    time += passed
    since = Math.min(since + passed, never)
    draw()
  }
  const run = () => {
    cancelAnimationFrame(frame)
    if (gl && !still && !stage.classList.contains('halt')) frame = requestAnimationFrame(tick)
  }

  new MutationObserver(() => {
    if (stage.dataset.switches !== switches) {
      switches = stage.dataset.switches
      since = 0
    }
    run()
  }).observe(stage, { attributeFilter: ['class', 'data-switches'] })
  new ResizeObserver(resize).observe(canvas)
  canvas.addEventListener('webglcontextlost', (event) => {
    event.preventDefault()
    cancelAnimationFrame(frame)
    gl = null
    stage.classList.remove('lit')
  })
  canvas.addEventListener('webglcontextrestored', start)
  start()
}

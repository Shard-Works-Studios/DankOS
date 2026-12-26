const MESH_VS = `#version 300 es
precision highp float;
layout(location = 0) in vec3 aPos;
layout(location = 1) in vec3 aNorm;
layout(location = 2) in vec3 aCol;
uniform mat4 uProj;
uniform mat4 uView;
out vec3 vNorm;
out vec3 vCol;
out vec3 vWorld;
void main() {
  vWorld = aPos;
  vNorm = aNorm;
  vCol = aCol;
  gl_Position = uProj * uView * vec4(aPos, 1.0);
}`

const MESH_FS = `#version 300 es
precision highp float;
in vec3 vNorm;
in vec3 vCol;
in vec3 vWorld;
uniform vec3 uCamPos;
uniform float uWire;
out vec4 outColor;
void main() {
  if (uWire > 0.5) {
    outColor = vec4(0.91, 0.64, 0.23, 0.34);
    return;
  }
  vec3 n = normalize(vNorm);
  vec3 keyDir = normalize(vec3(0.45, 0.72, 0.54));
  vec3 fillDir = normalize(vec3(-0.6, 0.3, -0.45));
  vec3 viewDir = normalize(uCamPos - vWorld);
  float ndl = max(dot(n, keyDir), 0.0);
  float fill = max(dot(n, fillDir), 0.0);
  float hemi = 0.5 + 0.5 * n.y;
  float rim = pow(1.0 - max(dot(n, viewDir), 0.0), 3.0) * 0.14;
  float shade = 0.66 + 0.30 * ndl + 0.10 * fill + 0.06 * hemi;
  vec3 col = vCol * shade + vec3(0.95, 0.96, 1.0) * rim;
  outColor = vec4(clamp(col, 0.0, 1.0), 1.0);
}`

const LINE_VS = `#version 300 es
precision highp float;
layout(location = 0) in vec3 aPos;
layout(location = 1) in vec3 aCol;
uniform mat4 uProj;
uniform mat4 uView;
uniform float uPointSize;
out vec3 vCol;
void main() {
  vCol = aCol;
  gl_Position = uProj * uView * vec4(aPos, 1.0);
  gl_PointSize = uPointSize;
}`

const LINE_FS = `#version 300 es
precision highp float;
in vec3 vCol;
uniform float uAlpha;
uniform float uRound;
out vec4 outColor;
void main() {
  if (uRound > 0.5) {
    vec2 c = gl_PointCoord - vec2(0.5);
    float r = length(c);
    if (r > 0.5) discard;
    float edge = smoothstep(0.5, 0.34, r);
    outColor = vec4(vCol, uAlpha * edge);
    return;
  }
  outColor = vec4(vCol, uAlpha);
}`

function compileShader(gl, type, src) {
  const s = gl.createShader(type)
  gl.shaderSource(s, src)
  gl.compileShader(s)
  if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(s))
  return s
}

function createProgram(gl, vs, fs) {
  const p = gl.createProgram()
  gl.attachShader(p, compileShader(gl, gl.VERTEX_SHADER, vs))
  gl.attachShader(p, compileShader(gl, gl.FRAGMENT_SHADER, fs))
  gl.linkProgram(p)
  if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(p))
  return p
}

function perspective(fovRad, aspect, near, far) {
  const f = 1 / Math.tan(fovRad / 2)
  const nf = 1 / (near - far)
  return new Float32Array([
    f / aspect, 0, 0, 0,
    0, f, 0, 0,
    0, 0, (far + near) * nf, -1,
    0, 0, 2 * far * near * nf, 0
  ])
}

function lookAt(eye, target, up) {
  let zx = eye[0] - target[0], zy = eye[1] - target[1], zz = eye[2] - target[2]
  let zl = Math.hypot(zx, zy, zz) || 1
  zx /= zl; zy /= zl; zz /= zl
  let xx = up[1] * zz - up[2] * zy
  let xy = up[2] * zx - up[0] * zz
  let xz = up[0] * zy - up[1] * zx
  let xl = Math.hypot(xx, xy, xz) || 1
  xx /= xl; xy /= xl; xz /= xl
  const yx = zy * xz - zz * xy
  const yy = zz * xx - zx * xz
  const yz = zx * xy - zy * xx
  return new Float32Array([
    xx, yx, zx, 0,
    xy, yy, zy, 0,
    xz, yz, zz, 0,
    -(xx * eye[0] + xy * eye[1] + xz * eye[2]),
    -(yx * eye[0] + yy * eye[1] + yz * eye[2]),
    -(zx * eye[0] + zy * eye[1] + zz * eye[2]),
    1
  ])
}

function computeSmoothNormals(v, ix) {
  const n = new Float32Array(v.length)
  for (let i = 0; i < ix.length; i += 3) {
    const a = ix[i] * 3, b = ix[i + 1] * 3, c = ix[i + 2] * 3
    const ux = v[b] - v[a], uy = v[b + 1] - v[a + 1], uz = v[b + 2] - v[a + 2]
    const vx = v[c] - v[a], vy = v[c + 1] - v[a + 1], vz = v[c + 2] - v[a + 2]
    const nx = uy * vz - uz * vy
    const ny = uz * vx - ux * vz
    const nz = ux * vy - uy * vx
    n[a] += nx; n[a + 1] += ny; n[a + 2] += nz
    n[b] += nx; n[b + 1] += ny; n[b + 2] += nz
    n[c] += nx; n[c + 1] += ny; n[c + 2] += nz
  }
  for (let i = 0; i < n.length; i += 3) {
    const len = Math.hypot(n[i], n[i + 1], n[i + 2])
    if (len > 1e-8) { n[i] /= len; n[i + 1] /= len; n[i + 2] /= len }
    else { n[i] = 0; n[i + 1] = 1; n[i + 2] = 0 }
  }
  return n
}

export class StudioViewport {
  constructor(canvas) {
    this.canvas = canvas
    this.gl = canvas.getContext('webgl2', { antialias: true, alpha: true, preserveDrawingBuffer: true })
    if (!this.gl) throw Error('WebGL2 unavailable')

    const gl = this.gl
    this.meshProg = createProgram(gl, MESH_VS, MESH_FS)
    this.lineProg = createProgram(gl, LINE_VS, LINE_FS)

    this.meshVao = gl.createVertexArray()
    this.meshBuf = gl.createBuffer()
    this.meshCount = 0

    this.wireVao = gl.createVertexArray()
    this.wireBuf = gl.createBuffer()
    this.wireCount = 0

    this.gridVao = gl.createVertexArray()
    this.gridBuf = gl.createBuffer()
    this.gridCount = 0

    this.boneVao = gl.createVertexArray()
    this.boneBuf = gl.createBuffer()
    this.boneCount = 0

    this.jointVao = gl.createVertexArray()
    this.jointBuf = gl.createBuffer()
    this.jointCount = 0

    this.yaw = 0.48
    this.pitch = 0.14
    this.distance = 175
    this.target = [0, 0, 0]
    this.bounds = { min: [-25, -50, -25], max: [25, 50, 25] }

    this.showWire = false
    this.showBones = true
    this.spin = false

    this.dragging = false
    this.panning = false
    this.lastX = 0
    this.lastY = 0
    this.lastFrame = performance.now()

    this.buildGrid(-50, 120, 12)
    this.bindInput()
    this.resize()
    window.addEventListener('resize', () => this.resize())
    requestAnimationFrame(t => this.loop(t))
  }

  resize() {
    const dpr = Math.min(window.devicePixelRatio || 1, 2)
    const rect = this.canvas.getBoundingClientRect()
    const w = Math.max(1, Math.round(rect.width * dpr))
    const h = Math.max(1, Math.round(rect.height * dpr))
    if (this.canvas.width !== w || this.canvas.height !== h) {
      this.canvas.width = w
      this.canvas.height = h
    }
    this.gl.viewport(0, 0, w, h)
  }

  bindInput() {
    this.canvas.addEventListener('mousedown', e => {
      this.dragging = true
      this.panning = e.shiftKey || e.button === 1 || e.button === 2
      this.lastX = e.clientX
      this.lastY = e.clientY
    })
    window.addEventListener('mouseup', () => { this.dragging = false; this.panning = false })
    window.addEventListener('mousemove', e => {
      if (!this.dragging) return
      const dx = e.clientX - this.lastX
      const dy = e.clientY - this.lastY
      this.lastX = e.clientX
      this.lastY = e.clientY
      if (this.panning) {
        const s = this.distance * 0.0014
        const cosY = Math.cos(this.yaw)
        const sinY = Math.sin(this.yaw)
        this.target[0] -= dx * cosY * s
        this.target[2] += dx * sinY * s
        this.target[1] += dy * s
      } else {
        this.yaw -= dx * 0.0085
        this.pitch = Math.max(-1.35, Math.min(1.35, this.pitch + dy * 0.007))
      }
    })
    this.canvas.addEventListener('wheel', e => {
      e.preventDefault()
      const factor = Math.exp(e.deltaY * 0.0012)
      this.distance = Math.max(35, Math.min(600, this.distance * factor))
    }, { passive: false })
    this.canvas.addEventListener('contextmenu', e => e.preventDefault())
  }

  setCameraPreset(name) {
    if (name === 'front') { this.yaw = 0; this.pitch = 0.06 }
    else if (name === 'side') { this.yaw = Math.PI / 2; this.pitch = 0.08 }
    else if (name === 'back') { this.yaw = Math.PI; this.pitch = 0.08 }
    else { this.yaw = 0.48; this.pitch = 0.14 }
    this.fitBounds()
  }

  fitBounds() {
    const b = this.bounds
    const cx = (b.min[0] + b.max[0]) / 2
    const cy = (b.min[1] + b.max[1]) / 2
    const cz = (b.min[2] + b.max[2]) / 2
    const h = Math.max(10, b.max[1] - b.min[1])
    const w = Math.max(10, b.max[0] - b.min[0])
    const d = Math.max(10, b.max[2] - b.min[2])
    const span = Math.max(h, w, d)
    this.target = [cx, cy, cz]
    this.distance = span * 1.65
  }

  buildGrid(floorY, halfSize, step) {
    const gl = this.gl
    const data = []
    const pushSeg = (ax, ay, az, bx, by, bz, r, g, b) => {
      data.push(ax, ay, az, r, g, b, bx, by, bz, r, g, b)
    }
    const n = Math.round(halfSize / step)
    for (let i = -n; i <= n; i++) {
      const p = i * step
      if (i === 0) {
        pushSeg(-halfSize, floorY, 0, halfSize, floorY, 0, 0.52, 0.25, 0.25)
        pushSeg(0, floorY, -halfSize, 0, floorY, halfSize, 0.24, 0.36, 0.52)
      } else {
        const major = i % 5 === 0
        const c = major ? 0.22 : 0.15
        pushSeg(-halfSize, floorY, p, halfSize, floorY, p, c, c + 0.01, c + 0.03)
        pushSeg(p, floorY, -halfSize, p, floorY, halfSize, c, c + 0.01, c + 0.03)
      }
    }
    const arr = new Float32Array(data)
    this.gridCount = arr.length / 6
    gl.bindVertexArray(this.gridVao)
    gl.bindBuffer(gl.ARRAY_BUFFER, this.gridBuf)
    gl.bufferData(gl.ARRAY_BUFFER, arr, gl.STATIC_DRAW)
    gl.enableVertexAttribArray(0)
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 24, 0)
    gl.enableVertexAttribArray(1)
    gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 24, 12)
    gl.bindVertexArray(null)
  }

  setMesh(mesh, refit = false) {
    const gl = this.gl
    const v = mesh.v || []
    const ix = mesh.ix || []
    const colors = mesh.colors || []
    const triCount = Math.floor(ix.length / 3)
    if (triCount === 0) return

    const smoothN = computeSmoothNormals(v, ix)
    const min = [Infinity, Infinity, Infinity]
    const max = [-Infinity, -Infinity, -Infinity]
    const inter = new Float32Array(triCount * 3 * 9)
    const wire = new Float32Array(triCount * 6 * 9)

    let o = 0
    let wo = 0
    for (let t = 0; t < triCount; t++) {
      const hex = colors[t] ?? 0xb8bcc6
      const cr = ((hex >> 16) & 255) / 255
      const cg = ((hex >> 8) & 255) / 255
      const cb = (hex & 255) / 255
      const idx = [ix[t * 3], ix[t * 3 + 1], ix[t * 3 + 2]]
      for (let k = 0; k < 3; k++) {
        const vi = idx[k] * 3
        const px = v[vi], py = v[vi + 1], pz = v[vi + 2]
        if (px < min[0]) min[0] = px
        if (py < min[1]) min[1] = py
        if (pz < min[2]) min[2] = pz
        if (px > max[0]) max[0] = px
        if (py > max[1]) max[1] = py
        if (pz > max[2]) max[2] = pz
        inter[o++] = px; inter[o++] = py; inter[o++] = pz
        inter[o++] = smoothN[vi]; inter[o++] = smoothN[vi + 1]; inter[o++] = smoothN[vi + 2]
        inter[o++] = cr; inter[o++] = cg; inter[o++] = cb
      }
      const edges = [[idx[0], idx[1]], [idx[1], idx[2]], [idx[2], idx[0]]]
      for (const [a, b] of edges) {
        const ai = a * 3, bi = b * 3
        wire[wo++] = v[ai]; wire[wo++] = v[ai + 1]; wire[wo++] = v[ai + 2]
        wire[wo++] = 0; wire[wo++] = 1; wire[wo++] = 0
        wire[wo++] = 0.91; wire[wo++] = 0.64; wire[wo++] = 0.23
        wire[wo++] = v[bi]; wire[wo++] = v[bi + 1]; wire[wo++] = v[bi + 2]
        wire[wo++] = 0; wire[wo++] = 1; wire[wo++] = 0
        wire[wo++] = 0.91; wire[wo++] = 0.64; wire[wo++] = 0.23
      }
    }

    this.bounds = { min, max }
    this.buildGrid(min[1], Math.max(80, Math.round((max[1] - min[1]) * 1.15)), 12)
    if (refit) this.fitBounds()

    this.meshCount = triCount * 3
    gl.bindVertexArray(this.meshVao)
    gl.bindBuffer(gl.ARRAY_BUFFER, this.meshBuf)
    gl.bufferData(gl.ARRAY_BUFFER, inter, gl.DYNAMIC_DRAW)
    gl.enableVertexAttribArray(0)
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 36, 0)
    gl.enableVertexAttribArray(1)
    gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 36, 12)
    gl.enableVertexAttribArray(2)
    gl.vertexAttribPointer(2, 3, gl.FLOAT, false, 36, 24)

    this.wireCount = triCount * 6
    gl.bindVertexArray(this.wireVao)
    gl.bindBuffer(gl.ARRAY_BUFFER, this.wireBuf)
    gl.bufferData(gl.ARRAY_BUFFER, wire, gl.DYNAMIC_DRAW)
    gl.enableVertexAttribArray(0)
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 36, 0)
    gl.enableVertexAttribArray(1)
    gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 36, 12)
    gl.enableVertexAttribArray(2)
    gl.vertexAttribPointer(2, 3, gl.FLOAT, false, 36, 24)
    gl.bindVertexArray(null)
  }

  setSkeleton(joints, parents) {
    const gl = this.gl
    if (!joints || !parents || joints.length === 0) {
      this.boneCount = 0
      this.jointCount = 0
      return
    }
    const lineData = []
    const ptData = []
    for (let i = 0; i < joints.length; i++) {
      const b = joints[i]
      ptData.push(b[0], b[1], b[2], 0.96, 0.92, 0.84)
      const p = parents[i]
      if (p >= 0 && joints[p]) {
        const a = joints[p]
        lineData.push(a[0], a[1], a[2], 0.91, 0.64, 0.23)
        lineData.push(b[0], b[1], b[2], 0.91, 0.64, 0.23)
      }
    }
    const lArr = new Float32Array(lineData)
    this.boneCount = lArr.length / 6
    gl.bindVertexArray(this.boneVao)
    gl.bindBuffer(gl.ARRAY_BUFFER, this.boneBuf)
    gl.bufferData(gl.ARRAY_BUFFER, lArr, gl.DYNAMIC_DRAW)
    gl.enableVertexAttribArray(0)
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 24, 0)
    gl.enableVertexAttribArray(1)
    gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 24, 12)

    const pArr = new Float32Array(ptData)
    this.jointCount = pArr.length / 6
    gl.bindVertexArray(this.jointVao)
    gl.bindBuffer(gl.ARRAY_BUFFER, this.jointBuf)
    gl.bufferData(gl.ARRAY_BUFFER, pArr, gl.DYNAMIC_DRAW)
    gl.enableVertexAttribArray(0)
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 24, 0)
    gl.enableVertexAttribArray(1)
    gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 24, 12)
    gl.bindVertexArray(null)
  }

  loop(now) {
    const dt = Math.min(0.05, (now - this.lastFrame) / 1000)
    this.lastFrame = now
    if (this.spin && !this.dragging) this.yaw += dt * 0.55
    this.render()
    requestAnimationFrame(t => this.loop(t))
  }

  render() {
    const gl = this.gl
    const w = this.canvas.width
    const h = this.canvas.height
    if (w === 0 || h === 0) return

    gl.clearColor(0, 0, 0, 0)
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT)
    gl.enable(gl.DEPTH_TEST)
    gl.enable(gl.BLEND)
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA)

    const cp = Math.cos(this.pitch)
    const eye = [
      this.target[0] + this.distance * cp * Math.sin(this.yaw),
      this.target[1] + this.distance * Math.sin(this.pitch),
      this.target[2] + this.distance * cp * Math.cos(this.yaw)
    ]
    const proj = perspective(0.68, w / h, 1, 2000)
    const view = lookAt(eye, this.target, [0, 1, 0])

    if (this.gridCount > 0) {
      gl.useProgram(this.lineProg)
      gl.uniformMatrix4fv(gl.getUniformLocation(this.lineProg, 'uProj'), false, proj)
      gl.uniformMatrix4fv(gl.getUniformLocation(this.lineProg, 'uView'), false, view)
      gl.uniform1f(gl.getUniformLocation(this.lineProg, 'uAlpha'), 0.85)
      gl.uniform1f(gl.getUniformLocation(this.lineProg, 'uRound'), 0)
      gl.uniform1f(gl.getUniformLocation(this.lineProg, 'uPointSize'), 1)
      gl.bindVertexArray(this.gridVao)
      gl.drawArrays(gl.LINES, 0, this.gridCount)
    }

    if (this.meshCount > 0) {
      gl.useProgram(this.meshProg)
      gl.uniformMatrix4fv(gl.getUniformLocation(this.meshProg, 'uProj'), false, proj)
      gl.uniformMatrix4fv(gl.getUniformLocation(this.meshProg, 'uView'), false, view)
      gl.uniform3fv(gl.getUniformLocation(this.meshProg, 'uCamPos'), eye)
      gl.uniform1f(gl.getUniformLocation(this.meshProg, 'uWire'), 0)
      gl.bindVertexArray(this.meshVao)
      gl.drawArrays(gl.TRIANGLES, 0, this.meshCount)

      if (this.showWire && this.wireCount > 0) {
        gl.uniform1f(gl.getUniformLocation(this.meshProg, 'uWire'), 1)
        gl.bindVertexArray(this.wireVao)
        gl.drawArrays(gl.LINES, 0, this.wireCount)
      }
    }

    if (this.showBones && this.boneCount > 0) {
      gl.disable(gl.DEPTH_TEST)
      gl.useProgram(this.lineProg)
      gl.uniformMatrix4fv(gl.getUniformLocation(this.lineProg, 'uProj'), false, proj)
      gl.uniformMatrix4fv(gl.getUniformLocation(this.lineProg, 'uView'), false, view)
      gl.uniform1f(gl.getUniformLocation(this.lineProg, 'uAlpha'), 0.92)
      gl.uniform1f(gl.getUniformLocation(this.lineProg, 'uRound'), 0)
      gl.uniform1f(gl.getUniformLocation(this.lineProg, 'uPointSize'), 1)
      gl.bindVertexArray(this.boneVao)
      gl.drawArrays(gl.LINES, 0, this.boneCount)

      gl.uniform1f(gl.getUniformLocation(this.lineProg, 'uRound'), 1)
      gl.uniform1f(gl.getUniformLocation(this.lineProg, 'uPointSize'), 5.5)
      gl.bindVertexArray(this.jointVao)
      gl.drawArrays(gl.POINTS, 0, this.jointCount)
      gl.enable(gl.DEPTH_TEST)
    }

    gl.bindVertexArray(null)
  }
}

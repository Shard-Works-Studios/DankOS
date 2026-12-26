const TAU = Math.PI * 2

export const vec = {
 add: (a, b) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]],
 sub: (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]],
 scale: (a, s) => [a[0] * s, a[1] * s, a[2] * s],
 dot: (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2],
 cross: (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]],
 length: a => Math.hypot(a[0], a[1], a[2]),
 normalize(a) { const l = Math.hypot(a[0], a[1], a[2]); return l > 1e-12 ? [a[0] / l, a[1] / l, a[2] / l] : [0, 0, 0] },
 lerp: (a, b, t) => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

export const clamp = (v, a, b) => v < a ? a : v > b ? b : v
export const mix = (a, b, t) => a + (b - a) * t
export function smoothstep(a, b, v) { const t = clamp((v - a) / (b - a), 0, 1); return t * t * (3 - 2 * t) }

export function curve(points, t, closed = false) {
 const n = points.length, spans = closed ? n : n - 1, x = clamp(t, 0, 0.999999) * spans, i = Math.floor(x), f = x - i
 const p = k => closed ? points[((k % n) + n) % n] : points[Math.max(0, Math.min(n - 1, k))]
 const a = p(i - 1), b = p(i), c = p(i + 1), d = p(i + 2), f2 = f * f, f3 = f2 * f
 const wa = -0.5 * f3 + f2 - 0.5 * f, wb = 1.5 * f3 - 2.5 * f2 + 1, wc = -1.5 * f3 + 2 * f2 + 0.5 * f, wd = 0.5 * f3 - 0.5 * f2
 return [0, 1, 2].map(k => a[k] * wa + b[k] * wb + c[k] * wc + d[k] * wd)
}

export function table(rows, x, column = 1) {
 const n = rows.length
 if (x <= rows[0][0]) return rows[0][column]
 if (x >= rows[n - 1][0]) return rows[n - 1][column]
 let i = 0
 while (x > rows[i + 1][0]) i += 1
 const slope = k => { const a = Math.max(0, k - 1), b = Math.min(n - 1, k + 1); return (rows[b][column] - rows[a][column]) / Math.max(1e-9, rows[b][0] - rows[a][0]) }
 const h = rows[i + 1][0] - rows[i][0], t = (x - rows[i][0]) / h, t2 = t * t, t3 = t2 * t
 return rows[i][column] * (2 * t3 - 3 * t2 + 1) + slope(i) * h * (t3 - 2 * t2 + t) + rows[i + 1][column] * (3 * t2 - 2 * t3) + slope(i + 1) * h * (t3 - t2)
}

const stamp = () => ({ position: [], normal: [], uv: [], index: [] })
const point = (s, i) => [s.position[i * 3], s.position[i * 3 + 1], s.position[i * 3 + 2]]

export function grid(nu, nv, at, closed = false) {
 const out = stamp(), w = nu + 1, p = []
 for (let j = 0; j <= nv; j++) for (let i = 0; i <= nu; i++) p.push(at(closed && i === nu ? 0 : i / nu, j / nv))
 for (let j = 0; j <= nv; j++) {
  for (let i = 0; i <= nu; i++) {
   const k = j * w + i, l = i > 0 ? k - 1 : closed ? k + nu - 1 : k, r = i < nu ? k + 1 : closed ? k - nu + 1 : k
   let du = vec.sub(p[r], p[l])
   if (vec.dot(du, du) < 1e-12) { const m = j === 0 ? w : -w; du = vec.sub(p[r + m], p[l + m]) }
   const dv = vec.sub(p[j < nv ? k + w : k], p[j > 0 ? k - w : k])
   const n = vec.normalize(vec.cross(du, dv))
   out.position.push(p[k][0], p[k][1], p[k][2])
   out.normal.push(n[0], n[1], n[2])
   out.uv.push(i / nu, j / nv)
   if (i < nu && j < nv) out.index.push(k, k + 1, k + w, k + 1, k + w + 1, k + w)
  }
 }
 return out
}

export function flip(s) {
 const index = []
 for (let i = 0; i < s.index.length; i += 3) index.push(s.index[i], s.index[i + 2], s.index[i + 1])
 return { position: s.position.slice(), normal: s.normal.map(n => -n), uv: s.uv.slice(), index }
}

export function join(parts) {
 const out = stamp()
 for (const s of parts) {
  const base = out.position.length / 3
  for (const x of s.position) out.position.push(x)
  for (const x of s.normal) out.normal.push(x)
  for (const x of s.uv) out.uv.push(x)
  for (const i of s.index) out.index.push(base + i)
 }
 return out
}

export function facing(s) {
 for (let t = 0; t < s.index.length; t += 3) {
  const i = s.index[t], a = point(s, i), n = vec.cross(vec.sub(point(s, s.index[t + 1]), a), vec.sub(point(s, s.index[t + 2]), a))
  if (n[0] * s.normal[i * 3] + n[1] * s.normal[i * 3 + 1] + n[2] * s.normal[i * 3 + 2] < 0) { const k = s.index[t + 1]; s.index[t + 1] = s.index[t + 2]; s.index[t + 2] = k }
 }
 return s
}

export function shell(nu, nv, at, thick, closed = false) {
 const front = grid(nu, nv, at, closed), back = flip(front), w = nu + 1, rim = stamp()
 for (let i = 0; i < back.position.length; i++) back.position[i] += back.normal[i] * thick
 const edge = (list, inward) => {
  const base = rim.position.length / 3
  for (const k of list) {
   const o = vec.normalize(vec.sub(point(front, k), point(front, k + inward)))
   for (const s of [front, back]) {
    rim.position.push(s.position[k * 3], s.position[k * 3 + 1], s.position[k * 3 + 2])
    rim.normal.push(o[0], o[1], o[2])
    rim.uv.push(s.uv[k * 2], s.uv[k * 2 + 1])
   }
  }
  for (let i = 0; i + 1 < list.length; i++) { const a = base + i * 2; rim.index.push(a, a + 1, a + 2, a + 1, a + 3, a + 2) }
 }
 const top = [], low = [], left = [], right = []
 for (let i = nu; i >= 0; i--) top.push(i)
 for (let i = 0; i <= nu; i++) low.push(nv * w + i)
 edge(top, w)
 edge(low, -w)
 if (!closed) {
  for (let j = 0; j <= nv; j++) left.push(j * w)
  for (let j = nv; j >= 0; j--) right.push(j * w + nu)
  edge(left, 1)
  edge(right, -1)
 }
 return join([front, back, facing(rim)])
}

export function tube(points, steps, sides, radius, closed = false, flat = 1, face = null) {
 const line = [], size = [], shift = []
 if (!closed) for (const e of [0, 0.5, 0.87]) { line.push(curve(points, 0)); size.push(radius(0) * Math.sqrt(1 - (1 - e) * (1 - e))); shift.push(-(1 - e) * radius(0)) }
 for (let i = 0; i <= steps; i++) { const t = i / steps; line.push(curve(points, closed && i === steps ? 0 : t, closed)); size.push(radius(t)); shift.push(0) }
 if (!closed) for (const e of [0.87, 0.5, 0]) { line.push(curve(points, 1)); size.push(radius(1) * Math.sqrt(1 - (1 - e) * (1 - e))); shift.push((1 - e) * radius(1)) }
 const n = line.length, out = stamp()
 const first = closed ? 0 : 3, last = closed ? n - 1 : n - 4
 for (let i = 0; i < n; i++) {
  const k = Math.max(first, Math.min(last, i)), a = closed && k === last ? 1 : Math.min(last, k + 1), b = closed && k === 0 ? last - 1 : Math.max(first, k - 1)
  const along = vec.normalize(vec.sub(line[a], line[b]))
  let side = face ? face.slice() : [0.31, 0.12, 0.94]
  side = vec.sub(side, vec.scale(along, vec.dot(side, along)))
  if (vec.length(side) < 1e-9) side = vec.sub([0, 1, 0], vec.scale(along, along[1]))
  if (vec.length(side) < 1e-9) side = vec.sub([1, 0, 0], vec.scale(along, along[0]))
  side = vec.normalize(side)
  const over = vec.cross(along, side)
  for (let s = 0; s <= sides; s++) {
   const q = s / sides * TAU, c = Math.cos(q), d = Math.sin(q), r = size[i]
   for (let m = 0; m < 3; m++) out.position.push(line[i][m] + (side[m] * c * flat + over[m] * d) * r + along[m] * shift[i])
   const end = shift[i] === 0 ? 0 : shift[i] / Math.max(1e-6, Math.sqrt(shift[i] * shift[i] + r * r)), mm = Math.sqrt(1 - end * end), l = Math.sqrt(c * c / (flat * flat) + d * d)
   for (let m = 0; m < 3; m++) out.normal.push((side[m] * c / flat + over[m] * d) / l * mm + along[m] * end)
   out.uv.push(s / sides, i / (n - 1))
   if (i + 1 < n && s < sides) { const w = i * (sides + 1) + s; out.index.push(w, w + 1, w + sides + 1, w + 1, w + sides + 2, w + sides + 1) }
  }
 }
 return out
}

export function lock(points, steps, width, deep, face) {
 const SIDES = 12, out = stamp()
 let last = [0, 0, 1]
 for (let i = 0; i <= steps; i++) {
  const t = i / steps, at = curve(points, t)
  const along = vec.normalize(vec.sub(curve(points, Math.min(1, t + 0.01)), curve(points, Math.max(0, t - 0.01))))
  let out1 = face(t, at).slice()
  out1 = vec.normalize(out1)
  out1 = vec.sub(out1, vec.scale(along, vec.dot(out1, along)))
  if (i > 0) {
   last = vec.normalize(vec.sub(last, vec.scale(along, vec.dot(last, along))))
   const sure = vec.dot(out1, last) <= 0 ? 0 : smoothstep(0.25, 0.70, vec.length(out1))
   out1 = vec.lerp(vec.normalize(out1), last, 1 - sure)
   out1 = vec.sub(out1, vec.scale(along, vec.dot(out1, along)))
  }
  out1 = vec.normalize(out1)
  last = out1.slice()
  const over = vec.cross(along, out1)
  const w = Math.max(0.0002, width(t)) / 2, d = Math.max(0.0002, deep(t)) / 2
  for (let s = 0; s <= SIDES; s++) {
   const q = s / SIDES * TAU, c = Math.cos(q), nn = Math.sin(q), back = nn < 0 ? 0.55 : 1
   for (let m = 0; m < 3; m++) out.position.push(at[m] + over[m] * c * w + out1[m] * nn * d * back)
   const l = Math.sqrt(c * c / (w * w) + nn * nn / (d * d * back * back)), a = c / w / l, b = nn / (d * back) / l
   for (let m = 0; m < 3; m++) out.normal.push(over[m] * a + out1[m] * b)
   out.uv.push(s / SIDES, t)
   if (i < steps && s < SIDES) { const k = i * (SIDES + 1) + s; out.index.push(k, k + SIDES + 1, k + 1, k + 1, k + SIDES + 1, k + SIDES + 2) }
  }
 }
 return out
}

export function melt(a, b, k) {
 const h = Math.max(0, k - Math.abs(a - b)) / k
 return Math.min(a, b) - h * h * k * 0.25
}

export function ball(x, y, z, cx, cy, cz, rx, ry, rz) {
 const a = (x - cx) / rx, b = (y - cy) / ry, c = (z - cz) / rz, l = Math.sqrt(a * a + b * b + c * c)
 const g = Math.sqrt(a * a / (rx * rx) + b * b / (ry * ry) + c * c / (rz * rz))
 return g < 1e-9 ? -Math.min(rx, Math.min(ry, rz)) : l * (l - 1) / g
}

export function boxField(x, y, z, cx, cy, cz, hx, hy, hz) {
 const qx = Math.abs(x - cx) - hx, qy = Math.abs(y - cy) - hy, qz = Math.abs(z - cz) - hz
 return Math.hypot(Math.max(qx, 0), Math.max(qy, 0), Math.max(qz, 0)) + Math.min(Math.max(qx, qy, qz), 0)
}

const E = 0.0006
function gradient(f, x, y, z) { return [f(x + E, y, z) - f(x - E, y, z), f(x, y + E, z) - f(x, y - E, z), f(x, y, z + E) - f(x, y, z - E)] }
export function slope(f, x, y, z) { return vec.normalize(gradient(f, x, y, z)) }

export function carve(f, lo, hi, cell) {
 const nx = Math.ceil((hi[0] - lo[0]) / cell) + 1, ny = Math.ceil((hi[1] - lo[1]) / cell) + 1, nz = Math.ceil((hi[2] - lo[2]) / cell) + 1
 if (nx * ny * nz > 4000000) throw Error('carve grid too large')
 const d = new Float32Array(nx * ny * nz), id = new Int32Array(nx * ny * nz).fill(-1), row = nx, slab = nx * ny
 for (let k = 0; k < nz; k++) for (let j = 0; j < ny; j++) for (let i = 0; i < nx; i++) d[k * slab + j * row + i] = f(lo[0] + i * cell, lo[1] + j * cell, lo[2] + k * cell)
 const out = stamp()
 const corner = [0, 1, row, row + 1, slab, slab + 1, slab + row, slab + row + 1]
 const ends = [0, 1, 0, 2, 0, 4, 1, 3, 1, 5, 2, 3, 2, 6, 3, 7, 4, 5, 4, 6, 5, 7, 6, 7]
 for (let k = 0; k + 1 < nz; k++) {
  for (let j = 0; j + 1 < ny; j++) {
   for (let i = 0; i + 1 < nx; i++) {
    const c = k * slab + j * row + i
    let inside = 0
    for (const o of corner) if (d[c + o] < 0) inside += 1
    if (inside === 0 || inside === 8) continue
    let sx = 0, sy = 0, sz = 0, hits = 0
    for (let e = 0; e < 24; e += 2) {
     const a = ends[e], b = ends[e + 1], da = d[c + corner[a]], db = d[c + corner[b]]
     if ((da < 0) === (db < 0)) continue
     const t = da / (da - db)
     sx += (a & 1) + ((b & 1) - (a & 1)) * t
     sy += ((a >> 1) & 1) + (((b >> 1) & 1) - ((a >> 1) & 1)) * t
     sz += ((a >> 2) & 1) + (((b >> 2) & 1) - ((a >> 2) & 1)) * t
     hits += 1
    }
    let x = lo[0] + (i + sx / hits) * cell, y = lo[1] + (j + sy / hits) * cell, z = lo[2] + (k + sz / hits) * cell
    for (let s = 0; s < 3; s++) {
     const g = gradient(f, x, y, z), gl = Math.max(1e-6, vec.length(g) / (2 * E)), n = vec.scale(g, 1 / Math.max(1e-12, vec.length(g)))
     const h = f(x, y, z), m = clamp(h / Math.max(0.5, gl), -cell, cell)
     x -= n[0] * m; y -= n[1] * m; z -= n[2] * m
    }
    const n = slope(f, x, y, z)
    id[c] = out.position.length / 3
    out.position.push(x, y, z)
    out.normal.push(n[0], n[1], n[2])
    out.uv.push(0, 0)
   }
  }
 }
 const quad = (a, b, c, e, turn) => {
  if (a < 0 || b < 0 || c < 0 || e < 0) return
  if (turn) out.index.push(a, c, b, a, e, c); else out.index.push(a, b, c, a, c, e)
 }
 for (let k = 1; k + 1 < nz; k++) {
  for (let j = 1; j + 1 < ny; j++) {
   for (let i = 1; i + 1 < nx; i++) {
    const c = k * slab + j * row + i, s = d[c] < 0
    if (s !== d[c + 1] < 0) quad(id[c - row - slab], id[c - slab], id[c], id[c - row], !s)
    if (s !== d[c + row] < 0) quad(id[c - 1 - slab], id[c - 1], id[c], id[c - slab], !s)
    if (s !== d[c + slab] < 0) quad(id[c - 1 - row], id[c - row], id[c], id[c - 1], !s)
   }
  }
 }
 return out
}

export function sectionRing(section, a, grow = 0) {
 const sn = Math.sin(a), cs = Math.cos(a)
 const wide = section.wide + grow, fore = (sn >= 0 ? section.fore : section.back) + grow
 const power = sn >= 0 ? section.power ?? 2 : 2
 const x = wide * Math.sign(cs) * Math.abs(cs) ** (2 / power)
 const z = (section.mid ?? 0) + fore * Math.sign(sn) * Math.abs(sn) ** (2 / power)
 return [x + (section.x ?? 0), section.y, z]
}

export function loftSections(sections, nu = 32, grow = 0, caps = true) {
 const nv = sections.length - 1
 const body = grid(nu, nv, (u, v) => {
  const f = v * nv, j = Math.min(nv - 1, Math.floor(f)), t = f - j
  const a = sections[j], b = sections[j + 1]
  const s = {}
  for (const key of ['y', 'wide', 'fore', 'back', 'mid', 'x', 'power']) s[key] = mix(a[key] ?? (key === 'power' ? 2 : 0), b[key] ?? (key === 'power' ? 2 : 0), t)
  return sectionRing(s, u * TAU, grow)
 }, true)
 if (!caps) return body
 const parts = [body]
 for (const [s, top] of [[sections[0], false], [sections[nv], true]]) {
  const cap = stamp(), c = [(s.x ?? 0), s.y, s.mid ?? 0]
  cap.position.push(...c); cap.normal.push(0, top ? 1 : -1, 0); cap.uv.push(0.5, 0.5)
  for (let i = 0; i <= nu; i++) { const p = sectionRing(s, (i === nu ? 0 : i / nu) * TAU, grow); cap.position.push(...p); cap.normal.push(0, top ? 1 : -1, 0); cap.uv.push(0, 0) }
  for (let i = 0; i < nu; i++) { if (top) cap.index.push(0, i + 2, i + 1); else cap.index.push(0, i + 1, i + 2) }
  parts.push(cap)
 }
 return join(parts)
}

export function resample(rows, count) {
 const out = [], y0 = rows[0][0], y1 = rows[rows.length - 1][0]
 for (let i = 0; i <= count; i++) {
  const y = mix(y0, y1, i / count), s = { y }
  const keys = ['wide', 'fore', 'back', 'mid', 'power']
  for (let c = 1; c < rows[0].length; c++) s[keys[c - 1]] = table(rows, y, c)
  out.push(s)
 }
 return out
}

export const PALETTES = {
 pilot: { skin: 0xf6d3c0, skinShade: 0xd9a39c, hair: 0x3a3d4d, hairShade: 0x252a45, coat: 0xe4e6ee, coatShade: 0xa9aed0, cloth: 0x2c2e3a, clothShade: 0x232a4a, gear: 0x3b3a44, gearShade: 0x2a2c48, trim: 0x3f63b8, trimShade: 0x2d3f86, eye: 0x3f7fd6, eyeShade: 0x274f9c, white: 0xf4f3f8, whiteShade: 0xc9c6e0, ink: 0x1d1b26, stone: 0xb9b3a6, stoneShade: 0x8d86a8, gold: 0xd9b25a, goldShade: 0xa37a4e, jade: 0x5fbfa6, jadeShade: 0x3f7f8e },
 ember: { skin: 0xf4c9a8, skinShade: 0xd2917f, hair: 0x8a3b2a, hairShade: 0x5a2740, coat: 0xc8453a, coatShade: 0x8a3560, cloth: 0x3a2a2c, clothShade: 0x3a2648, gear: 0x4a3430, gearShade: 0x3a2840, trim: 0xe0a040, trimShade: 0xa36a4a, eye: 0xd8762f, eyeShade: 0x9a4448, white: 0xf8efe4, whiteShade: 0xd8bfc4, ink: 0x241a1c, stone: 0xc2a48c, stoneShade: 0x9a7a8a, gold: 0xe0b050, goldShade: 0xa87848, jade: 0x6fbf8a, jadeShade: 0x4a8080 },
 frost: { skin: 0xf3dcd6, skinShade: 0xcfadc4, hair: 0xdfe8f4, hairShade: 0xa6b4dc, coat: 0x4d6fae, coatShade: 0x3a4686, cloth: 0x2a3350, clothShade: 0x232a52, gear: 0x39425c, gearShade: 0x2a3058, trim: 0x9fd8ee, trimShade: 0x6f8fc8, eye: 0x6fc4e8, eyeShade: 0x4470b8, white: 0xf6f8fc, whiteShade: 0xc8d0ea, ink: 0x1a1e2c, stone: 0xaebccc, stoneShade: 0x848cb4, gold: 0xd6c48a, goldShade: 0x9c8ea0, jade: 0x7fd0d8, jadeShade: 0x5088b0 },
 jade: { skin: 0xf2d0b4, skinShade: 0xd29e98, hair: 0x2f4a3e, hairShade: 0x22344a, coat: 0x3f8f72, coatShade: 0x3a5f86, cloth: 0x26332e, clothShade: 0x243048, gear: 0x3a3a34, gearShade: 0x2c3048, trim: 0xd8c070, trimShade: 0xa08a60, eye: 0x4fb07a, eyeShade: 0x2f6f70, white: 0xf2f4ea, whiteShade: 0xc6cfc8, ink: 0x1a221e, stone: 0xb4bca8, stoneShade: 0x8694a0, gold: 0xd8b860, goldShade: 0xa08050, jade: 0x69cabb, jadeShade: 0x3f8a9a }
}
export const PALETTE_NAMES = Object.keys(PALETTES)

export const RECIPES = {
 anime_pilot: { name: 'Anime Pilot', height: 100, headScale: 1, waistWidth: 1, coatLength: 1, palette: 'pilot', cel: true },
 chibi_hero: { name: 'Chibi Hero', height: 100, headScale: 1, waistWidth: 1, coatLength: 1, palette: 'ember', cel: true },
 carved_shrine: { name: 'Relic Weapon Shrine', height: 100, headScale: 1, waistWidth: 1, coatLength: 1, palette: 'jade', cel: true }
}
export const RECIPE_NAMES = Object.keys(RECIPES)
export const LIMITS = { height: [60, 140], headScale: [0.7, 1.5], waistWidth: [0.7, 1.4], coatLength: [0.5, 1.3] }

export function defaults(recipe) {
 const r = RECIPES[recipe]
 if (!r) throw Error('unknown recipe')
 return { height: r.height, headScale: r.headScale, waistWidth: r.waistWidth, coatLength: r.coatLength, palette: r.palette, cel: r.cel }
}

function clean(recipe, params = {}) {
 const p = { ...defaults(recipe), ...params }
 for (const k of Object.keys(LIMITS)) { const v = Number(p[k]); p[k] = Number.isFinite(v) ? clamp(v, LIMITS[k][0], LIMITS[k][1]) : defaults(recipe)[k] }
 if (!PALETTES[p.palette]) p.palette = defaults(recipe).palette
 p.cel = p.cel !== false
 return p
}

class Builder {
 constructor() { this.v = []; this.ix = []; this.base = []; this.shade = []; this.flat = [] }
 add(s, base, shade, flat = false, matrix = null) {
  const start = this.v.length / 3
  for (let i = 0; i < s.position.length; i += 3) {
   let p = [s.position[i], s.position[i + 1], s.position[i + 2]]
   if (matrix) p = matrix(p)
   this.v.push(p[0], p[1], p[2])
  }
  for (let t = 0; t < s.index.length; t += 3) {
   this.ix.push(start + s.index[t], start + s.index[t + 1], start + s.index[t + 2])
   this.base.push(base); this.shade.push(shade); this.flat.push(flat)
  }
 }
 finish(cel, key = vec.normalize([-0.45, 0.65, 0.6]), edge = 0.25) {
  const colors = []
  for (let t = 0; t < this.ix.length; t += 3) {
   const a = this.ix[t] * 3, b = this.ix[t + 1] * 3, c = this.ix[t + 2] * 3
   const n = vec.cross([this.v[b] - this.v[a], this.v[b + 1] - this.v[a + 1], this.v[b + 2] - this.v[a + 2]], [this.v[c] - this.v[a], this.v[c + 1] - this.v[a + 1], this.v[c + 2] - this.v[a + 2]])
   const l = vec.length(n)
   const lit = this.flat[t / 3] || l < 1e-12 || vec.dot(n, key) / l > edge
   colors.push(cel || this.flat[t / 3] ? (lit ? this.base[t / 3] : this.shade[t / 3]) : this.base[t / 3])
  }
  return { v: this.v, ix: this.ix, colors }
 }
}

export function bakeCel(obj, shades, key, edge) {
 const b = new Builder()
 b.v = [...obj.v]; b.ix = [...obj.ix]
 for (let t = 0; t < obj.ix.length / 3; t++) { const c = obj.colors?.[t] ?? 0x69cabb; b.base.push(c); b.shade.push(shades?.[t] ?? c); b.flat.push(false) }
 return b.finish(true, key, edge)
}

const TORSO = [
 [0.8400, 0.1545, 0.0870, 0.0950, 0.0200], [0.9000, 0.1490, 0.0900, 0.1040, 0.0200], [0.9500, 0.1395, 0.0890, 0.0980, 0.0220],
 [1.0000, 0.1290, 0.0850, 0.0860, 0.0250], [1.0450, 0.1180, 0.0780, 0.0730, 0.0290], [1.0900, 0.1000, 0.0770, 0.0650, 0.0310],
 [1.1350, 0.0868, 0.0770, 0.0630, 0.0310], [1.1700, 0.0890, 0.0790, 0.0670, 0.0290], [1.2100, 0.1000, 0.0790, 0.0750, 0.0240],
 [1.2600, 0.1100, 0.0790, 0.0810, 0.0160], [1.3100, 0.1075, 0.0720, 0.0840, 0.0060], [1.3500, 0.0860, 0.0600, 0.0720, -0.0060],
 [1.3850, 0.0530, 0.0440, 0.0530, -0.0150], [1.4050, 0.0320, 0.0320, 0.0410, -0.0160]
]
const LEG = [
 [0.100, 0.0280, 0.0260, 0.0300, 0], [0.160, 0.0280, 0.0240, 0.0270, 0], [0.240, 0.0300, 0.0230, 0.0350, 0.0020], [0.320, 0.0375, 0.0245, 0.0500, 0.0060],
 [0.383, 0.0435, 0.0290, 0.0615, 0.0068], [0.420, 0.0462, 0.0317, 0.0642, 0.0071], [0.460, 0.0442, 0.0318, 0.0626, 0.0057], [0.512, 0.0410, 0.0338, 0.0527, -0.0010],
 [0.560, 0.0442, 0.0410, 0.0478, -0.0069], [0.600, 0.0459, 0.0480, 0.0488, -0.0056], [0.650, 0.0496, 0.0588, 0.0542, -0.0022], [0.710, 0.0580, 0.0705, 0.0600, 0.0010],
 [0.770, 0.0662, 0.0785, 0.0670, 0.0026], [0.810, 0.0691, 0.0828, 0.0745, 0.0024], [0.870, 0.0680, 0.0835, 0.0850, 0.0001], [0.920, 0.0640, 0.0800, 0.0860, -0.0020]
]
const SKULL = [
 [1.4050, 0.0013, 0.0663, 0.0636, 0.0650, 2.00], [1.4071, 0.0068, 0.0699, 0.0574, 0.0628, 2.05], [1.4116, 0.0145, 0.0723, 0.0440, 0.0520, 2.20],
 [1.4169, 0.0229, 0.0739, 0.0270, 0.0431, 2.40], [1.4241, 0.0330, 0.0760, 0.0047, 0.0369, 2.70], [1.4357, 0.0454, 0.0782, -0.0239, 0.0288, 3.30],
 [1.4535, 0.0552, 0.0813, -0.0551, 0.0145, 4.20], [1.4669, 0.0597, 0.0831, -0.0703, 0.0020, 4.90], [1.4830, 0.0636, 0.0830, -0.0801, -0.0069, 5.80],
 [1.4937, 0.0654, 0.0835, -0.0832, -0.0096, 6.00], [1.5071, 0.0674, 0.0853, -0.0850, -0.0114, 5.50], [1.5250, 0.0692, 0.0871, -0.0859, -0.0114, 4.20],
 [1.5428, 0.0696, 0.0865, -0.0846, -0.0105, 3.20], [1.5607, 0.0679, 0.0824, -0.0797, -0.0087, 2.70], [1.5785, 0.0629, 0.0744, -0.0721, -0.0069, 2.40],
 [1.5919, 0.0563, 0.0645, -0.0627, -0.0051, 2.20], [1.6026, 0.0478, 0.0529, -0.0520, -0.0033, 2.10], [1.6116, 0.0371, 0.0391, -0.0390, -0.0024, 2.00],
 [1.6169, 0.0259, 0.0270, -0.0274, -0.0020, 2.00], [1.6201, 0.0094, 0.0092, -0.0114, -0.0015, 2.00], [1.6205, 0.0027, 0.0020, -0.0051, -0.0015, 2.00]
]
const ARM = [[0, 0.0385], [0.03, 0.0392], [0.075, 0.0350], [0.13, 0.0315], [0.19, 0.0290], [0.240, 0.0282], [0.285, 0.0286], [0.35, 0.0248], [0.41, 0.0194], [0.44, 0.0166], [0.466, 0.0108]]

function torsoSections(waist, grow, from, to, count, flare = 0, hemY = null) {
 const rows = resample(TORSO, 40).filter(s => s.y >= from - 1e-9 && s.y <= to + 1e-9)
 const out = rows.map(s => {
  const w = s.y < 1.2 ? 1 + (waist - 1) * smoothstep(1.2, 1.0, s.y) * smoothstep(0.84, 0.95, s.y) : 1
  const f = flare && hemY !== null ? 1 + flare * smoothstep(1.05, hemY, s.y) : 1
  return { y: s.y, wide: s.wide * w * f + grow, fore: s.fore * f + grow, back: s.back * f + grow, mid: s.mid }
 })
 if (hemY !== null && out.length && out[0].y > hemY + 1e-6) {
  const s = out[0], f = flare ? 1 + flare : 1
  out.unshift({ y: hemY, wide: s.wide * f, fore: s.fore * f, back: s.back * f, mid: s.mid })
 }
 return out
}

function coatSections(waist, hemY, top, flare) {
 const base = torsoSections(waist, 0.014, 0.84, top, 40)
 const out = base.map(s => ({ ...s }))
 const low = base[0]
 const steps = 8
 for (let i = steps; i >= 1; i--) {
  const y = mix(hemY, low.y, i / (steps + 1))
  if (y >= low.y) continue
  const f = 1 + flare * (low.y - y) / Math.max(1e-6, low.y - hemY)
  out.unshift({ y, wide: (low.wide + 0.012) * f, fore: (low.fore + 0.012) * f, back: (low.back + 0.012) * f, mid: low.mid })
 }
 if (hemY < low.y) out.unshift({ y: hemY, wide: (low.wide + 0.012) * (1 + flare), fore: (low.fore + 0.012) * (1 + flare), back: (low.back + 0.012) * (1 + flare), mid: low.mid })
 return out.map(s => ({ ...s, back: s.back + 0.03 * smoothstep(1.0, 0.86, s.y) }))
}

function legSections(side, grow, from, to, scale = 1) {
 return resample(LEG, 36).filter(s => s.y >= from - 1e-9 && s.y <= to + 1e-9).map(s => ({ y: s.y, wide: s.wide * scale + grow, fore: s.fore * scale + grow, back: s.back * scale + grow, mid: 0, x: side * (0.072 + s.mid) }))
}

function skullSections(grow, from, to) {
 return resample(SKULL, 40).filter(s => s.y >= from - 1e-9 && s.y <= to + 1e-9).map(s => ({ y: s.y, wide: s.wide + grow, fore: s.fore + grow, back: s.back + grow, mid: s.mid, power: s.power }))
}

function faceZ(x, y) {
 const rows = skullSections(0, 1.405, 1.6205)
 let best = rows[0]
 for (const s of rows) if (Math.abs(s.y - y) < Math.abs(best.y - y)) best = s
 const power = best.power ?? 2, q = clamp(Math.abs(x) / Math.max(1e-6, best.wide), 0, 1)
 return best.mid + best.fore * (1 - q ** power) ** (1 / power)
}

function facePoint(x, y, lift) {
 return [x, y, faceZ(x, y) + lift]
}

function patch(cx, cy, rx, ry, n, lift, clip = null) {
 const s = stamp()
 s.position.push(...facePoint(cx, cy, lift)); s.normal.push(0, 0, 1); s.uv.push(0.5, 0.5)
 for (let i = 0; i <= n; i++) {
  const a = i / n * TAU, x = cx + Math.cos(a) * rx
  let y = cy + Math.sin(a) * ry
  if (clip) y = clip(x, y)
  s.position.push(...facePoint(x, y, lift)); s.normal.push(0, 0, 1); s.uv.push(0, 0)
 }
 for (let i = 0; i < n; i++) s.index.push(0, i + 1, i + 2)
 return s
}

function ribbon(points, width, lift) {
 const s = stamp(), n = points.length
 for (let i = 0; i < n; i++) {
  const a = points[Math.max(0, i - 1)], b = points[Math.min(n - 1, i + 1)]
  const dx = b[0] - a[0], dy = b[1] - a[1], l = Math.hypot(dx, dy) || 1
  const w = typeof width === 'function' ? width(i / (n - 1)) : width
  const nx = -dy / l * w, ny = dx / l * w
  s.position.push(...facePoint(points[i][0] + nx, points[i][1] + ny, lift)); s.normal.push(0, 0, 1); s.uv.push(0, 0)
  s.position.push(...facePoint(points[i][0] - nx, points[i][1] - ny, lift)); s.normal.push(0, 0, 1); s.uv.push(1, 0)
 }
 for (let i = 0; i + 1 < n; i++) { const k = i * 2; s.index.push(k, k + 2, k + 1, k + 1, k + 2, k + 3) }
 return s
}

function lashCurve(x, ex, ey, rx, ry, side) {
 const u = clamp((x - ex) / rx, -1.3, 1.3)
 const outer = side * u
 return ey + ry * (0.62 + 0.30 * outer - 0.22 * u * u)
}

function stroke(x0, y0, x1, y1, w, lift) {
 const s = stamp(), dx = x1 - x0, dy = y1 - y0, l = Math.hypot(dx, dy) || 1, nx = -dy / l * w, ny = dx / l * w
 const pts = [[x0 + nx, y0 + ny], [x1 + nx, y1 + ny], [x1 - nx, y1 - ny], [x0 - nx, y0 - ny]]
 for (const [x, y] of pts) { s.position.push(x, y, faceZ(x, y) + lift); s.normal.push(0, 0, 1); s.uv.push(0, 0) }
 s.index.push(0, 1, 2, 0, 2, 3)
 return s
}

function eye(b, pal, side, ex, ey, size) {
 const rx = 0.0255 * size, ry = 0.0300 * size, x = side * ex
 const top = (px, py) => Math.min(py, lashCurve(px, x, ey, rx, ry, side) + ry * 0.02)
 b.add(patch(x, ey - ry * 0.06, rx * 1.02, ry * 0.98, 36, 0.0012, top), pal.white, pal.whiteShade, true)
 b.add(patch(x, ey - ry * 0.04, rx * 0.70, ry * 0.92, 36, 0.0018, top), pal.eyeShade, pal.eyeShade, true)
 b.add(patch(x, ey - ry * 0.30, rx * 0.62, ry * 0.62, 32, 0.0023, top), pal.eye, pal.eye, true)
 b.add(patch(x, ey - ry * 0.02, rx * 0.32, ry * 0.56, 28, 0.0028, top), pal.ink, pal.ink, true)
 b.add(patch(x - side * rx * 0.30, ey + ry * 0.30, rx * 0.24, ry * 0.22, 18, 0.0033), 0xffffff, 0xffffff, true)
 b.add(patch(x + side * rx * 0.32, ey - ry * 0.46, rx * 0.12, ry * 0.11, 14, 0.0033), 0xdfe9ff, 0xdfe9ff, true)
 const lash = [], lower = []
 for (let i = 0; i <= 14; i++) {
  const u = -1.08 + 2.16 * i / 14, px = x + u * rx
  lash.push([px, lashCurve(px, x, ey, rx, ry, side)])
  if (i >= 4 && i <= 13) lower.push([px, ey - ry * 0.98 * Math.sqrt(Math.max(0, 1 - u * u * 0.92)) - ry * 0.02])
 }
 b.add(ribbon(lash, u => ry * (0.07 + 0.07 * clamp(side * (u * 2 - 1), 0, 1) + 0.05 * u * u), 0.0038), pal.ink, pal.ink, true)
 const tipOut = [x + side * rx * 1.08, lashCurve(x + side * rx * 1.08, x, ey, rx, ry, side)]
 b.add(ribbon([tipOut, [tipOut[0] + side * rx * 0.22, tipOut[1] + ry * 0.16]], ry * 0.07, 0.0038), pal.ink, pal.ink, true)
 if (size <= 1.1) b.add(ribbon(lower, ry * 0.035, 0.0034), pal.ink, pal.ink, true)
 const brow = []
 for (let i = 0; i <= 10; i++) {
  const u = -1 + 2 * i / 10, px = x + u * rx * 1.02
  brow.push([px, ey + ry * (1.42 + 0.16 * side * u - 0.12 * u * u)])
 }
 b.add(ribbon(brow, u => ry * (size > 1.1 ? 0.04 : 0.06) * (1 - 0.5 * Math.abs(u * 2 - 1)), 0.0026), pal.hairShade, pal.hairShade, true)
}

function hairLocks(b, pal, head, count, length, width) {
 for (let i = 0; i < count; i++) {
  const u = count === 1 ? 0.5 : i / (count - 1), a = mix(Math.PI - 1.35, Math.PI + 1.35, u)
  const x = Math.sin(a) * 0.066 * head, z = 0.012 + Math.cos(a) * 0.08
  const tip = 1.52 - length * (0.55 + 0.45 * Math.max(0, -Math.cos(a)))
  const pts = [[x * 0.6, 1.612, z * 0.5 - 0.01], [x * 1.05, 1.56, z * 1.05], [x * 1.12, 1.5, z * 1.1], [x * 1.0, tip, z * 0.95]]
  const w = width * (0.8 + 0.4 * Math.abs(Math.sin(a * 2)))
  b.add(lock(pts, 10, t => w * (1 - t * 0.85), t => 0.012 * (1 - t * 0.7), () => [Math.sin(a), 0.1, Math.cos(a)]), pal.hair, pal.hairShade)
 }
}

function bangs(b, pal, head, chibi = false) {
 const pull = chibi ? 0.014 : 0
 for (let i = 0; i < 7; i++) {
  const u = i / 6, x = mix(-0.058, 0.058, u) * head
  const tipY = 1.522 + 0.014 * Math.abs(u - 0.5) * 2 - (i % 2) * 0.006
  const pts = [[x * 0.5, 1.612, 0.03], [x * 0.9, 1.575, 0.092 - pull], [x, 1.54, 0.094 - pull], [x * 1.05, tipY, 0.086 - pull]]
  b.add(lock(pts, 8, t => 0.024 * (1 - t * 0.8), t => 0.008 * (1 - t * 0.6), () => [0, 0.15, 1]), pal.hair, pal.hairShade)
 }
}

function figure(b, p, chibi) {
 const pal = PALETTES[p.palette]
 const head = p.headScale * (chibi ? 1.9 : 1)
 const hipY = chibi ? 0.4 : 0.86
 const shoulderY = chibi ? 0.64 : 1.35
 const headBase = chibi ? 0.66 : 1.405
 const wide = chibi ? 1.12 : 1
 const bodyY = chibi ? (shoulderY - hipY) / (1.35 - 0.84) : 1
 const mapBody = q => [q[0] * wide, hipY + (q[1] - 0.84) * bodyY, q[2] * wide]
 const mapHead = q => [q[0] * head, headBase + (q[1] - 1.405) * head, (q[2] - 0.0) * head + (chibi ? 0 : 0)]
 const legScale = chibi ? 0.4 / 0.8 : 1
 const legWide = chibi ? 1.3 : 1
 const mapLeg = q => [q[0] * (chibi ? 0.86 : 1), q[1] * legScale, q[2] * legWide]

 for (const side of [-1, 1]) {
  const leg = legSections(side, 0.0, 0.1, chibi ? 0.86 : 0.92).map(s => ({ ...s, wide: s.wide * legWide, fore: s.fore * legWide, back: s.back * legWide }))
  b.add(loftSections(leg, 24), pal.skin, pal.skinShade, false, mapLeg)
  const bootTop = chibi ? 0.27 : 0.36
  const boot = legSections(side, 0.009, 0.1, bootTop, 1.08).map(s => ({ ...s, wide: s.wide * legWide, fore: s.fore * legWide, back: s.back * legWide }))
  boot.unshift({ y: 0.012 / legScale, wide: 0.034 * legWide, fore: 0.07 * legWide, back: 0.036 * legWide, mid: 0.016, x: boot[0].x })
  boot.push({ y: bootTop + 0.012, wide: boot[boot.length - 1].wide + 0.006, fore: boot[boot.length - 1].fore + 0.006, back: boot[boot.length - 1].back + 0.006, mid: 0, x: boot[0].x })
  b.add(loftSections(boot, 24), pal.gear, pal.gearShade, false, mapLeg)
  const sole = legSections(side, 0.012, 0.1, 0.13, 1.1).map(s => ({ ...s, wide: s.wide * legWide, fore: s.fore * legWide, back: s.back * legWide }))
  sole.unshift({ y: 0.0, wide: 0.036 * legWide, fore: 0.074 * legWide, back: 0.038 * legWide, mid: 0.016, x: sole[0].x })
  b.add(loftSections(sole, 24), pal.cloth, pal.clothShade, false, mapLeg)
 }

 const torso = torsoSections(p.waistWidth, 0, 0.84, 1.405, 40)
 b.add(loftSections(torso, 36), pal.skin, pal.skinShade, false, mapBody)

 const hem = (chibi ? 0.8 : 0.7) - (p.coatLength - 1) * 0.4
 const coatHem = clamp(hem, 0.5, 0.95)
 const coat = coatSections(p.waistWidth, coatHem, 1.36, (chibi ? 0.1 : 0.5) * p.coatLength)
 if (chibi) for (const s of coat) s.fore += 0.03
 b.add(loftSections(coat, 40, 0, true), pal.coat, pal.coatShade, false, mapBody)
 const collar = torsoSections(p.waistWidth, 0.02, 1.33, 1.405, 10)
 b.add(loftSections(collar, 32), pal.trim, pal.trimShade, false, mapBody)
 const belt = torsoSections(p.waistWidth, 0.018, 1.07, 1.105, 4)
 b.add(loftSections(belt, 36), pal.gear, pal.gearShade, false, mapBody)

 const shorts = torsoSections(p.waistWidth, 0.006, 0.8, 0.93, 8)
 b.add(loftSections(shorts, 32), pal.cloth, pal.clothShade, false, mapBody)
 for (const side of [-1, 1]) {
  const top = legSections(side, 0.005, 0.7, 0.92).map(s => ({ ...s, back: s.back * 0.7 }))
  b.add(loftSections(top, 24), pal.cloth, pal.clothShade, false, mapLeg)
 }

 const armLen = chibi ? 0.2 : 0.466
 for (const side of [-1, 1]) {
  const sx = side * (chibi ? 0.12 : 0.15), sy = mapBody([0, shoulderY === 0.98 ? 1.31 : 1.31, 0])[1]
  const lean = chibi ? 0.42 : 0.2
  const pts = [[sx, sy, 0.0], [sx + side * Math.sin(lean) * armLen * 0.5, sy - Math.cos(lean) * armLen * 0.5, 0.005], [sx + side * Math.sin(lean) * armLen, sy - Math.cos(lean) * armLen, 0.012]]
  const girth = t => table(ARM, t * 0.466, 1) * (chibi ? 1.0 : 1) * (t > 0.92 ? 1.25 : 1)
  b.add(tube(pts, 14, 16, girth, false, 0.92), pal.coat, pal.coatShade)
  const cuffT = 0.86
  const cuff = vec.lerp(pts[0], pts[2], cuffT)
  const end = pts[2]
  b.add(tube([cuff, end], 3, 16, () => girth(0.9) + 0.004, false, 0.95), pal.trim, pal.trimShade)
  const handC = vec.add(end, vec.scale(vec.normalize(vec.sub(end, pts[1])), 0.03 * (chibi ? 1.2 : 1)))
  const hr = chibi ? 0.03 : 0.026
  b.add(tube([vec.add(handC, [0, hr * 0.9, 0]), vec.add(handC, [0, -hr * 0.9, 0])], 6, 14, t => hr * (0.8 + 0.2 * Math.sin(t * Math.PI)), false, 0.7, [0, 0, 1]), pal.skin, pal.skinShade)
 }

 const neck = [[0, mapBody([0, 1.34, 0])[1], -0.012], [0, headBase + 0.012 * head, -0.012]]
 b.add(tube(neck, 3, 18, () => 0.036 * (chibi ? 1.1 : 1), false), pal.skin, pal.skinShade)

 const skull = skullSections(0, 1.405, 1.6205)
 b.add(loftSections(skull, 40), pal.skin, pal.skinShade, false, mapHead)
 for (const side of [-1, 1]) {
  b.add(tube([[side * 0.066 * head, headBase + 0.08 * head, -0.018 * head], [side * 0.078 * head, headBase + 0.1 * head, -0.024 * head]], 2, 12, t => 0.02 * head * (1 - t * 0.3), false, 0.45, [side, 0, 0]), pal.skin, pal.skinShade)
 }
 const nose = [[0, headBase + 0.058 * head, faceZ(0, 1.463) * head + 0.0], [0, headBase + 0.036 * head, faceZ(0, 1.441) * head + 0.004 * head]]
 b.add(tube(nose, 4, 10, t => 0.006 * head * (0.6 + t * 0.6), false, 0.8), pal.skin, pal.skinShade)
 b.add(stroke(-0.012 * head, headBase + 0.024 * head, 0.012 * head, headBase + 0.024 * head, 0.0016 * head, 0.0018), 0xb5646a, 0xb5646a, true)

 const hb = new Builder()
 eye(hb, pal, -1, 0.0368, 1.4892, chibi ? 1.25 : 1)
 eye(hb, pal, 1, 0.0368, 1.4892, chibi ? 1.25 : 1)
 for (let t = 0; t < hb.ix.length; t++) hb.ix[t]
 b.add({ position: hb.v, normal: [], uv: [], index: hb.ix }, 0, 0, true, mapHead)
 const eyeStart = b.base.length - hb.base.length
 for (let t = 0; t < hb.base.length; t++) { b.base[eyeStart + t] = hb.base[t]; b.shade[eyeStart + t] = hb.shade[t] }

 const cap = skullSections(0.009, 1.535, 1.6205).map(s => ({ ...s, wide: s.wide + 0.004, back: s.back + 0.006 }))
 if (chibi) {
  const rows = skullSections(0.014, 1.43, 1.56)
  const backHair = grid(36, rows.length - 1, (u, v) => {
   const f = v * (rows.length - 1), j = Math.min(rows.length - 2, Math.floor(f)), k = f - j
   const s = {}
   for (const key of ['y', 'wide', 'fore', 'back', 'mid', 'power']) s[key] = mix(rows[j][key] ?? (key === 'power' ? 2 : 0), rows[j + 1][key] ?? (key === 'power' ? 2 : 0), k)
   const edge = Math.sin(Math.PI * u) ** 0.5
   const a = Math.PI + 0.02 + u * (Math.PI - 0.04)
   const q = sectionRing(s, a)
   const low = 1.425 + 0.03 * (1 - edge)
   const y = mix(low, s.y, smoothstep(0, 1, v))
   return [q[0] * (0.92 + 0.08 * edge), y, q[2] - 0.004 * edge]
  })
  b.add(backHair, pal.hair, pal.hairShade, false, mapHead)
 }
 b.add(loftSections(cap, 40), pal.hair, pal.hairShade, false, mapHead)
 const hb2 = new Builder()
 bangs(hb2, pal, 1, chibi)
 if (!chibi) hairLocks(hb2, pal, 1, 9, 0.2, 0.03)
 const back = chibi ? [[0, 1.6, -0.075], [0, 1.53, -0.1], [0, 1.46, -0.1], [0, 1.41, -0.085]] : [[0, 1.6, -0.07], [0, 1.5, -0.105], [0, 1.4, -0.11], [0, 1.27, -0.1]]
 if (!chibi) hb2.add(lock(back, 10, t => 0.13 * (1 - t * 0.35), t => 0.03 * (1 - t * 0.5), () => [0, 0, -1]), pal.hair, pal.hairShade)
 for (const side of [-1, 1]) {
  const sideLock = [[side * 0.05, 1.6, 0.03], [side * 0.074, 1.52, 0.045], [side * 0.072, 1.44, 0.04], [side * 0.064, chibi ? 1.42 : 1.33, 0.03]]
  hb2.add(lock(sideLock, 10, t => 0.026 * (1 - t * 0.6), t => 0.012, () => [side, 0, 0.4]), pal.hair, pal.hairShade)
 }
 const hairStart = b.base.length
 b.add({ position: hb2.v, normal: [], uv: [], index: hb2.ix }, 0, 0, false, mapHead)
 for (let t = 0; t < hb2.base.length; t++) { b.base[hairStart + t] = hb2.base[t]; b.shade[hairStart + t] = hb2.shade[t] }
}

function shrine(b, p) {
 const pal = PALETTES[p.palette]
 const w = p.waistWidth
 const field = (x, y, z) => {
  let d = boxField(x, y, z, 0, 0.06, 0, 0.46 * w, 0.06, 0.34)
  d = melt(d, boxField(x, y, z, 0, 0.15, 0, 0.38 * w, 0.035, 0.27), 0.02)
  for (const sx of [-1, 1]) for (const sz of [-1, 1]) d = melt(d, boxField(x, y, z, sx * 0.3 * w, 0.42, sz * 0.2, 0.035, 0.25, 0.035), 0.015)
  d = melt(d, boxField(x, y, z, 0, 0.68, 0, 0.42 * w, 0.03, 0.3), 0.02)
  const roofA = boxField(x, y, z, 0, 0.75, 0, 0.5 * w, 0.035, 0.36)
  const roofB = ball(x, y, z, 0, 0.72, 0, 0.46 * w, 0.2, 0.34)
  d = melt(d, Math.max(roofA, roofB + 0.02), 0.02)
  d = melt(d, ball(x, y, z, 0, 0.81, 0, 0.05, 0.06, 0.05), 0.03)
  d = Math.max(d, -boxField(x, y, z, 0, 0.42, 0.2, 0.2 * w, 0.22, 0.2))
  return d
 }
 const body = carve(field, [-0.56 * w - 0.04, -0.02, -0.42], [0.56 * w + 0.04, 1.02, 0.42], 0.014)
 b.add(body, pal.stone, pal.stoneShade)
 b.add(tube([[0, 0.2, 0.0], [0, 0.62, 0.0]], 6, 4, t => 0.05 * (1 - t * 0.15), false, 0.2, [1, 0, 0]), pal.white, pal.whiteShade)
 b.add(tube([[0, 0.6, 0.0], [0, 0.7, 0.0]], 3, 4, t => 0.05 * (1 - t), false, 0.2, [1, 0, 0]), pal.white, pal.whiteShade)
 b.add(tube([[-0.1, 0.2, 0], [0.1, 0.2, 0]], 2, 10, () => 0.014, false, 0.6), pal.gold, pal.goldShade)
 b.add(tube([[0, 0.1, 0], [0, 0.2, 0]], 2, 12, () => 0.016, false), pal.trim, pal.trimShade)
 b.add(ball0(0, 0.088, 0, 0.024), pal.gold, pal.goldShade)
 const ring = []
 for (let i = 0; i <= 24; i++) { const a = i / 24 * TAU; ring.push([Math.cos(a) * 0.1, 0.76, Math.sin(a) * 0.1 - 0.0]) }
 b.add(tube(ring, 48, 8, () => 0.008, true), pal.jade, pal.jadeShade)
 const pedestal = loftSections([{ y: 0.185, wide: 0.07, fore: 0.07, back: 0.07 }, { y: 0.2, wide: 0.06, fore: 0.06, back: 0.06 }, { y: 0.215, wide: 0.05, fore: 0.05, back: 0.05 }], 20)
 b.add(pedestal, pal.gold, pal.goldShade)
}

function ball0(cx, cy, cz, r) {
 return grid(16, 10, (u, v) => {
  const a = u * TAU, t = v * Math.PI
  return [cx + Math.sin(t) * Math.cos(a) * r, cy - Math.cos(t) * r, cz + Math.sin(t) * Math.sin(a) * r]
 }, true)
}

function normalizeOutput(obj, height) {
 let lo = [Infinity, Infinity, Infinity], hi = [-Infinity, -Infinity, -Infinity]
 for (let i = 0; i < obj.v.length; i += 3) for (let k = 0; k < 3; k++) { lo[k] = Math.min(lo[k], obj.v[i + k]); hi[k] = Math.max(hi[k], obj.v[i + k]) }
 const s = height / Math.max(1e-9, hi[1] - lo[1])
 const cx = (lo[0] + hi[0]) / 2, cz = (lo[2] + hi[2]) / 2, cy = (lo[1] + hi[1]) / 2
 const v = new Array(obj.v.length)
 for (let i = 0; i < obj.v.length; i += 3) { v[i] = (obj.v[i] - cx) * s; v[i + 1] = (obj.v[i + 1] - cy) * s; v[i + 2] = (obj.v[i + 2] - cz) * s }
 return { v, ix: obj.ix, colors: obj.colors }
}

export function sculpt(recipe = 'anime_pilot', params = {}) {
 if (!RECIPES[recipe]) throw Error('unknown recipe')
 const p = clean(recipe, params)
 const b = new Builder()
 if (recipe === 'carved_shrine') shrine(b, p)
 else figure(b, p, recipe === 'chibi_hero')
 const out = b.finish(p.cel)
 if (!out.ix.length) throw Error('empty sculpt')
 return normalizeOutput(out, p.height)
}

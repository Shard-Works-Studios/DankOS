const LEN_BASE = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258]
const LEN_EXTRA = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0]
const DIST_BASE = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577]
const DIST_EXTRA = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13]
const ORDER = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15]

function huffman(lengths) {
 const counts = new Array(16).fill(0)
 for (const l of lengths) if (l) counts[l]++
 const next = new Array(16).fill(0)
 let code = 0
 for (let bits = 1; bits <= 15; bits++) { code = (code + counts[bits - 1]) << 1; next[bits] = code }
 const map = new Map()
 for (let sym = 0; sym < lengths.length; sym++) {
  const l = lengths[sym]
  if (!l) continue
  map.set((l << 16) | next[l], sym)
  next[l]++
 }
 return map
}

export function inflate(src) {
 let pos = 0, bitBuf = 0, bitCount = 0
 const out = []
 const bits = n => {
  while (bitCount < n) {
   if (pos >= src.length) throw Error('truncated')
   bitBuf |= src[pos++] << bitCount
   bitCount += 8
  }
  const v = bitBuf & ((1 << n) - 1)
  bitBuf >>>= n
  bitCount -= n
  return v
 }
 const symbol = map => {
  let code = 0
  for (let l = 1; l <= 15; l++) {
   code = (code << 1) | bits(1)
   const s = map.get((l << 16) | code)
   if (s !== undefined) return s
  }
  throw Error('bad code')
 }
 let fixedLit = null, fixedDist = null
 for (;;) {
  const last = bits(1), type = bits(2)
  if (type === 0) {
   bitBuf = 0
   bitCount = 0
   const len = src[pos] | (src[pos + 1] << 8)
   pos += 4
   for (let i = 0; i < len; i++) out.push(src[pos++])
  } else {
   let lit, dist
   if (type === 1) {
    if (!fixedLit) {
     const ll = new Array(288)
     for (let i = 0; i < 288; i++) ll[i] = i < 144 ? 8 : i < 256 ? 9 : i < 280 ? 7 : 8
     fixedLit = huffman(ll)
     fixedDist = huffman(new Array(30).fill(5))
    }
    lit = fixedLit
    dist = fixedDist
   } else if (type === 2) {
    const hlit = bits(5) + 257, hdist = bits(5) + 1, hclen = bits(4) + 4
    const cl = new Array(19).fill(0)
    for (let i = 0; i < hclen; i++) cl[ORDER[i]] = bits(3)
    const clMap = huffman(cl)
    const lengths = []
    while (lengths.length < hlit + hdist) {
     const s = symbol(clMap)
     if (s < 16) lengths.push(s)
     else if (s === 16) { const prev = lengths[lengths.length - 1]; for (let r = bits(2) + 3; r > 0; r--) lengths.push(prev) }
     else if (s === 17) { for (let r = bits(3) + 3; r > 0; r--) lengths.push(0) }
     else { for (let r = bits(7) + 11; r > 0; r--) lengths.push(0) }
    }
    lit = huffman(lengths.slice(0, hlit))
    dist = huffman(lengths.slice(hlit))
   } else throw Error('bad block')
   for (;;) {
    const s = symbol(lit)
    if (s < 256) { out.push(s); continue }
    if (s === 256) break
    const li = s - 257
    const len = LEN_BASE[li] + bits(LEN_EXTRA[li])
    const ds = symbol(dist)
    const d = DIST_BASE[ds] + bits(DIST_EXTRA[ds])
    let from = out.length - d
    for (let i = 0; i < len; i++) out.push(out[from++])
   }
  }
  if (last) break
 }
 return Uint8Array.from(out)
}

function paeth(a, b, c) {
 const p = a + b - c, pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c)
 return pa <= pb && pa <= pc ? a : pb <= pc ? b : c
}

function decodePNG(bytes) {
 let pos = 8, w = 0, h = 0, depth = 0, ctype = 0, interlace = 0
 let palette = null, trns = null
 const idat = []
 while (pos + 8 <= bytes.length) {
  const len = (bytes[pos] << 24 | bytes[pos + 1] << 16 | bytes[pos + 2] << 8 | bytes[pos + 3]) >>> 0
  const type = String.fromCharCode(bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7])
  const body = bytes.subarray(pos + 8, pos + 8 + len)
  if (type === 'IHDR') {
   w = (body[0] << 24 | body[1] << 16 | body[2] << 8 | body[3]) >>> 0
   h = (body[4] << 24 | body[5] << 16 | body[6] << 8 | body[7]) >>> 0
   depth = body[8]
   ctype = body[9]
   interlace = body[12]
  } else if (type === 'PLTE') palette = body
  else if (type === 'tRNS') trns = body
  else if (type === 'IDAT') idat.push(body)
  else if (type === 'IEND') break
  pos += 12 + len
 }
 if (!w || !h || w * h > 64e6) throw Error('bad png')
 let zlen = 0
 for (const c of idat) zlen += c.length
 const z = new Uint8Array(zlen)
 let zp = 0
 for (const c of idat) { z.set(c, zp); zp += c.length }
 const raw = inflate(z.subarray(2))
 const channels = { 0: 1, 2: 3, 3: 1, 4: 2, 6: 4 }[ctype]
 if (!channels) throw Error('png color')
 const rgba = new Uint8ClampedArray(w * h * 4)
 const passes = interlace ? [[0, 0, 8, 8], [4, 0, 8, 8], [0, 4, 4, 8], [2, 0, 4, 4], [0, 2, 2, 4], [1, 0, 2, 2], [0, 1, 1, 2]] : [[0, 0, 1, 1]]
 let rp = 0
 for (const [x0, y0, dx, dy] of passes) {
  const pw = Math.ceil((w - x0) / dx), ph = Math.ceil((h - y0) / dy)
  if (pw <= 0 || ph <= 0) continue
  const bpp = Math.max(1, (channels * depth) >> 3)
  const stride = Math.ceil(pw * channels * depth / 8)
  let prev = new Uint8Array(stride)
  for (let y = 0; y < ph; y++) {
   const filter = raw[rp++]
   const line = raw.slice(rp, rp + stride)
   rp += stride
   for (let i = 0; i < stride; i++) {
    const a = i >= bpp ? line[i - bpp] : 0, b = prev[i], c = i >= bpp ? prev[i - bpp] : 0
    if (filter === 1) line[i] = (line[i] + a) & 255
    else if (filter === 2) line[i] = (line[i] + b) & 255
    else if (filter === 3) line[i] = (line[i] + ((a + b) >> 1)) & 255
    else if (filter === 4) line[i] = (line[i] + paeth(a, b, c)) & 255
   }
   for (let x = 0; x < pw; x++) {
    const sample = ch => {
     if (depth === 8) return line[x * channels + ch]
     if (depth === 16) return line[(x * channels + ch) * 2]
     const bit = (x * channels + ch) * depth
     const v = (line[bit >> 3] >> (8 - depth - (bit & 7))) & ((1 << depth) - 1)
     return ctype === 3 ? v : Math.round(v * 255 / ((1 << depth) - 1))
    }
    let r, g, b, a = 255
    if (ctype === 0) { r = g = b = sample(0) }
    else if (ctype === 4) { r = g = b = sample(0); a = sample(1) }
    else if (ctype === 2) { r = sample(0); g = sample(1); b = sample(2) }
    else if (ctype === 6) { r = sample(0); g = sample(1); b = sample(2); a = sample(3) }
    else {
     const idx = sample(0)
     r = palette[idx * 3]; g = palette[idx * 3 + 1]; b = palette[idx * 3 + 2]
     if (trns && idx < trns.length) a = trns[idx]
    }
    const o = ((y0 + y * dy) * w + x0 + x * dx) * 4
    rgba[o] = r; rgba[o + 1] = g; rgba[o + 2] = b; rgba[o + 3] = a
   }
   prev = line
  }
 }
 return { width: w, height: h, data: rgba }
}

const ZZ = [0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63]
const COS = Array.from({ length: 8 }, (_, x) => Array.from({ length: 8 }, (_, u) => Math.cos((2 * x + 1) * u * Math.PI / 16) * (u ? 0.5 : 0.5 / Math.SQRT2)))

function decodeJPEG(bytes) {
 let pos = 2
 const qt = [], dc = [], ac = []
 let frame = null, restart = 0
 const u16 = () => (bytes[pos] << 8) | bytes[pos + 1]
 while (pos < bytes.length) {
  if (bytes[pos] !== 0xff) { pos++; continue }
  const marker = bytes[pos + 1]
  pos += 2
  if (marker === 0xd8 || marker === 0x01 || (marker >= 0xd0 && marker <= 0xd7)) continue
  if (marker === 0xd9) break
  const len = u16()
  const end = pos + len
  if (marker === 0xdb) {
   let p = pos + 2
   while (p < end) {
    const prec = bytes[p] >> 4, id = bytes[p] & 15
    p++
    const t = new Float64Array(64)
    for (let i = 0; i < 64; i++) { t[ZZ[i]] = prec ? (bytes[p] << 8) | bytes[p + 1] : bytes[p]; p += prec ? 2 : 1 }
    qt[id] = t
   }
  } else if (marker === 0xc4) {
   let p = pos + 2
   while (p < end) {
    const cls = bytes[p] >> 4, id = bytes[p] & 15
    p++
    const counts = Array.from(bytes.subarray(p, p + 16))
    p += 16
    const map = new Map()
    let code = 0, k = 0
    for (let l = 1; l <= 16; l++) {
     for (let i = 0; i < counts[l - 1]; i++) { map.set((l << 16) | code, bytes[p + k]); code++; k++ }
     code <<= 1
    }
    p += k
    ;(cls ? ac : dc)[id] = map
   }
  } else if (marker === 0xc0 || marker === 0xc1) {
   const comps = []
   const n = bytes[pos + 7]
   for (let i = 0; i < n; i++) { const o = pos + 8 + i * 3; comps.push({ id: bytes[o], h: bytes[o + 1] >> 4, v: bytes[o + 1] & 15, q: bytes[o + 2] }) }
   frame = { h: (bytes[pos + 3] << 8) | bytes[pos + 4], w: (bytes[pos + 5] << 8) | bytes[pos + 6], comps }
  } else if (marker >= 0xc2 && marker <= 0xcf && marker !== 0xc4 && marker !== 0xc8 && marker !== 0xcc) throw Error('progressive jpeg')
  else if (marker === 0xdd) restart = u16()
  else if (marker === 0xda) {
   if (!frame) throw Error('no frame')
   const n = bytes[pos + 2]
   const scan = []
   for (let i = 0; i < n; i++) { const id = bytes[pos + 3 + i * 2], t = bytes[pos + 4 + i * 2]; scan.push({ comp: frame.comps.find(c => c.id === id), dc: t >> 4, ac: t & 15 }) }
   return scanJPEG(bytes, end, frame, scan, qt, dc, ac, restart)
  }
  pos = end
 }
 throw Error('bad jpeg')
}

function scanJPEG(bytes, start, frame, scan, qt, dcTables, acTables, restart) {
 let pos = start, bitBuf = 0, bitCount = 0
 const bit = () => {
  if (!bitCount) {
   let b = bytes[pos++]
   if (b === 0xff) { const n = bytes[pos]; if (n === 0) pos++; else throw Error('jpeg marker') }
   bitBuf = b
   bitCount = 8
  }
  bitCount--
  return (bitBuf >> bitCount) & 1
 }
 const receive = n => { let v = 0; for (let i = 0; i < n; i++) v = (v << 1) | bit(); return v }
 const extend = (v, n) => n && v < (1 << (n - 1)) ? v - (1 << n) + 1 : v
 const symbol = map => {
  let code = 0
  for (let l = 1; l <= 16; l++) { code = (code << 1) | bit(); const s = map.get((l << 16) | code); if (s !== undefined) return s }
  throw Error('jpeg code')
 }
 const maxH = Math.max(...frame.comps.map(c => c.h)), maxV = Math.max(...frame.comps.map(c => c.v))
 const mcusX = Math.ceil(frame.w / (8 * maxH)), mcusY = Math.ceil(frame.h / (8 * maxV))
 for (const c of frame.comps) { c.bw = mcusX * c.h; c.plane = new Float32Array(c.bw * 8 * mcusY * c.v * 8); c.pred = 0 }
 const block = new Float64Array(64), tmp = new Float64Array(64)
 const idct = (comp, bx, by) => {
  for (let y = 0; y < 8; y++) for (let x = 0; x < 8; x++) { let s = 0; for (let u = 0; u < 8; u++) s += COS[x][u] * block[y * 8 + u]; tmp[y * 8 + x] = s }
  const stride = comp.bw * 8
  for (let x = 0; x < 8; x++) for (let y = 0; y < 8; y++) { let s = 0; for (let v = 0; v < 8; v++) s += COS[y][v] * tmp[v * 8 + x]; comp.plane[(by * 8 + y) * stride + bx * 8 + x] = s + 128 }
 }
 let count = 0
 for (let my = 0; my < mcusY; my++) for (let mx = 0; mx < mcusX; mx++) {
  if (restart && count === restart) {
   bitCount = 0
   while (pos < bytes.length && !(bytes[pos] === 0xff && bytes[pos + 1] >= 0xd0 && bytes[pos + 1] <= 0xd7)) pos++
   pos += 2
   for (const c of frame.comps) c.pred = 0
   count = 0
  }
  count++
  for (const s of scan) {
   const c = s.comp
   for (let vy = 0; vy < c.v; vy++) for (let hx = 0; hx < c.h; hx++) {
    block.fill(0)
    const t = symbol(dcTables[s.dc])
    c.pred += extend(receive(t), t)
    block[0] = c.pred * qt[c.q][0]
    let k = 1
    while (k < 64) {
     const rs = symbol(acTables[s.ac]), r = rs >> 4, size = rs & 15
     if (!size) { if (r === 15) { k += 16; continue } break }
     k += r
     block[ZZ[k]] = extend(receive(size), size) * qt[c.q][ZZ[k]]
     k++
    }
    idct(c, mx * c.h + hx, my * c.v + vy)
   }
  }
 }
 const w = frame.w, h = frame.h
 const rgba = new Uint8ClampedArray(w * h * 4)
 const sample = (c, x, y) => {
  const sx = Math.min(c.bw * 8 - 1, Math.floor((x + 0.5) * c.h / maxH)), sy = Math.floor((y + 0.5) * c.v / maxV)
  return c.plane[Math.min(sy, mcusY * c.v * 8 - 1) * c.bw * 8 + sx]
 }
 for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
  const o = (y * w + x) * 4
  if (frame.comps.length === 1) { const g = sample(frame.comps[0], x, y); rgba[o] = rgba[o + 1] = rgba[o + 2] = g }
  else {
   const Y = sample(frame.comps[0], x, y), Cb = sample(frame.comps[1], x, y) - 128, Cr = sample(frame.comps[2], x, y) - 128
   rgba[o] = Y + 1.402 * Cr
   rgba[o + 1] = Y - 0.344136 * Cb - 0.714136 * Cr
   rgba[o + 2] = Y + 1.772 * Cb
  }
  rgba[o + 3] = 255
 }
 return { width: w, height: h, data: rgba }
}

export function decodeImage(input) {
 if (input && input.data && input.width && input.height) return { width: input.width, height: input.height, data: input.data }
 const bytes = input instanceof Uint8Array ? input : new Uint8Array(input.buffer ?? input)
 if (bytes[0] === 0x89 && bytes[1] === 0x50) return decodePNG(bytes)
 if (bytes[0] === 0xff && bytes[1] === 0xd8) return decodeJPEG(bytes)
 throw Error('unsupported image')
}

export function buildFrom2DImage(input, options = {}) {
 const img = decodeImage(input)
 const limit = options.resolution ?? 88
 const scale = Math.min(1, limit / Math.max(img.width, img.height))
 const w = Math.max(2, Math.round(img.width * scale)), h = Math.max(2, Math.round(img.height * scale))
 const px = new Float32Array(w * h * 4)
 for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
  const sx0 = Math.floor(x / scale), sx1 = Math.max(sx0 + 1, Math.floor((x + 1) / scale))
  const sy0 = Math.floor(y / scale), sy1 = Math.max(sy0 + 1, Math.floor((y + 1) / scale))
  let r = 0, g = 0, b = 0, a = 0, n = 0
  for (let sy = sy0; sy < Math.min(img.height, sy1); sy++) for (let sx = sx0; sx < Math.min(img.width, sx1); sx++) {
   const o = (sy * img.width + sx) * 4
   r += img.data[o]; g += img.data[o + 1]; b += img.data[o + 2]; a += img.data[o + 3]; n++
  }
  const o = (y * w + x) * 4
  px[o] = r / n; px[o + 1] = g / n; px[o + 2] = b / n; px[o + 3] = a / n
 }
 let transparent = 0
 for (let i = 0; i < w * h; i++) if (px[i * 4 + 3] < 128) transparent++
 const corners = [0, w - 1, (h - 1) * w, h * w - 1]
 const bg = [0, 1, 2].map(k => corners.reduce((s, c) => s + px[c * 4 + k], 0) / 4)
 const mask = new Uint8Array(w * h)
 for (let i = 0; i < w * h; i++) {
  const o = i * 4
  if (px[o + 3] < 128) continue
  if (transparent > w * h * 0.02) { mask[i] = 1; continue }
  const d = Math.abs(px[o] - bg[0]) + Math.abs(px[o + 1] - bg[1]) + Math.abs(px[o + 2] - bg[2])
  mask[i] = d > 48 ? 1 : 0
 }
 let inside = 0
 for (const m of mask) inside += m
 if (inside < 4) mask.fill(1)
 const dist = new Float32Array(w * h).fill(Infinity)
 for (let i = 0; i < w * h; i++) {
  const x = i % w, y = (i / w) | 0
  if (!mask[i] || x === 0 || y === 0 || x === w - 1 || y === h - 1) dist[i] = mask[i] ? 1 : 0
 }
 for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
  const i = y * w + x
  if (x) dist[i] = Math.min(dist[i], dist[i - 1] + 1)
  if (y) dist[i] = Math.min(dist[i], dist[i - w] + 1)
  if (x && y) dist[i] = Math.min(dist[i], dist[i - w - 1] + 1.414)
  if (x < w - 1 && y) dist[i] = Math.min(dist[i], dist[i - w + 1] + 1.414)
 }
 for (let y = h - 1; y >= 0; y--) for (let x = w - 1; x >= 0; x--) {
  const i = y * w + x
  if (x < w - 1) dist[i] = Math.min(dist[i], dist[i + 1] + 1)
  if (y < h - 1) dist[i] = Math.min(dist[i], dist[i + w] + 1)
  if (x < w - 1 && y < h - 1) dist[i] = Math.min(dist[i], dist[i + w + 1] + 1.414)
  if (x && y < h - 1) dist[i] = Math.min(dist[i], dist[i + w - 1] + 1.414)
 }
 let maxD = 1
 for (let i = 0; i < w * h; i++) if (mask[i]) maxD = Math.max(maxD, dist[i])
 const depth = options.depth ?? 0.35
 const heightAt = i => {
  if (!mask[i]) return 0
  const o = i * 4
  const lum = (0.299 * px[o] + 0.587 * px[o + 1] + 0.114 * px[o + 2]) / 255
  return Math.sqrt(Math.min(1, dist[i] / maxD)) * depth + lum * 0.04
 }
 const unit = 100 / Math.max(w, h)
 const v = [], ix = [], colors = []
 const front = new Int32Array(w * h).fill(-1), back = new Int32Array(w * h).fill(-1)
 const colorAt = i => { const o = i * 4; return (Math.round(px[o]) << 16) | (Math.round(px[o + 1]) << 8) | Math.round(px[o + 2]) }
 const solidAt = i => {
  const x = i % w, y = (i / w) | 0
  let best = i, bestD = dist[i]
  for (let dy = -2; dy <= 2; dy++) for (let dx = -2; dx <= 2; dx++) {
   const nx = x + dx, ny = y + dy
   if (nx < 0 || ny < 0 || nx >= w || ny >= h) continue
   const j = ny * w + nx
   if (mask[j] && dist[j] > bestD) { best = j; bestD = dist[j] }
  }
  return colorAt(best)
 }
 const addV = (x, y, z) => { v.push((x - (w - 1) / 2) * unit, ((h - 1) / 2 - y) * unit, z * 100); return v.length / 3 - 1 }
 for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
  const i = y * w + x
  if (!mask[i]) continue
  const z = heightAt(i)
  front[i] = addV(x, y, z)
  back[i] = addV(x, y, -z * 0.85 - 0.02)
 }
 const tri = (a, b, c, col) => { if (a < 0 || b < 0 || c < 0) return; ix.push(a, b, c); colors.push(col) }
 for (let y = 0; y < h - 1; y++) for (let x = 0; x < w - 1; x++) {
  const a = y * w + x, b = a + 1, c = a + w, d = c + 1
  const cells = [a, b, c, d]
  if (cells.filter(i => mask[i]).length < 3) continue
  const col = colorAt(cells.find(i => mask[i]))
  if (mask[a] && mask[b] && mask[c]) { tri(front[a], front[c], front[b], col); tri(back[a], back[b], back[c], col) }
  if (mask[b] && mask[c] && mask[d]) { tri(front[b], front[c], front[d], colorAt(d)); tri(back[b], back[d], back[c], colorAt(d)) }
  else if (mask[a] && mask[b] && mask[d] && !mask[c]) { tri(front[a], front[d], front[b], col); tri(back[a], back[b], back[d], col) }
  else if (mask[a] && mask[c] && mask[d] && !mask[b]) { tri(front[a], front[c], front[d], col); tri(back[a], back[d], back[c], col) }
 }
 const outside = i => i < 0 || !mask[i]
 const wall = (i, j, col) => {
  tri(front[i], back[i], front[j], col)
  tri(front[j], back[i], back[j], col)
 }
 for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
  const i = y * w + x
  if (!mask[i]) continue
  if (x < w - 1 && mask[i + 1]) {
   const up = y === 0 ? -1 : i - w, upR = y === 0 ? -1 : i - w + 1
   const dn = y === h - 1 ? -1 : i + w, dnR = y === h - 1 ? -1 : i + w + 1
   if (outside(up) || outside(upR)) wall(i + 1, i, solidAt(i))
   if (outside(dn) || outside(dnR)) wall(i, i + 1, solidAt(i))
  }
  if (y < h - 1 && mask[i + w]) {
   const lf = x === 0 ? -1 : i - 1, lfD = x === 0 ? -1 : i + w - 1
   const rt = x === w - 1 ? -1 : i + 1, rtD = x === w - 1 ? -1 : i + w + 1
   if (outside(lf) || outside(lfD)) wall(i, i + w, solidAt(i))
   if (outside(rt) || outside(rtD)) wall(i + w, i, solidAt(i))
  }
 }
 if (!ix.length) throw Error('empty image model')
 return { v, ix, colors }
}

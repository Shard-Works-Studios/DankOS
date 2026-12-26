
export const POSE_NAMES = ['neutral', 'idle', 'wave', 'run', 'combat', 'crouch']

export const JOINT_GROUPS = {
 Root: ['Root', 'Pelvis'],
 Spine: ['Spine1', 'Spine2', 'Spine3', 'Spine4'],
 Head: ['Neck1', 'Neck2', 'Head', 'Jaw', 'EyeL', 'EyeR', 'BrowL', 'BrowR'],
 LeftArm: ['ClavicleL', 'UpperArmL', 'UpperArmTwistL', 'ForearmL', 'ForearmTwistL', 'HandL'],
 RightArm: ['ClavicleR', 'UpperArmR', 'UpperArmTwistR', 'ForearmR', 'ForearmTwistR', 'HandR'],
 LeftFingers: [],
 RightFingers: [],
 LeftLeg: ['ThighL', 'ThighTwistL', 'ShinL', 'ShinTwistL', 'FootL', 'BallL', 'ToeL'],
 RightLeg: ['ThighR', 'ThighTwistR', 'ShinR', 'ShinTwistR', 'FootR', 'BallR', 'ToeR'],
 Hair: ['HairFront1', 'HairFront2', 'HairLeft1', 'HairLeft2', 'HairRight1', 'HairRight2', 'HairBack1', 'HairBack2'],
 Coat: ['CoatFront1', 'CoatFront2', 'CoatBack1', 'CoatBack2', 'CoatLeft1', 'CoatLeft2', 'CoatRight1', 'CoatRight2', 'CoatBackLeft1', 'CoatBackLeft2']
}

const FINGERS = ['Thumb', 'Index', 'Middle', 'Ring', 'Pinky']
for (const side of ['L', 'R']) for (const f of FINGERS) for (let k = 1; k <= 3; k++) JOINT_GROUPS[side === 'L' ? 'LeftFingers' : 'RightFingers'].push(f + side + k)
export const GROUP_NAMES = Object.keys(JOINT_GROUPS)

function boundsOf(mesh) {
 if (mesh && mesh.min && mesh.max) return { min: mesh.min, max: mesh.max }
 const v = mesh.v ?? mesh
 let min = [Infinity, Infinity, Infinity], max = [-Infinity, -Infinity, -Infinity]
 for (let i = 0; i < v.length; i += 3) for (let k = 0; k < 3; k++) { min[k] = Math.min(min[k], v[i + k]); max[k] = Math.max(max[k], v[i + k]) }
 return { min, max }
}

export function buildSkeleton88(bounds) {
 const b = boundsOf(bounds ?? { min: [-25, -50, -15], max: [25, 50, 15] })
 const H = Math.max(1e-6, b.max[1] - b.min[1])
 const W = Math.max(1e-6, b.max[0] - b.min[0])
 const D = Math.max(1e-6, b.max[2] - b.min[2])
 const cx = (b.min[0] + b.max[0]) / 2, cz = (b.min[2] + b.max[2]) / 2
 const y = f => b.min[1] + f * H
 const x = f => cx + f * W
 const z = f => cz + f * D
 const joints = []
 const add = (name, parent, px, py, pz) => { joints.push({ name, parent: parent < 0 ? -1 : parent, position: [px, py, pz] }); return joints.length - 1 }
 const id = name => joints.findIndex(j => j.name === name)
 const root = add('Root', -1, cx, y(0), cz)
 const pelvis = add('Pelvis', root, cx, y(0.52), cz)
 let prev = pelvis
 for (let i = 1; i <= 4; i++) prev = add('Spine' + i, prev, cx, y(0.52 + i * 0.055), cz)
 const neck1 = add('Neck1', prev, cx, y(0.77), cz)
 const neck2 = add('Neck2', neck1, cx, y(0.80), cz)
 const head = add('Head', neck2, cx, y(0.86), cz)
 add('Jaw', head, cx, y(0.82), z(0.18))
 add('EyeL', head, x(-0.06), y(0.88), z(0.22))
 add('EyeR', head, x(0.06), y(0.88), z(0.22))
 add('BrowL', head, x(-0.06), y(0.91), z(0.22))
 add('BrowR', head, x(0.06), y(0.91), z(0.22))
 for (const [side, s] of [['L', -1], ['R', 1]]) {
  const clav = add('Clavicle' + side, id('Spine4'), x(s * 0.06), y(0.74), cz)
  const upper = add('UpperArm' + side, clav, x(s * 0.16), y(0.72), cz)
  const upperTwist = add('UpperArmTwist' + side, upper, x(s * 0.22), y(0.64), cz)
  const fore = add('Forearm' + side, upperTwist, x(s * 0.27), y(0.56), cz)
  const foreTwist = add('ForearmTwist' + side, fore, x(s * 0.31), y(0.49), cz)
  const hand = add('Hand' + side, foreTwist, x(s * 0.34), y(0.43), cz)
  FINGERS.forEach((f, fi) => {
   const spread = (fi - 2) * 0.018
   let p = hand
   for (let k = 1; k <= 3; k++) {
    const fx = f === 'Thumb' ? s * (0.36 + k * 0.012) : s * (0.37 + k * 0.016)
    const fy = f === 'Thumb' ? 0.44 - k * 0.006 : 0.43 - k * 0.012
    const fz = f === 'Thumb' ? 0.05 : spread * 0.7
    p = add(f + side + k, p, x(fx), y(fy), z(fz))
   }
  })
 }
 for (const [side, s] of [['L', -1], ['R', 1]]) {
  const thigh = add('Thigh' + side, pelvis, x(s * 0.07), y(0.50), cz)
  const thighTwist = add('ThighTwist' + side, thigh, x(s * 0.075), y(0.38), cz)
  const shin = add('Shin' + side, thighTwist, x(s * 0.08), y(0.27), cz)
  const shinTwist = add('ShinTwist' + side, shin, x(s * 0.08), y(0.15), cz)
  const foot = add('Foot' + side, shinTwist, x(s * 0.08), y(0.05), cz)
  const ball = add('Ball' + side, foot, x(s * 0.08), y(0.02), z(0.12))
  add('Toe' + side, ball, x(s * 0.08), y(0.015), z(0.22))
 }
 const hair = [['Front', 0, 0.2], ['Left', -0.16, -0.02], ['Right', 0.16, -0.02], ['Back', 0, -0.2]]
 for (const [name, hx, hz] of hair) {
  const h1 = add('Hair' + name + '1', head, x(hx), y(0.95), z(hz))
  add('Hair' + name + '2', h1, x(hx * 1.1), y(0.86), z(hz * 1.2))
 }
 const coat = [['Front', 0, 0.34], ['Back', 0, -0.34], ['Left', -0.36, 0], ['Right', 0.36, 0], ['BackLeft', -0.26, -0.26]]
 for (const [name, hx, hz] of coat) {
  const c1 = add('Coat' + name + '1', pelvis, x(hx * 0.72), y(0.46), z(hz * 0.72))
  add('Coat' + name + '2', c1, x(hx), y(0.36), z(hz))
 }
 if (joints.length !== 88) throw Error('skeleton joint count ' + joints.length)
 const children = joints.map(() => [])
 joints.forEach((j, i) => { if (j.parent >= 0) children[j.parent].push(i) })
 return { joints, children, bounds: b }
}

function segDist(p, a, b) {
 const ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]]
 const ap = [p[0] - a[0], p[1] - a[1], p[2] - a[2]]
 const l2 = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2]
 const t = l2 < 1e-12 ? 0 : Math.max(0, Math.min(1, (ap[0] * ab[0] + ap[1] * ab[1] + ap[2] * ab[2]) / l2))
 return Math.hypot(ap[0] - ab[0] * t, ap[1] - ab[1] * t, ap[2] - ab[2] * t)
}

function nearestOnSegment(p, a, b) {
 const ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]]
 const ap = [p[0] - a[0], p[1] - a[1], p[2] - a[2]]
 const l2 = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2]
 const t = l2 < 1e-12 ? 0 : Math.max(0, Math.min(1, (ap[0] * ab[0] + ap[1] * ab[1] + ap[2] * ab[2]) / l2))
 return [a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t]
}

function weldMap(v) {
 const n = v.length / 3
 const map = new Int32Array(n)
 const seen = new Map()
 let count = 0
 for (let i = 0; i < n; i++) {
  const key = Math.round(v[i * 3] * 1e4) + ',' + Math.round(v[i * 3 + 1] * 1e4) + ',' + Math.round(v[i * 3 + 2] * 1e4)
  let id = seen.get(key)
  if (id === undefined) { id = count++; seen.set(key, id) }
  map[i] = id
 }
 return { map, count }
}

function surfaceGraph(mesh, map, count) {
 const adj = Array.from({ length: count }, () => [])
 const pos = new Float64Array(count * 3)
 for (let i = 0; i < map.length; i++) { const w = map[i]; pos[w * 3] = mesh.v[i * 3]; pos[w * 3 + 1] = mesh.v[i * 3 + 1]; pos[w * 3 + 2] = mesh.v[i * 3 + 2] }
 const ix = mesh.ix
 const link = (a, b) => { if (a !== b) { adj[a].push(b); adj[b].push(a) } }
 for (let t = 0; t + 2 < ix.length; t += 3) {
  const a = map[ix[t]], b = map[ix[t + 1]], c = map[ix[t + 2]]
  link(a, b); link(b, c); link(c, a)
 }
 return { adj, pos }
}

class Heap {
 constructor() { this.d = []; this.i = [] }
 get size() { return this.d.length }
 push(dist, node) {
  this.d.push(dist); this.i.push(node)
  let k = this.d.length - 1
  while (k > 0) {
   const p = (k - 1) >> 1
   if (this.d[p] <= this.d[k]) break
   this.swap(p, k); k = p
  }
 }
 pop() {
  const top = [this.d[0], this.i[0]]
  const ld = this.d.pop(), li = this.i.pop()
  if (this.d.length) {
   this.d[0] = ld; this.i[0] = li
   let k = 0
   for (;;) {
    const l = k * 2 + 1, r = l + 1
    let m = k
    if (l < this.d.length && this.d[l] < this.d[m]) m = l
    if (r < this.d.length && this.d[r] < this.d[m]) m = r
    if (m === k) break
    this.swap(m, k); k = m
   }
  }
  return top
 }
 swap(a, b) {
  const d = this.d[a]; this.d[a] = this.d[b]; this.d[b] = d
  const i = this.i[a]; this.i[a] = this.i[b]; this.i[b] = i
 }
}

function geodesic(graph, seeds) {
 const { adj, pos } = graph
 const dist = new Float64Array(adj.length).fill(Infinity)
 const heap = new Heap()
 for (const [node, d] of seeds) if (d < dist[node]) { dist[node] = d; heap.push(d, node) }
 while (heap.size) {
  const [d, node] = heap.pop()
  if (d > dist[node]) continue
  for (const nb of adj[node]) {
   const nd = d + Math.hypot(pos[nb * 3] - pos[node * 3], pos[nb * 3 + 1] - pos[node * 3 + 1], pos[nb * 3 + 2] - pos[node * 3 + 2])
   if (nd < dist[nb]) { dist[nb] = nd; heap.push(nd, nb) }
  }
 }
 return dist
}

export function bindWeights(mesh, skeleton) {
 const joints = skeleton.joints
 const segs = joints.map((j, i) => {
  const kids = skeleton.children[i]
  const end = kids.length ? joints[kids[0]].position : j.parent >= 0 ? [j.position[0] * 2 - joints[j.parent].position[0], j.position[1] * 2 - joints[j.parent].position[1], j.position[2] * 2 - joints[j.parent].position[2]] : j.position
  return [j.position, end]
 })
 const n = mesh.v.length / 3
 const indices = new Uint16Array(n * 4), weights = new Float32Array(n * 4)
 const H = Math.max(1e-6, skeleton.bounds.max[1] - skeleton.bounds.min[1])
 const eps = (H * 0.02) ** 2
 const { map, count } = weldMap(mesh.v)
 const graph = surfaceGraph(mesh, map, count)
 const geo = joints.map(() => null)
 for (let j = 0; j < joints.length; j++) {
  if (joints[j].name === 'Root') continue
  const seeds = []
  let nearest = -1, nearestD = Infinity
  for (let w = 0; w < count; w++) {
   const p = [graph.pos[w * 3], graph.pos[w * 3 + 1], graph.pos[w * 3 + 2]]
   const d = segDist(p, segs[j][0], segs[j][1])
   if (d < nearestD) { nearestD = d; nearest = w }
   if (d <= H * 0.035) seeds.push([w, d])
  }
  if (!seeds.length && nearest >= 0) seeds.push([nearest, nearestD])
  geo[j] = geodesic(graph, seeds)
 }
 for (let vi = 0; vi < n; vi++) {
  const p = [mesh.v[vi * 3], mesh.v[vi * 3 + 1], mesh.v[vi * 3 + 2]]
  const w0 = map[vi]
  const best = []
  for (let j = 0; j < joints.length; j++) {
   if (joints[j].name === 'Root') continue
   let d = geo[j][w0]
   if (!Number.isFinite(d)) d = segDist(p, segs[j][0], segs[j][1]) + H
   const w = 1 / ((d * d + eps) ** 2)
   if (best.length < 4) { best.push([w, j]); best.sort((a, b) => b[0] - a[0]) }
   else if (w > best[3][0]) { best[3] = [w, j]; best.sort((a, b) => b[0] - a[0]) }
  }
  const sum = best.reduce((s, b) => s + b[0], 0) || 1
  for (let k = 0; k < 4; k++) {
   indices[vi * 4 + k] = best[k] ? best[k][1] : 0
   weights[vi * 4 + k] = best[k] ? best[k][0] / sum : 0
  }
 }
 return { indices, weights, count: n }
}

function rotMatrix(rx, ry, rz) {
 const cx = Math.cos(rx), sx = Math.sin(rx), cy = Math.cos(ry), sy = Math.sin(ry), cz = Math.cos(rz), sz = Math.sin(rz)
 return [
  cy * cz, -cy * sz, sy,
  sx * sy * cz + cx * sz, -sx * sy * sz + cx * cz, -sx * cy,
  -cx * sy * cz + sx * sz, cx * sy * sz + sx * cz, cx * cy
 ]
}

function mul(a, b) {
 const o = new Array(12)
 for (let r = 0; r < 3; r++) {
  for (let c = 0; c < 3; c++) o[r * 4 + c] = a[r * 4] * b[c] + a[r * 4 + 1] * b[4 + c] + a[r * 4 + 2] * b[8 + c]
  o[r * 4 + 3] = a[r * 4] * b[3] + a[r * 4 + 1] * b[7] + a[r * 4 + 2] * b[11] + a[r * 4 + 3]
 }
 return o
}

function apply(m, p) {
 return [
  m[0] * p[0] + m[1] * p[1] + m[2] * p[2] + m[3],
  m[4] * p[0] + m[5] * p[1] + m[6] * p[2] + m[7],
  m[8] * p[0] + m[9] * p[1] + m[10] * p[2] + m[11]
 ]
}

const IDENT = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0]

export const POSES = {
 neutral: {},
 idle: { Spine2: [2, 0, 0], UpperArmL: [0, 0, 6], UpperArmR: [0, 0, -6], Head: [0, 4, 0] },
 wave: { ClavicleR: [0, 0, -20], UpperArmR: [0, 0, -110], ForearmR: [0, 0, -30], HandR: [0, 0, -15], Head: [0, -8, 0] },
 run: { ThighL: [-35, 0, 0], ShinL: [45, 0, 0], ThighR: [30, 0, 0], ShinR: [20, 0, 0], UpperArmL: [30, 0, 0], UpperArmR: [-30, 0, 0], ForearmL: [-40, 0, 0], ForearmR: [-40, 0, 0], Spine1: [8, 0, 0] },
 combat: { UpperArmL: [-45, 0, 25], UpperArmR: [-45, 0, -25], ForearmL: [-60, 0, 0], ForearmR: [-60, 0, 0], Spine2: [0, 12, 0], ThighL: [-12, 0, 0], ThighR: [10, 0, 0] },
 crouch: { ThighL: [-70, 0, 0], ThighR: [-70, 0, 0], ShinL: [95, 0, 0], ShinR: [95, 0, 0], FootL: [-20, 0, 0], FootR: [-20, 0, 0], Spine1: [18, 0, 0], UpperArmL: [-20, 0, 10], UpperArmR: [-20, 0, -10] }
}

export function poseFromPreset(name) {
 const src = POSES[name] ?? POSES.neutral
 const pose = {}
 for (const [k, v] of Object.entries(src)) pose[k] = [...v]
 return pose
}

export function fkMatrices(skeleton, pose = {}) {
 const joints = skeleton.joints
 const world = new Array(joints.length)
 const skin = new Array(joints.length)
 for (let i = 0; i < joints.length; i++) {
  const j = joints[i]
  const parentPos = j.parent >= 0 ? joints[j.parent].position : [0, 0, 0]
  const local = [j.position[0] - parentPos[0], j.position[1] - parentPos[1], j.position[2] - parentPos[2]]
  const e = pose[j.name] ?? [0, 0, 0]
  const r = rotMatrix((e[0] || 0) * Math.PI / 180, (e[1] || 0) * Math.PI / 180, (e[2] || 0) * Math.PI / 180)
  const localM = [r[0], r[1], r[2], local[0], r[3], r[4], r[5], local[1], r[6], r[7], r[8], local[2]]
  world[i] = j.parent >= 0 ? mul(world[j.parent], localM) : localM
  const bindInv = [...IDENT]
  bindInv[3] = -j.position[0]; bindInv[7] = -j.position[1]; bindInv[11] = -j.position[2]
  skin[i] = mul(world[i], bindInv)
 }
 return { world, skin }
}

export function poseMesh(mesh, skeleton, pose = {}, binding = null) {
 const bind = binding ?? bindWeights(mesh, skeleton)
 const { skin } = fkMatrices(skeleton, pose)
 const v = new Array(mesh.v.length)
 for (let vi = 0; vi < bind.count; vi++) {
  const p = [mesh.v[vi * 3], mesh.v[vi * 3 + 1], mesh.v[vi * 3 + 2]]
  let ox = 0, oy = 0, oz = 0
  for (let k = 0; k < 4; k++) {
   const w = bind.weights[vi * 4 + k]
   if (!w) continue
   const q = apply(skin[bind.indices[vi * 4 + k]], p)
   ox += q[0] * w; oy += q[1] * w; oz += q[2] * w
  }
  v[vi * 3] = ox; v[vi * 3 + 1] = oy; v[vi * 3 + 2] = oz
 }
 return { v, ix: [...mesh.ix], colors: [...(mesh.colors ?? [])] }
}

export function jointPositions(skeleton, pose = {}) {
 const { world } = fkMatrices(skeleton, pose)
 return world.map(m => [m[3], m[7], m[11]])
}

export function skeletonLines(skeleton, pose = {}) {
 const pts = jointPositions(skeleton, pose)
 const v = [], ix = [], colors = []
 const H = Math.max(1e-6, skeleton.bounds.max[1] - skeleton.bounds.min[1])
 const r = H * 0.006
 for (let i = 0; i < skeleton.joints.length; i++) {
  const p = skeleton.joints[i].parent
  if (p < 0) continue
  const a = pts[p], b = pts[i]
  const d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]]
  const len = Math.hypot(...d) || 1
  const dir = d.map(x => x / len)
  const up = Math.abs(dir[1]) < 0.9 ? [0, 1, 0] : [1, 0, 0]
  let s = [dir[1] * up[2] - dir[2] * up[1], dir[2] * up[0] - dir[0] * up[2], dir[0] * up[1] - dir[1] * up[0]]
  const sl = Math.hypot(...s) || 1
  s = s.map(x => x / sl * r)
  const u = [dir[1] * s[2] - dir[2] * s[1], dir[2] * s[0] - dir[0] * s[2], dir[0] * s[1] - dir[1] * s[0]]
  const base = v.length / 3
  for (const c of [a, b]) for (const [sx, sy] of [[1, 1], [1, -1], [-1, -1], [-1, 1]]) v.push(c[0] + s[0] * sx + u[0] * sy, c[1] + s[1] * sx + u[1] * sy, c[2] + s[2] * sx + u[2] * sy)
  for (let k = 0; k < 4; k++) {
   const n = (k + 1) % 4
   ix.push(base + k, base + n, base + 4 + k, base + n, base + 4 + n, base + 4 + k)
   colors.push(0x7ff0d8, 0x7ff0d8)
  }
 }
 return { v, ix, colors }
}

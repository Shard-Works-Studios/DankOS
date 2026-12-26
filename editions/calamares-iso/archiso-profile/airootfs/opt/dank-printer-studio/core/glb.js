function srgbToLinear(c) {
  const s = c / 255
  return s <= 0.04045 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4)
}

function pad4(n) {
  return (n + 3) & ~3
}

function computeSmoothNormals(v, ix) {
  const nVerts = v.length / 3
  const normals = new Float32Array(v.length)
  for (let i = 0; i < ix.length; i += 3) {
    const a = ix[i] * 3
    const b = ix[i + 1] * 3
    const c = ix[i + 2] * 3
    const ux = v[b] - v[a]
    const uy = v[b + 1] - v[a + 1]
    const uz = v[b + 2] - v[a + 2]
    const vx = v[c] - v[a]
    const vy = v[c + 1] - v[a + 1]
    const vz = v[c + 2] - v[a + 2]
    const nx = uy * vz - uz * vy
    const ny = uz * vx - ux * vz
    const nz = ux * vy - uy * vx
    normals[a] += nx; normals[a + 1] += ny; normals[a + 2] += nz
    normals[b] += nx; normals[b + 1] += ny; normals[b + 2] += nz
    normals[c] += nx; normals[c + 1] += ny; normals[c + 2] += nz
  }
  for (let i = 0; i < nVerts; i++) {
    const o = i * 3
    const len = Math.hypot(normals[o], normals[o + 1], normals[o + 2])
    if (len > 1e-8) {
      normals[o] /= len
      normals[o + 1] /= len
      normals[o + 2] /= len
    } else {
      normals[o] = 0
      normals[o + 1] = 1
      normals[o + 2] = 0
    }
  }
  return normals
}

export function exportGLB(mesh, options = {}) {
  const name = options.name || 'DankPrinterModel'
  const scale = Number.isFinite(options.scale) ? options.scale : 0.017
  const v = mesh.v || []
  const ix = mesh.ix || []
  const colors = mesh.colors || []
  const triCount = Math.floor(ix.length / 3)
  const vertCount = triCount * 3
  if (triCount === 0) throw Error('empty mesh')

  const smoothN = computeSmoothNormals(v, ix)
  const positions = new Float32Array(vertCount * 3)
  const normals = new Float32Array(vertCount * 3)
  const colArr = new Float32Array(vertCount * 3)
  const indices = new Uint32Array(vertCount)

  const hasRig = Boolean(options.skeleton && options.skeleton.joints && options.skeleton.joints.length > 0 && options.binding)
  const jointsArr = hasRig ? new Uint16Array(vertCount * 4) : null
  const weightsArr = hasRig ? new Float32Array(vertCount * 4) : null

  const minPos = [Infinity, Infinity, Infinity]
  const maxPos = [-Infinity, -Infinity, -Infinity]

  for (let t = 0; t < triCount; t++) {
    const hex = colors[t] ?? 0xb8bcc6
    const cr = srgbToLinear((hex >> 16) & 255)
    const cg = srgbToLinear((hex >> 8) & 255)
    const cb = srgbToLinear(hex & 255)
    for (let k = 0; k < 3; k++) {
      const dstV = t * 3 + k
      const srcV = ix[dstV]
      const so = srcV * 3
      const do3 = dstV * 3
      const px = v[so] * scale
      const py = v[so + 1] * scale
      const pz = v[so + 2] * scale
      positions[do3] = px
      positions[do3 + 1] = py
      positions[do3 + 2] = pz
      if (px < minPos[0]) minPos[0] = px
      if (py < minPos[1]) minPos[1] = py
      if (pz < minPos[2]) minPos[2] = pz
      if (px > maxPos[0]) maxPos[0] = px
      if (py > maxPos[1]) maxPos[1] = py
      if (pz > maxPos[2]) maxPos[2] = pz
      normals[do3] = smoothN[so]
      normals[do3 + 1] = smoothN[so + 1]
      normals[do3 + 2] = smoothN[so + 2]
      colArr[do3] = cr
      colArr[do3 + 1] = cg
      colArr[do3 + 2] = cb
      indices[dstV] = dstV
      if (hasRig) {
        const bo = srcV * 4
        const do4 = dstV * 4
        let wSum = 0
        for (let j = 0; j < 4; j++) {
          jointsArr[do4 + j] = options.binding.indices[bo + j] || 0
          const w = options.binding.weights[bo + j] || 0
          weightsArr[do4 + j] = w
          wSum += w
        }
        if (wSum > 1e-6) {
          for (let j = 0; j < 4; j++) weightsArr[do4 + j] /= wSum
        } else {
          jointsArr[do4] = 0
          weightsArr[do4] = 1
        }
      }
    }
  }

  let ibmArr = null
  if (hasRig) {
    const jCount = options.skeleton.joints.length
    ibmArr = new Float32Array(jCount * 16)
    for (let i = 0; i < jCount; i++) {
      const p = options.skeleton.joints[i].position
      const o = i * 16
      ibmArr[o] = 1
      ibmArr[o + 5] = 1
      ibmArr[o + 10] = 1
      ibmArr[o + 15] = 1
      ibmArr[o + 12] = -p[0] * scale
      ibmArr[o + 13] = -p[1] * scale
      ibmArr[o + 14] = -p[2] * scale
    }
  }

  const chunks = []
  const bufferViews = []
  const accessors = []
  let byteOffset = 0

  function appendBuffer(typedArr, target, componentType, type, count, extras = {}) {
    const raw = new Uint8Array(typedArr.buffer, typedArr.byteOffset, typedArr.byteLength)
    const padded = pad4(raw.byteLength)
    const viewIndex = bufferViews.length
    const bv = { buffer: 0, byteOffset, byteLength: raw.byteLength }
    if (target) bv.target = target
    bufferViews.push(bv)
    chunks.push({ raw, padded })
    byteOffset += padded
    const accIndex = accessors.length
    accessors.push({ bufferView: viewIndex, componentType, count, type, ...extras })
    return accIndex
  }

  const posAcc = appendBuffer(positions, 34962, 5126, 'VEC3', vertCount, { min: minPos, max: maxPos })
  const normAcc = appendBuffer(normals, 34962, 5126, 'VEC3', vertCount)
  const colAcc = appendBuffer(colArr, 34962, 5126, 'VEC3', vertCount)
  const idxAcc = appendBuffer(indices, 34963, 5125, 'SCALAR', vertCount)

  const attributes = { POSITION: posAcc, NORMAL: normAcc, COLOR_0: colAcc }
  const nodes = [{ name, mesh: 0 }]
  const sceneNodes = [0]
  const gltf = {
    asset: { version: '2.0', generator: 'DankPrinter Studio 1.0' },
    scene: 0,
    scenes: [{ name: 'StudioScene', nodes: sceneNodes }],
    nodes,
    materials: [{
      name: 'StudioVertexMaterial',
      pbrMetallicRoughness: {
        baseColorFactor: [1, 1, 1, 1],
        metallicFactor: 0.05,
        roughnessFactor: 0.72
      },
      doubleSided: true
    }],
    meshes: [{
      name,
      primitives: [{
        attributes,
        indices: idxAcc,
        material: 0,
        mode: 4
      }]
    }],
    buffers: [{ byteLength: byteOffset }],
    bufferViews,
    accessors
  }

  if (hasRig) {
    attributes.JOINTS_0 = appendBuffer(jointsArr, 34962, 5123, 'VEC4', vertCount)
    attributes.WEIGHTS_0 = appendBuffer(weightsArr, 34962, 5126, 'VEC4', vertCount)
    const ibmAcc = appendBuffer(ibmArr, 0, 5126, 'MAT4', options.skeleton.joints.length)
    gltf.buffers[0].byteLength = byteOffset

    const jList = options.skeleton.joints
    const baseNode = 1
    const jointNodeIndices = []
    const childMap = Array.from({ length: jList.length }, () => [])
    for (let i = 0; i < jList.length; i++) {
      jointNodeIndices.push(baseNode + i)
      if (jList[i].parent >= 0) childMap[jList[i].parent].push(baseNode + i)
    }
    for (let i = 0; i < jList.length; i++) {
      const j = jList[i]
      const pPos = j.parent >= 0 ? jList[j.parent].position : [0, 0, 0]
      const node = {
        name: j.name,
        translation: [
          (j.position[0] - pPos[0]) * scale,
          (j.position[1] - pPos[1]) * scale,
          (j.position[2] - pPos[2]) * scale
        ]
      }
      if (childMap[i].length > 0) node.children = childMap[i]
      nodes.push(node)
    }
    nodes[0].skin = 0
    nodes[0].extras = { rigJoints: jList.length }
    sceneNodes.push(baseNode)
    gltf.skins = [{
      name: 'DankPrinter_Rig88',
      inverseBindMatrices: ibmAcc,
      skeleton: baseNode,
      joints: jointNodeIndices
    }]
  }

  const binBuf = new Uint8Array(byteOffset)
  let off = 0
  for (const ch of chunks) {
    binBuf.set(ch.raw, off)
    off += ch.padded
  }

  const jsonBytes = new TextEncoder().encode(JSON.stringify(gltf))
  const jsonPadded = pad4(jsonBytes.byteLength)
  const totalLength = 12 + 8 + jsonPadded + 8 + binBuf.byteLength

  const out = new Uint8Array(totalLength)
  const dv = new DataView(out.buffer)
  dv.setUint32(0, 0x46546c67, true)
  dv.setUint32(4, 2, true)
  dv.setUint32(8, totalLength, true)

  dv.setUint32(12, jsonPadded, true)
  dv.setUint32(16, 0x4e4f534a, true)
  out.set(jsonBytes, 20)
  for (let i = jsonBytes.byteLength; i < jsonPadded; i++) out[20 + i] = 0x20

  const binHeader = 20 + jsonPadded
  dv.setUint32(binHeader, binBuf.byteLength, true)
  dv.setUint32(binHeader + 4, 0x004e4942, true)
  out.set(binBuf, binHeader + 8)

  return out
}

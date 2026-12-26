import { StudioViewport } from '/viewport.js'

const STEPS = ['concept', 'shape', 'paint', 'rig', 'export']

const state = {
  step: 'concept',
  recipe: 'anime_pilot',
  backend: 'instant',
  params: { height: 100, headScale: 1, waistWidth: 1, coatLength: 1, palette: 'pilot', cel: true },
  poseName: 'neutral',
  pose: {},
  jointGroups: {},
  groupNames: [],
  stats: { triangles: 0, vertices: 0, joints: 88 },
  hardware: null
}

const vp = new StudioViewport(document.getElementById('viewport'))

const el = id => document.getElementById(id)
let toastTimer = null
function toast(msg) {
  const t = el('hudToast')
  t.textContent = msg
  t.classList.add('show')
  clearTimeout(toastTimer)
  toastTimer = setTimeout(() => t.classList.remove('show'), 2600)
}

async function api(url, body = null) {
  const opts = body ? {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body)
  } : { method: 'GET' }
  const res = await fetch(url, opts)
  const data = await res.json()
  if (!res.ok || data.ok === false) throw Error(data.error || ('HTTP ' + res.status))
  return data
}

function setStep(step) {
  const idx = STEPS.indexOf(step)
  if (idx < 0) return
  state.step = step
  document.querySelectorAll('.step-tab').forEach(b => b.classList.toggle('active', b.dataset.step === step))
  document.querySelectorAll('.step-panel').forEach(p => p.classList.toggle('active', p.dataset.panel === step))
  el('stepCounter').textContent = '0' + (idx + 1) + ' / 05'
}

function updateStatsUI() {
  const tris = state.stats.triangles.toLocaleString()
  const verts = state.stats.vertices.toLocaleString()
  const joints = state.stats.joints || 88
  const poseLabel = state.poseName.charAt(0).toUpperCase() + state.poseName.slice(1)
  el('hudTris').textContent = tris + ' tris'
  el('hudJoints').textContent = joints + ' joints'
  el('hudPose').textContent = poseLabel
  el('expTris').textContent = tris
  el('expVerts').textContent = verts
  el('expJoints').textContent = joints + ' joints'
}

function syncShapeInputs() {
  el('slHeight').value = state.params.height
  el('valHeight').textContent = String(Math.round(state.params.height))
  el('slHead').value = state.params.headScale
  el('valHead').textContent = Number(state.params.headScale).toFixed(2)
  el('slWaist').value = state.params.waistWidth
  el('valWaist').textContent = Number(state.params.waistWidth).toFixed(2)
  el('slCoat').value = state.params.coatLength
  el('valCoat').textContent = Number(state.params.coatLength).toFixed(2)
  el('chkCel').checked = Boolean(state.params.cel)
  document.querySelectorAll('#paletteButtons .swatch-btn').forEach(b => {
    b.classList.toggle('active', b.dataset.palette === state.params.palette)
  })
  document.querySelectorAll('#recipeButtons .seg-btn').forEach(b => {
    b.classList.toggle('active', b.dataset.recipe === state.recipe)
  })
}

function populateJointSelectors() {
  const gSel = el('selGroup')
  gSel.innerHTML = ''
  for (const g of state.groupNames) {
    const opt = document.createElement('option')
    opt.value = g
    opt.textContent = g
    gSel.appendChild(opt)
  }
  updateJointList()
}

function updateJointList() {
  const group = el('selGroup').value || state.groupNames[0]
  const jSel = el('selJoint')
  jSel.innerHTML = ''
  const list = state.jointGroups[group] || []
  for (const j of list) {
    const opt = document.createElement('option')
    opt.value = j
    opt.textContent = j
    jSel.appendChild(opt)
  }
  syncJointSliders()
}

function syncJointSliders() {
  const joint = el('selJoint').value
  const rot = state.pose[joint] || [0, 0, 0]
  el('slRotX').value = rot[0]
  el('valRotX').textContent = Math.round(rot[0]) + '°'
  el('slRotY').value = rot[1]
  el('valRotY').textContent = Math.round(rot[1]) + '°'
  el('slRotZ').value = rot[2]
  el('valRotZ').textContent = Math.round(rot[2]) + '°'
}

async function runSculpt(refit = false) {
  const data = await api('/api/sculpt', {
    recipe: state.recipe,
    ...state.params
  })
  state.params = data.params
  state.stats = data.stats
  el('exportName').value = state.recipe
  vp.setMesh(data.mesh, refit)
  const rigData = await api('/api/rig', { poseName: 'neutral' })
  state.poseName = rigData.poseName
  state.pose = rigData.pose
  state.stats = rigData.stats
  vp.setSkeleton(rigData.joints, rigData.parents)
  document.querySelectorAll('#poseButtons .seg-btn').forEach(b => b.classList.toggle('active', b.dataset.pose === state.poseName))
  syncShapeInputs()
  syncJointSliders()
  updateStatsUI()
}

async function applyRig(payload) {
  const data = await api('/api/rig', payload)
  state.poseName = data.poseName
  state.pose = data.pose
  state.stats = data.stats
  vp.setMesh(data.mesh, false)
  vp.setSkeleton(data.joints, data.parents)
  document.querySelectorAll('#poseButtons .seg-btn').forEach(b => b.classList.toggle('active', b.dataset.pose === state.poseName))
  syncJointSliders()
  updateStatsUI()
}

async function handleImageFile(file) {
  if (!file) return
  el('dropzoneTitle').textContent = file.name
  const buf = await file.arrayBuffer()
  const bytes = new Uint8Array(buf)
  let bin = ''
  for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i])
  const b64 = btoa(bin)
  toast('Building 3D mesh from image...')
  const data = await api('/api/image-to-3d', {
    imageBase64: b64,
    backend: state.backend,
    name: file.name.replace(/\.[^.]+$/, '')
  })
  state.stats = data.stats
  el('exportName').value = file.name.replace(/\.[^.]+$/, '') || 'image_model'
  vp.setMesh(data.mesh, true)
  const rigData = await api('/api/rig', { poseName: 'neutral' })
  state.poseName = rigData.poseName
  state.pose = rigData.pose
  state.stats = rigData.stats
  vp.setSkeleton(rigData.joints, rigData.parents)
  updateStatsUI()
  toast('3D mesh ready (' + data.backendUsed + ')')
}

function wireWindowChrome() {
  const shell = window.desktopShell || window.pywebview?.api || null
  el('winMin').addEventListener('click', () => {
    if (shell?.minimize) shell.minimize()
    else toast('Minimize available in desktop app mode')
  })
  el('winMax').addEventListener('click', () => {
    if (shell?.toggleMaximize) shell.toggleMaximize()
    else if (document.fullscreenElement) document.exitFullscreen().catch(() => {})
    else document.documentElement.requestFullscreen?.().catch(() => {})
  })
  el('winClose').addEventListener('click', () => {
    if (shell?.close) shell.close()
    else window.close()
  })
  document.querySelectorAll('.resize-edge').forEach(edge => {
    edge.addEventListener('mousedown', () => {
      if (shell?.startResize) shell.startResize(edge.dataset.edge)
    })
  })
}

function wireControls() {
  document.querySelectorAll('.step-tab').forEach(tab => {
    tab.addEventListener('click', () => setStep(tab.dataset.step))
  })
  el('btnPrevStep').addEventListener('click', () => {
    const idx = STEPS.indexOf(state.step)
    if (idx > 0) setStep(STEPS[idx - 1])
  })
  el('btnNextStep').addEventListener('click', () => {
    const idx = STEPS.indexOf(state.step)
    if (idx < STEPS.length - 1) setStep(STEPS[idx + 1])
  })

  el('btnPromptBuild').addEventListener('click', async () => {
    const text = el('promptInput').value.trim().toLowerCase()
    if (text.includes('chibi') || text.includes('mini') || text.includes('cute')) {
      state.recipe = 'chibi_hero'
      state.params.palette = 'ember'
    } else if (text.includes('shrine') || text.includes('sword') || text.includes('weapon') || text.includes('relic')) {
      state.recipe = 'carved_shrine'
      state.params.palette = 'jade'
    } else {
      state.recipe = 'anime_pilot'
      if (text.includes('frost') || text.includes('ice')) state.params.palette = 'frost'
      else if (text.includes('fire') || text.includes('ember') || text.includes('red')) state.params.palette = 'ember'
      else if (text.includes('jade') || text.includes('green')) state.params.palette = 'jade'
    }
    await runSculpt(true)
    toast('Concept sculpted: ' + state.recipe)
  })

  const dz = el('dropzone')
  el('imageFile').addEventListener('change', e => handleImageFile(e.target.files?.[0]))
  dz.addEventListener('dragover', e => { e.preventDefault(); dz.classList.add('dragover') })
  dz.addEventListener('dragleave', () => dz.classList.remove('dragover'))
  dz.addEventListener('drop', e => {
    e.preventDefault()
    dz.classList.remove('dragover')
    handleImageFile(e.dataTransfer?.files?.[0])
  })

  document.querySelectorAll('#recipeButtons .seg-btn').forEach(btn => {
    btn.addEventListener('click', async () => {
      state.recipe = btn.dataset.recipe
      const def = state.hardware?.recipes?.[state.recipe]
      if (def) state.params = { height: def.height, headScale: def.headScale, waistWidth: def.waistWidth, coatLength: def.coatLength, palette: def.palette, cel: def.cel }
      await runSculpt(true)
      toast('Loaded ' + btn.textContent)
    })
  })

  document.querySelectorAll('#backendList .backend-row').forEach(row => {
    row.addEventListener('click', () => {
      state.backend = row.dataset.backend
      document.querySelectorAll('#backendList .backend-row').forEach(r => r.classList.toggle('active', r === row))
      toast('Backend: ' + state.backend)
    })
  })

  let sculptTimer = null
  const scheduleSculpt = () => {
    clearTimeout(sculptTimer)
    sculptTimer = setTimeout(() => runSculpt(false), 60)
  }

  el('slHeight').addEventListener('input', e => { state.params.height = Number(e.target.value); el('valHeight').textContent = e.target.value; scheduleSculpt() })
  el('slHead').addEventListener('input', e => { state.params.headScale = Number(e.target.value); el('valHead').textContent = Number(e.target.value).toFixed(2); scheduleSculpt() })
  el('slWaist').addEventListener('input', e => { state.params.waistWidth = Number(e.target.value); el('valWaist').textContent = Number(e.target.value).toFixed(2); scheduleSculpt() })
  el('slCoat').addEventListener('input', e => { state.params.coatLength = Number(e.target.value); el('valCoat').textContent = Number(e.target.value).toFixed(2); scheduleSculpt() })

  el('btnResetShape').addEventListener('click', async () => {
    const def = state.hardware?.recipes?.[state.recipe]
    if (def) state.params = { height: def.height, headScale: def.headScale, waistWidth: def.waistWidth, coatLength: def.coatLength, palette: state.params.palette, cel: state.params.cel }
    await runSculpt(false)
    toast('Proportions reset')
  })

  document.querySelectorAll('#paletteButtons .swatch-btn').forEach(btn => {
    btn.addEventListener('click', async () => {
      state.params.palette = btn.dataset.palette
      await runSculpt(false)
      toast('Palette: ' + btn.dataset.palette)
    })
  })

  el('chkCel').addEventListener('change', async e => {
    state.params.cel = e.target.checked
    await runSculpt(false)
  })

  el('btnPbrStage').addEventListener('click', async () => {
    const res = await api('/api/pipeline/run', { prompt: el('promptInput').value.trim(), stages: ['hunyuan_pbr'] })
    toast(res.message || 'Staged PBR worker queued')
  })

  el('btnAutoRig').addEventListener('click', async () => {
    await applyRig({ poseName: state.poseName })
    toast('88-joint rig bound')
  })

  const setBonesVisible = v => {
    vp.showBones = v
    el('chkBones').checked = v
    el('btnBonesHud').classList.toggle('active', v)
  }
  el('chkBones').addEventListener('change', e => setBonesVisible(e.target.checked))
  el('btnBonesHud').addEventListener('click', () => setBonesVisible(!vp.showBones))

  document.querySelectorAll('#poseButtons .seg-btn').forEach(btn => {
    btn.addEventListener('click', async () => {
      await applyRig({ poseName: btn.dataset.pose })
    })
  })

  el('btnResetPose').addEventListener('click', async () => {
    await applyRig({ poseName: 'neutral', pose: {} })
    toast('Pose reset to neutral')
  })

  el('selGroup').addEventListener('change', updateJointList)
  el('selJoint').addEventListener('change', syncJointSliders)

  let rigTimer = null
  const onJointSlide = () => {
    const joint = el('selJoint').value
    const rot = [Number(el('slRotX').value), Number(el('slRotY').value), Number(el('slRotZ').value)]
    el('valRotX').textContent = Math.round(rot[0]) + '°'
    el('valRotY').textContent = Math.round(rot[1]) + '°'
    el('valRotZ').textContent = Math.round(rot[2]) + '°'
    state.pose[joint] = rot
    clearTimeout(rigTimer)
    rigTimer = setTimeout(() => applyRig({ poseName: 'custom', pose: state.pose }), 35)
  }
  el('slRotX').addEventListener('input', onJointSlide)
  el('slRotY').addEventListener('input', onJointSlide)
  el('slRotZ').addEventListener('input', onJointSlide)

  document.querySelectorAll('[data-cam]').forEach(btn => {
    btn.addEventListener('click', () => {
      document.querySelectorAll('[data-cam]').forEach(b => b.classList.toggle('active', b === btn))
      vp.setCameraPreset(btn.dataset.cam)
    })
  })

  el('btnSpin').addEventListener('click', e => {
    vp.spin = !vp.spin
    e.currentTarget.classList.toggle('active', vp.spin)
  })

  el('btnWire').addEventListener('click', e => {
    vp.showWire = !vp.showWire
    e.currentTarget.classList.toggle('active', vp.showWire)
  })

  el('btnExportGlb').addEventListener('click', async () => {
    const name = el('exportName').value.trim() || 'dankprinter_model'
    const includeRig = el('chkExportRig').checked
    toast('Packing glTF 2.0 binary...')
    const res = await fetch('/api/export-glb', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ name, includeRig })
    })
    if (!res.ok) {
      toast('Export failed')
      return
    }
    const blob = await res.blob()
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = name + '.glb'
    document.body.appendChild(a)
    a.click()
    a.remove()
    URL.revokeObjectURL(url)
    toast('Exported ' + name + '.glb (' + Math.round(blob.size / 1024) + ' KB)')
  })
}

async function init() {
  const qStep = new URLSearchParams(window.location.search).get('step')
  if (qStep && STEPS.includes(qStep)) setStep(qStep)
  wireWindowChrome()
  wireControls()
  const status = await api('/api/status')
  state.hardware = status.hardware
  state.jointGroups = status.hardware.jointGroups
  state.groupNames = status.hardware.groupNames
  el('hwText').textContent = status.hardware.modeLabel
  if (status.hardware.gpuAvailable) el('hwDot').classList.add('cuda')
  if (status.hardware.workers?.triposg?.ready) el('metaTripoSG').textContent = '8 GB · Ready'
  if (status.hardware.workers?.hunyuan3d?.ready) el('metaHunyuan').textContent = '10 GB · Ready'
  populateJointSelectors()
  await runSculpt(true)
}

init().catch(err => toast(String(err.message || err)))

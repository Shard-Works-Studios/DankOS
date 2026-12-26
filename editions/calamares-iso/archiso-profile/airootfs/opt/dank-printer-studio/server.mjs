import http from 'node:http'
import fs from 'node:fs'
import path from 'node:path'
import os from 'node:os'
import { fileURLToPath } from 'node:url'
import { execFile, spawn } from 'node:child_process'
import { promisify } from 'node:util'
import { sculpt, RECIPES, PALETTES, LIMITS, defaults } from './core/sculpt.js'
import { buildFrom2DImage } from './core/image.js'
import { buildSkeleton88, bindWeights, poseMesh, jointPositions, poseFromPreset, POSE_NAMES, JOINT_GROUPS, GROUP_NAMES } from './core/rig.js'
import { exportGLB } from './core/glb.js'

const execFileAsync = promisify(execFile)
const __dirname = path.dirname(fileURLToPath(import.meta.url))
const UI_DIR = path.join(__dirname, 'ui')
const WORKERS_DIR = path.join(__dirname, 'workers')
const WORK_TMP = path.join(os.tmpdir(), 'dankprinter-studio')
fs.mkdirSync(WORK_TMP, { recursive: true })

const PORT = Number(process.env.PORT || 4173)
const HOST = process.env.HOST || '127.0.0.1'

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.js': 'application/javascript; charset=utf-8',
  '.mjs': 'application/javascript; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.glb': 'model/gltf-binary'
}

const session = {
  baseMesh: null,
  activeMesh: null,
  source: 'sculpt',
  recipe: 'anime_pilot',
  params: defaults('anime_pilot'),
  skeleton: null,
  binding: null,
  poseName: 'neutral',
  pose: {},
  modelName: 'anime_pilot'
}

const pipelineState = {
  running: false,
  jobId: null,
  stage: 'idle',
  stages: [],
  completedStages: [],
  progress: 0,
  logs: [],
  error: null,
  outputs: {}
}

function meshStats(mesh, skeleton = null) {
  const triangles = Math.floor((mesh?.ix?.length || 0) / 3)
  const vertices = Math.floor((mesh?.v?.length || 0) / 3)
  return {
    triangles,
    vertices,
    joints: skeleton ? skeleton.joints.length : 0
  }
}

function ensureInitialMesh() {
  if (!session.baseMesh) {
    const m = sculpt('anime_pilot', defaults('anime_pilot'))
    session.baseMesh = m
    session.activeMesh = m
    session.skeleton = buildSkeleton88(m)
    session.binding = bindWeights(m, session.skeleton)
    session.poseName = 'neutral'
    session.pose = {}
    session.modelName = 'anime_pilot'
  }
}

async function detectHardware() {
  const info = {
    gpuAvailable: false,
    gpuName: null,
    vramTotalMB: 0,
    vramFreeMB: 0,
    modeLabel: 'CPU Instant',
    workers: {
      concept2d: { script: 'workers/stage_concept.py', ready: false, vramGB: 8 },
      triposg: { script: 'workers/stage_triposg.py', ready: false, vramGB: 8 },
      hunyuan3d: { script: 'workers/stage_hunyuan_pbr.py', ready: false, vramGB: 10 },
      unirig: { script: 'workers/stage_unirig.py', ready: false, vramGB: 8 }
    },
    recipes: RECIPES,
    palettes: Object.keys(PALETTES),
    limits: LIMITS,
    poseNames: POSE_NAMES,
    jointGroups: JOINT_GROUPS,
    groupNames: GROUP_NAMES
  }

  try {
    const { stdout } = await execFileAsync('nvidia-smi', [
      '--query-gpu=name,memory.total,memory.free',
      '--format=csv,noheader,nounits'
    ], { timeout: 2000 })
    const line = stdout.trim().split('\n')[0]
    if (line) {
      const parts = line.split(',').map(s => s.trim())
      info.gpuAvailable = true
      info.gpuName = parts[0] || 'NVIDIA GPU'
      info.vramTotalMB = Number(parts[1]) || 0
      info.vramFreeMB = Number(parts[2]) || 0
      const gb = Math.max(1, Math.round(info.vramTotalMB / 1024))
      info.modeLabel = 'CUDA ' + gb + ' GB'
    }
  } catch {}

  const weightsRoot = process.env.DANKPRINTER_MODELS_DIR || path.join(os.homedir(), '.cache', 'dankprinter', 'models')
  info.workers.concept2d.ready = info.gpuAvailable && fs.existsSync(path.join(weightsRoot, 'concept2d'))
  info.workers.triposg.ready = info.gpuAvailable && fs.existsSync(path.join(weightsRoot, 'triposg'))
  info.workers.hunyuan3d.ready = info.gpuAvailable && fs.existsSync(path.join(weightsRoot, 'hunyuan3d'))
  info.workers.unirig.ready = info.gpuAvailable && fs.existsSync(path.join(weightsRoot, 'unirig'))
  return info
}

function readBody(req, maxBytes = 25 * 1024 * 1024) {
  return new Promise((resolve, reject) => {
    const chunks = []
    let total = 0
    req.on('data', chunk => {
      total += chunk.length
      if (total > maxBytes) {
        reject(Error('payload too large'))
        req.destroy()
        return
      }
      chunks.push(chunk)
    })
    req.on('end', () => resolve(Buffer.concat(chunks)))
    req.on('error', reject)
  })
}

function sendJson(res, status, data) {
  const payload = JSON.stringify(data)
  res.writeHead(status, {
    'Content-Type': 'application/json; charset=utf-8',
    'Cache-Control': 'no-store'
  })
  res.end(payload)
}

function runWorkerSubprocess(scriptName, args) {
  return new Promise((resolve, reject) => {
    const full = path.join(WORKERS_DIR, scriptName)
    const child = spawn('python3', [full, ...args], {
      env: { ...process.env, PYTHONUNBUFFERED: '1' }
    })
    let out = ''
    let err = ''
    child.stdout.on('data', d => {
      const s = d.toString()
      out += s
      for (const line of s.split('\n')) {
        if (line.trim()) pipelineState.logs.push(line.trim())
      }
    })
    child.stderr.on('data', d => {
      const s = d.toString()
      err += s
      for (const line of s.split('\n')) {
        if (line.trim()) pipelineState.logs.push(line.trim())
      }
    })
    child.on('error', reject)
    child.on('close', code => {
      if (code === 0) resolve({ out, err })
      else reject(Error(err.trim() || out.trim() || ('worker exited ' + code)))
    })
  })
}

async function runStagedPipeline(jobDir, payload) {
  const stageList = Array.isArray(payload.stages) && payload.stages.length > 0
    ? payload.stages
    : ['concept', 'triposg', 'hunyuan_pbr', 'unirig']
  pipelineState.running = true
  pipelineState.jobId = path.basename(jobDir)
  pipelineState.stages = stageList
  pipelineState.completedStages = []
  pipelineState.progress = 0
  pipelineState.logs = []
  pipelineState.error = null
  pipelineState.outputs = {}

  const conceptPng = path.join(jobDir, 'concept.png')
  const shapeGlb = path.join(jobDir, 'shape.glb')
  const paintedGlb = path.join(jobDir, 'painted.glb')
  const riggedGlb = path.join(jobDir, 'rigged.glb')

  if (payload.imageBase64) {
    const raw = payload.imageBase64.replace(/^data:image\/[a-zA-Z0-9+.-]+;base64,/, '')
    fs.writeFileSync(conceptPng, Buffer.from(raw, 'base64'))
    pipelineState.outputs.concept = conceptPng
  }

  const stageSpecs = {
    concept: { script: 'stage_concept.py', args: ['--prompt', String(payload.prompt || 'stylized game character'), '--output', conceptPng] },
    triposg: { script: 'stage_triposg.py', args: ['--input', conceptPng, '--output', shapeGlb] },
    hunyuan_pbr: { script: 'stage_hunyuan_pbr.py', args: ['--mesh', shapeGlb, '--image', conceptPng, '--output', paintedGlb, '--resolution', '512'] },
    unirig: { script: 'stage_unirig.py', args: ['--input', fs.existsSync(paintedGlb) ? paintedGlb : shapeGlb, '--output', riggedGlb, '--joints', '88'] }
  }

  try {
    for (let i = 0; i < stageList.length; i++) {
      const key = stageList[i]
      const spec = stageSpecs[key]
      if (!spec) continue
      pipelineState.stage = key
      pipelineState.progress = Math.round((i / stageList.length) * 100)
      pipelineState.logs.push('starting stage ' + key)
      await runWorkerSubprocess(spec.script, spec.args)
      pipelineState.completedStages.push(key)
      pipelineState.outputs[key] = spec.args[spec.args.indexOf('--output') + 1]
    }
    pipelineState.stage = 'done'
    pipelineState.progress = 100
  } catch (e) {
    pipelineState.stage = 'error'
    pipelineState.error = String(e.message || e)
  } finally {
    pipelineState.running = false
  }
}

const server = http.createServer(async (req, res) => {
  try {
    const reqUrl = new URL(req.url || '/', 'http://' + HOST + ':' + PORT)
    const pathname = reqUrl.pathname

    if (req.method === 'GET' && pathname === '/api/status') {
      ensureInitialMesh()
      const hw = await detectHardware()
      sendJson(res, 200, {
        ok: true,
        hardware: hw,
        session: {
          source: session.source,
          recipe: session.recipe,
          params: session.params,
          poseName: session.poseName,
          modelName: session.modelName,
          stats: meshStats(session.activeMesh, session.skeleton)
        }
      })
      return
    }

    if (req.method === 'POST' && pathname === '/api/sculpt') {
      const raw = await readBody(req)
      const body = raw.length ? JSON.parse(raw.toString('utf8')) : {}
      const recipe = RECIPES[body.recipe] ? body.recipe : 'anime_pilot'
      const params = {
        ...defaults(recipe),
        height: body.height ?? defaults(recipe).height,
        headScale: body.headScale ?? defaults(recipe).headScale,
        waistWidth: body.waistWidth ?? defaults(recipe).waistWidth,
        coatLength: body.coatLength ?? defaults(recipe).coatLength,
        palette: body.palette ?? defaults(recipe).palette,
        cel: body.cel !== undefined ? Boolean(body.cel) : true
      }
      const mesh = sculpt(recipe, params)
      session.baseMesh = mesh
      session.activeMesh = mesh
      session.source = 'sculpt'
      session.recipe = recipe
      session.params = params
      session.skeleton = buildSkeleton88(mesh)
      session.binding = null
      session.poseName = 'neutral'
      session.pose = {}
      session.modelName = recipe
      sendJson(res, 200, {
        ok: true,
        recipe,
        params,
        mesh,
        stats: meshStats(mesh, session.skeleton)
      })
      return
    }

    if (req.method === 'POST' && pathname === '/api/image-to-3d') {
      const raw = await readBody(req)
      const body = raw.length ? JSON.parse(raw.toString('utf8')) : {}
      if (!body.imageBase64) {
        sendJson(res, 400, { ok: false, error: 'imageBase64 required' })
        return
      }
      const cleaned = String(body.imageBase64).replace(/^data:image\/[a-zA-Z0-9+.-]+;base64,/, '')
      const bytes = Uint8Array.from(Buffer.from(cleaned, 'base64'))
      const hw = await detectHardware()
      const requestedBackend = body.backend || 'instant'
      let backendUsed = 'instant'

      if (requestedBackend === 'triposg' && hw.workers.triposg.ready) {
        const jobDir = path.join(WORK_TMP, 'img-' + Date.now())
        fs.mkdirSync(jobDir, { recursive: true })
        const inPng = path.join(jobDir, 'input.png')
        const outGlb = path.join(jobDir, 'output.glb')
        fs.writeFileSync(inPng, bytes)
        await runWorkerSubprocess('stage_triposg.py', ['--input', inPng, '--output', outGlb])
        backendUsed = 'triposg'
      }

      const mesh = buildFrom2DImage(bytes, {
        resolution: Number(body.resolution) || 88,
        depth: Number(body.depth) || 1
      })
      session.baseMesh = mesh
      session.activeMesh = mesh
      session.source = 'image'
      session.skeleton = buildSkeleton88(mesh)
      session.binding = null
      session.poseName = 'neutral'
      session.pose = {}
      session.modelName = body.name || 'image_model'
      sendJson(res, 200, {
        ok: true,
        backendUsed,
        mesh,
        stats: meshStats(mesh, session.skeleton)
      })
      return
    }

    if (req.method === 'POST' && pathname === '/api/rig') {
      ensureInitialMesh()
      const raw = await readBody(req)
      const body = raw.length ? JSON.parse(raw.toString('utf8')) : {}
      if (body.mesh && Array.isArray(body.mesh.v) && Array.isArray(body.mesh.ix)) {
        session.baseMesh = body.mesh
        session.skeleton = buildSkeleton88(body.mesh)
        session.binding = null
      }
      if (!session.skeleton) session.skeleton = buildSkeleton88(session.baseMesh)
      if (!session.binding) session.binding = bindWeights(session.baseMesh, session.skeleton)

      let poseName = body.poseName || session.poseName || 'neutral'
      let pose = {}
      if (body.pose && typeof body.pose === 'object') {
        pose = body.pose
      } else {
        pose = poseFromPreset(poseName)
      }
      const posed = poseMesh(session.baseMesh, session.skeleton, pose, session.binding)
      const pts = jointPositions(session.skeleton, pose)
      session.activeMesh = posed
      session.poseName = poseName
      session.pose = pose

      sendJson(res, 200, {
        ok: true,
        poseName,
        pose,
        mesh: posed,
        joints: pts,
        parents: session.skeleton.joints.map(j => j.parent),
        names: session.skeleton.joints.map(j => j.name),
        groups: JOINT_GROUPS,
        groupNames: GROUP_NAMES,
        stats: meshStats(posed, session.skeleton)
      })
      return
    }

    if (req.method === 'POST' && pathname === '/api/export-glb') {
      ensureInitialMesh()
      const raw = await readBody(req)
      const body = raw.length ? JSON.parse(raw.toString('utf8')) : {}
      const targetMesh = (body.mesh && Array.isArray(body.mesh.v)) ? body.mesh : session.activeMesh
      const includeRig = body.includeRig !== false
      if (includeRig && !session.skeleton) session.skeleton = buildSkeleton88(session.baseMesh || targetMesh)
      if (includeRig && !session.binding) session.binding = bindWeights(session.baseMesh || targetMesh, session.skeleton)
      const modelName = String(body.name || session.modelName || 'dankprinter_model').replace(/[^a-zA-Z0-9_-]/g, '_')
      const glb = exportGLB(targetMesh, {
        name: modelName,
        scale: Number(body.scale) || 0.017,
        skeleton: includeRig ? session.skeleton : null,
        binding: includeRig ? session.binding : null
      })
      res.writeHead(200, {
        'Content-Type': 'model/gltf-binary',
        'Content-Length': String(glb.byteLength),
        'Content-Disposition': 'attachment; filename="' + modelName + '.glb"',
        'Cache-Control': 'no-store'
      })
      res.end(Buffer.from(glb))
      return
    }

    if (req.method === 'POST' && pathname === '/api/pipeline/run') {
      if (pipelineState.running) {
        sendJson(res, 409, { ok: false, error: 'pipeline already running', state: pipelineState })
        return
      }
      const raw = await readBody(req)
      const body = raw.length ? JSON.parse(raw.toString('utf8')) : {}
      const hw = await detectHardware()
      if (!hw.gpuAvailable) {
        sendJson(res, 200, {
          ok: true,
          mode: 'cpu_fallback',
          message: 'CUDA GPU not detected on this host. Use Instant Engine here or run install-gpu-workers.sh on your RTX 3060 12 GB machine.',
          state: pipelineState
        })
        return
      }
      const jobDir = path.join(WORK_TMP, 'job-' + Date.now())
      fs.mkdirSync(jobDir, { recursive: true })
      runStagedPipeline(jobDir, body)
      sendJson(res, 202, { ok: true, mode: 'cuda_staged', state: pipelineState })
      return
    }

    if (req.method === 'GET' && pathname === '/api/pipeline/status') {
      sendJson(res, 200, { ok: true, state: pipelineState })
      return
    }

    let filePath = path.join(UI_DIR, pathname === '/' ? 'index.html' : pathname.replace(/^\/+/, ''))
    filePath = path.normalize(filePath)
    if (!filePath.startsWith(UI_DIR) || !fs.existsSync(filePath) || fs.statSync(filePath).isDirectory()) {
      res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' })
      res.end('Not found')
      return
    }
    const ext = path.extname(filePath).toLowerCase()
    res.writeHead(200, { 'Content-Type': MIME[ext] || 'application/octet-stream', 'Cache-Control': 'no-store' })
    fs.createReadStream(filePath).pipe(res)
  } catch (err) {
    sendJson(res, 500, { ok: false, error: String(err?.message || err) })
  }
})

server.listen(PORT, HOST, () => {
  ensureInitialMesh()
  console.log('DankPrinter Studio listening on http://' + HOST + ':' + PORT)
})

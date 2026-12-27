import { spawn, execFileSync } from 'node:child_process'
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { chromium } from 'playwright'

const here = dirname(fileURLToPath(import.meta.url))
const repository = resolve(here, '../..')
const output = join(repository, 'docs/images')
const storyDay = '2026-11-28'
const port = 27398
const proxyPort = 27397
const viewport = { width: 1440, height: 960 }
const themes = process.argv.length > 2 ? process.argv.slice(2) : ['dark', 'light', 'crt']

const gantt = '/roadmap/gantt?node=hermes%2Fexpress'

const pages = [
  ['dashboard', '/'],
  ['task-list', '/tasks/list?node=hermes%2Fexpress'],
  ['kanban', '/tasks/kanban?node=hermes%2Fexpress'],
  ['size-impact', '/tasks/matrix?node=daedalus%2Ftalos'],
  ['backlog', '/tasks/backlog?node=hermes%2Fexpress'],
  ['gantt', gantt],
  ['releases', '/roadmap/releases?node=hermes%2Fexpress'],
  ['epics', '/epics'],
  ['stories', '/stories'],
  ['roles', '/stories/roles?node=hermes%2Fexpress'],
  ['questions', '/questions'],
  ['reflexions', '/reflexions'],
  ['ressources', '/ressources'],
  ['health', '/health'],
  ['repository', '/repo'],
  ['files', '/files?node=hermes%2Fexpress&repository=hermes%2Fexpress&path=docs%2Fdelivery%2Froutes.md'],
  ['proxy', '/proxy'],
  ['people', '/people'],
  ['settings', '/settings/display'],
  ['calendar', '/settings/calendar?node=hermes%2Fexpress'],
  ['node-settings', '/settings/node?node=hermes%2Fexpress'],
]

const crtPages = [
  ['dashboard', '/'],
  ['kanban', '/tasks/kanban?node=hermes%2Fexpress'],
  ['files', '/files?node=hermes%2Fexpress&repository=hermes%2Fexpress&path=docs%2Fdelivery%2Froutes.md'],
  ['settings', '/settings/display'],
]

const heldTask = '/tasks/hermes/express/T001'

const scenes = [
  [
    'gantt-held',
    gantt,
    async (page) => {
      await page.getByRole('button', { name: 'T002 bar' }).first().hover()
      await page.getByTestId('held-by').waitFor()
    },
  ],
  ['item', heldTask, async () => {}],
  [
    'item-unclaim',
    heldTask,
    async (page) => {
      await page.getByRole('button', { name: 'Unclaim' }).first().click()
      await page.getByRole('alertdialog').waitFor()
    },
  ],
  [
    'item-drop',
    heldTask,
    async (page) => {
      await page.getByRole('combobox', { name: 'Status' }).first().selectOption('dropped')
      await page.getByRole('dialog', { name: /Drop it with/ }).waitFor()
    },
  ],
]

function binary() {
  if (process.env.ARIANE_BIN) return process.env.ARIANE_BIN
  const built = ['release', 'debug']
    .map((profile) => join(repository, 'target', profile, 'ariane'))
    .filter((path) => existsSync(path))
    .sort((left, right) => statSync(right).mtimeMs - statSync(left).mtimeMs)
  return built[0] ?? 'ariane'
}

function shiftDates(directory, days) {
  for (const name of readdirSync(directory)) {
    const path = join(directory, name)
    if (statSync(path).isDirectory()) {
      shiftDates(path, days)
    } else if (/\.(md|toml)$/.test(name)) {
      const text = readFileSync(path, 'utf8')
      writeFileSync(path, text.replace(/\b(\d{4})-(\d{2})-(\d{2})\b/g, (date) => shiftDate(date, days)))
    }
  }
}

function shiftDate(date, days) {
  const moved = new Date(`${date}T00:00:00Z`)
  moved.setUTCDate(moved.getUTCDate() + days)
  return moved.toISOString().slice(0, 10)
}

function daysSinceStoryDay() {
  const today = new Date()
  const todayUtc = Date.UTC(today.getFullYear(), today.getMonth(), today.getDate())
  return Math.round((todayUtc - Date.parse(`${storyDay}T00:00:00Z`)) / 86_400_000)
}

const hostFiles = {
  'README.md': '# Hermes Express\n\nSame-day delivery for gods and mortals.\n\n- `src/` — the tracking server and the courier app.\n- `docs/` — how deliveries work, for dispatchers and couriers.\n',
  'package.json': '{\n  "name": "hermes-express",\n  "private": true,\n  "scripts": { "dev": "node src/server.js" }\n}\n',
  'docs/delivery/README.md': '# Delivery\n\nThe rounds of the day, as the dispatchers plan them.\n\n- [Routes](routes.md) — which road for which parcel.\n- [Proof of delivery](proof.md) — what a courier records at the door.\n',
  'docs/delivery/routes.md':
    '# Routes\n\nA round starts at the depot of Delos and ends there before sunset.\n\n## Rules of the road\n\n1. **Leave Olympus before the gods wake up.** The mountain road is closed to sandals after the first thunderbolt.\n2. **Never cross the Styx after dark.** Charon takes no parcels, and the ferry does not come back.\n3. **Round the Labyrinth.** Minos charges a toll and the map changes every night.\n\n## Zones\n\n| Zone | Depot | Last pickup |\n|---|---|---|\n| Olympus | Delos | 06:00 |\n| Attica | Athens | 15:00 |\n| Underworld | Taenarum | 17:00 |\n\nEach zone has a dispatcher; see [the courier handbook](../couriers/handbook.md) for who to call.\n',
  'docs/delivery/proof.md': '# Proof of delivery\n\nA photo at the door, or a signature on glass when the door is a temple.\n',
  'docs/couriers/handbook.md': '# Courier handbook\n\nWinged sandals are charged overnight. A courier carries at most twelve parcels.\n',
  'src/tracking/map.ts': "export function eta(distance: number, speed: number): number {\n  return Math.ceil(distance / speed)\n}\n",
}

function prepareHost(workspace, identity) {
  const host = join(workspace, 'express')
  for (const [path, text] of Object.entries(hostFiles)) {
    mkdirSync(dirname(join(host, path)), { recursive: true })
    writeFileSync(join(host, path), text)
  }
  const git = (...args) => execFileSync('git', args, { cwd: host, env: identity, stdio: 'ignore' })
  git('init', '--quiet', '--initial-branch=main')
  git('add', '--all')
  git('-c', 'commit.gpgsign=false', 'commit', '--quiet', '--no-verify', '--message', 'Hermes Express')
  git('remote', 'add', 'origin', 'git@github.com:hermes/express.git')
  git('update-ref', 'refs/remotes/origin/main', 'HEAD')
  git('symbolic-ref', 'refs/remotes/origin/HEAD', 'refs/remotes/origin/main')
  return host
}

function prepare(workspace) {
  const content = join(workspace, 'content')
  cpSync(join(repository, 'examples/demo'), content, { recursive: true })
  shiftDates(content, daysSinceStoryDay())
  const identity = {
    ...process.env,
    GIT_AUTHOR_NAME: 'Ariane demo',
    GIT_AUTHOR_EMAIL: 'demo@ariane.invalid',
    GIT_COMMITTER_NAME: 'Ariane demo',
    GIT_COMMITTER_EMAIL: 'demo@ariane.invalid',
  }
  const git = (...args) => execFileSync('git', args, { cwd: content, env: identity, stdio: 'ignore' })
  git('init', '--quiet', '--initial-branch=main')
  git('add', '--all')
  git('-c', 'commit.gpgsign=false', 'commit', '--quiet', '--no-verify', '--message', 'The workshop of Daedalus')
  const host = prepareHost(workspace, identity)
  const config = join(workspace, 'config')
  mkdirSync(join(config, 'ariane'), { recursive: true })
  writeFileSync(
    join(config, 'ariane/config.toml'),
    `owner = "daedalus"\n\n[proxy]\nport = ${proxyPort}\n\n[clones]\n"hermes/express" = ${JSON.stringify(host)}\n`,
  )
  return { content, config }
}

async function start(content, config) {
  const { ARIANE_REPO, ...environment } = process.env
  const server = spawn(binary(), ['serve', '--repo', content, '--port', String(port)], {
    env: { ...environment, XDG_CONFIG_HOME: config },
    stdio: ['ignore', 'ignore', 'inherit'],
  })
  for (let attempt = 0; attempt < 100; attempt += 1) {
    try {
      const response = await fetch(`http://127.0.0.1:${port}/api/nodes`)
      if (response.ok) return server
    } catch {}
    await new Promise((done) => setTimeout(done, 100))
  }
  server.kill('SIGINT')
  throw new Error(`ariane serve did not answer on port ${port}`)
}

async function toWebp(browser, png, file) {
  const page = await browser.newPage()
  const data = await page.evaluate(async (source) => {
    const image = new Image()
    image.src = source
    await image.decode()
    const canvas = document.createElement('canvas')
    canvas.width = image.naturalWidth
    canvas.height = image.naturalHeight
    canvas.getContext('2d').drawImage(image, 0, 0)
    return canvas.toDataURL('image/webp', 0.9)
  }, `data:image/png;base64,${png.toString('base64')}`)
  await page.close()
  writeFileSync(file, Buffer.from(data.split(',')[1], 'base64'))
}

async function capture(browser, theme) {
  const context = await browser.newContext({ viewport, deviceScaleFactor: 2, colorScheme: theme === 'light' ? 'light' : 'dark' })
  if (theme === 'crt') {
    await context.addInitScript(() => localStorage.setItem('ariane.appearance', 'crt'))
  }
  const page = await context.newPage()
  const shots = {}
  for (const [name, path] of theme === 'crt' ? crtPages : pages) {
    await page.goto(`http://127.0.0.1:${port}${path}`, { waitUntil: 'networkidle' })
    await page.waitForTimeout(800)
    shots[name] = await page.screenshot()
    await toWebp(browser, shots[name], join(output, `${name}-${theme}.webp`))
  }
  for (const [name, path, act] of scenes) {
    await page.goto(`http://127.0.0.1:${port}${path}`, { waitUntil: 'networkidle' })
    await page.waitForTimeout(800)
    await act(page)
    await page.waitForTimeout(400)
    await toWebp(browser, await page.screenshot(), join(output, `${name}-${theme}.webp`))
  }
  if (theme === 'crt') {
    await page.goto(`http://127.0.0.1:${port}/`, { waitUntil: 'networkidle' })
    await page.keyboard.press('ControlOrMeta+k')
    await page.keyboard.type('appearance')
    await page.waitForTimeout(800)
    await toWebp(browser, await page.screenshot(), join(output, `appearance-picker-${theme}.webp`))
  }
  await context.close()
  return shots
}

async function montage(browser, theme, front, back) {
  const page = await browser.newPage({ viewport: { width: 1660, height: 1380 }, deviceScaleFactor: 2 })
  const shadow = theme === 'dark' ? 'rgba(0,0,0,0.6)' : 'rgba(15,23,42,0.25)'
  const border = theme === 'dark' ? '#2a2a33' : '#d4d4dc'
  const frame = `position:absolute;width:1300px;border-radius:12px;border:1px solid ${border};box-shadow:0 24px 60px ${shadow}`
  await page.setContent(`<body style="margin:0;background:transparent">
    <img src="data:image/png;base64,${back.toString('base64')}" style="${frame};left:340px;top:520px">
    <img src="data:image/png;base64,${front.toString('base64')}" style="${frame};left:20px;top:20px">
  </body>`)
  await page.waitForFunction(() => [...document.images].every((image) => image.complete))
  const png = await page.screenshot({ omitBackground: true, clip: { x: 0, y: 0, width: 1660, height: 1380 } })
  await page.close()
  await toWebp(browser, png, join(output, `hero-${theme}.webp`))
}

const workspace = mkdtempSync(join(tmpdir(), 'ariane-screenshots-'))
let server
try {
  mkdirSync(output, { recursive: true })
  const { content, config } = prepare(workspace)
  server = await start(content, config)
  const browser = await chromium.launch()
  for (const theme of themes) {
    const shots = await capture(browser, theme)
    if (theme !== 'crt') {
      await montage(browser, theme, shots.kanban, shots.gantt)
    }
  }
  await browser.close()
  console.log(`screenshots: ${themes.join(', ')} in ${output}`)
} finally {
  server?.kill('SIGINT')
  rmSync(workspace, { recursive: true, force: true })
}

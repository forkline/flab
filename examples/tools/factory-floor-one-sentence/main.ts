import '@forkline/flab-tool/base.css'
import './style.css'
import { connect, type Ref, type Run, type RunStage, type RunSummary } from '@forkline/flab-tool'

const flab = await connect<{ selects: { run: 'flab/run' } }>()

type Kind = 'queued' | 'running' | 'waiting' | 'unknown' | 'succeeded' | 'failed' | 'cancelled'
interface Item { run: RunSummary; kind: Kind; stage: string | undefined; read: boolean }
interface Line { name: string; stages: (RunStage | { name: string; type: 'other' })[]; items: Item[]; shipped: number; scrapped: number }
type P = [number, number]

const NS = 'http://www.w3.org/2000/svg'
function el(tag: string, attrs: Record<string, string | number>, parent?: Element): SVGElement {
  const e = document.createElementNS(NS, tag)
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, String(v))
  parent?.append(e)
  return e
}
const at = (x: number, y: number, z = 0): P => [x - y * 0.45, x * 0.2 + y * 0.45 - z]
const mix = (c: string, other: string, n: number) => `color-mix(in oklab, ${c}, ${other} ${n}%)`
const poly = (parent: Element, points: P[], fill: string, attrs: Record<string, string | number> = {}) =>
  el('polygon', { points: points.map((p) => p.join(',')).join(' '), style: `fill:${fill}`, ...attrs }, parent)

function box(parent: Element, x: number, y: number, z: number, w: number, d: number, h: number, color: string) {
  poly(parent, [at(x, y + d, z), at(x + w, y + d, z), at(x + w, y + d, z + h), at(x, y + d, z + h)], color)
  poly(parent, [at(x + w, y, z), at(x + w, y + d, z), at(x + w, y + d, z + h), at(x + w, y, z + h)], mix(color, 'black', 28))
  poly(parent, [at(x, y, z + h), at(x + w, y, z + h), at(x + w, y + d, z + h), at(x, y + d, z + h)], mix(color, 'white', 28))
}
const shadow = (parent: Element, x: number, y: number, w: number, d: number) =>
  poly(parent, [at(x + 6, y + 6), at(x + w + 14, y + 6), at(x + w + 14, y + d + 10), at(x + 6, y + d + 10)], 'rgb(0 0 0 / 0.18)')

const svg = el('svg', { id: 'floor', 'aria-hidden': 'true' }) as SVGSVGElement
const ground = el('g', {}, svg)
const crateLayer = el('g', {}, svg)
const names = document.createElement('div')
names.id = 'names'
const count = document.createElement('div')
count.id = 'count'
const card = document.createElement('div')
card.id = 'card'
card.hidden = true
card.setAttribute('role', 'dialog')
document.body.append(svg, names, count, card)

let lines: Line[] = []
let message = 'Opening the factory…'
let marked: string | undefined
let openId: string | undefined
let anchor: P = [0, 0]
let opener: HTMLElement | null = null
const crates = new Map<string, SVGElement>()
const places = new Map<string, P>()

const SW = 140
const RD = 210
const COLORS = ['a', 'b', 'c', 'd', 'e', 'f'].map((c) => `var(--flab-groups-${c})`)
function colorOf(name: string) {
  let h = 0
  for (const c of name) h = (h * 31 + c.charCodeAt(0)) >>> 0
  return COLORS[h % COLORS.length]!
}

function machine(x: number, y: number, type: string, color: string, busy: boolean, waits: boolean) {
  const g = el('g', { class: busy ? 'busy' : '' }, ground)
  const metal = mix('var(--flab-text-quiet)', 'var(--flab-panel)', 40)
  const lampColor = waits ? 'var(--flab-attention-text)' : busy ? 'var(--flab-good-text)' : metal
  shadow(g, x + 25, y + 20, 80, 55)
  let top = 50
  if (type === 'checks') {
    box(g, x + 45, y + 45, 0, 14, 14, 68, color)
    box(g, x + 45, y + 59, 56, 14, 85, 12, color)
    box(g, x + 45, y + 144, 0, 14, 12, 68, color)
    top = 68
  } else if (type === 'ask') {
    box(g, x + 30, y + 30, 0, 70, 40, 28, color)
    box(g, x + 55, y + 35, 28, 20, 16, 22, mix(color, 'white', 20))
    const [hx, hy] = at(x + 65, y + 45, 62)
    el('circle', { cx: hx, cy: hy, r: 11, style: `fill:${mix(color, 'white', 45)}` }, g)
    top = 66
  } else if (type === 'run') {
    box(g, x + 25, y + 20, 0, 80, 55, 28, color)
    const p = el('g', { class: 'piston' }, g)
    box(p, x + 55, y + 38, 40, 18, 18, 24, metal)
    box(g, x + 40, y + 30, 64, 48, 32, 9, color)
    top = 73
  } else if (type === 'foreman') {
    box(g, x + 40, y + 25, 0, 50, 45, 56, color)
    box(g, x + 30, y + 18, 56, 70, 60, 26, mix(color, 'white', 15))
    for (const i of [0, 1, 2]) box(g, x + 36 + i * 21, y + 78, 63, 13, 1, 11, 'var(--flab-panel)')
    top = 82
  } else {
    box(g, x + 25, y + 20, 0, 80, 55, 46, color)
    box(g, x + 33, y + 28, 46, 16, 16, 30, metal)
    const [cx, cy] = at(x + 62, y + 75, 24)
    const gear = el('g', { class: 'gear' }, g)
    el('circle', { cx, cy, r: 13, style: 'fill:none;stroke:var(--flab-panel);stroke-width:6;stroke-dasharray:5.1 5.1' }, gear)
    el('circle', { cx, cy, r: 9, style: 'fill:var(--flab-panel)' }, gear)
    el('circle', { cx, cy, r: 3, style: `fill:${color}` }, gear)
    top = 56
  }
  const [lx, ly] = at(x + 95, y + 40, top + 6)
  el('circle', { class: 'lamp', cx: lx, cy: ly, r: waits ? 8 : 5, style: `fill:${lampColor}` }, g)
  return top
}

function crate(item: Item, color: string): SVGElement {
  const id = item.run.ref.id
  let g = crates.get(id)
  if (!g) {
    g = el('g', {}, crateLayer)
    g.addEventListener('click', (e) => { e.stopPropagation(); open(id, e.clientX, e.clientY) })
    crates.set(id, g)
  }
  if (g.dataset.kind !== item.kind) {
    g.dataset.kind = item.kind
    g.setAttribute('class', `crate ${item.kind}`)
    g.replaceChildren()
    const c = item.kind === 'waiting' ? 'var(--flab-attention-text)' : item.kind === 'succeeded' ? 'var(--flab-good-text)' : item.kind === 'failed' ? 'var(--flab-bad-text)' : item.kind === 'cancelled' || item.kind === 'unknown' ? 'var(--flab-text-quiet)' : color
    if (item.kind === 'waiting') el('ellipse', { class: 'glow', cx: 5, cy: 2, rx: 34, ry: 17, style: 'fill:var(--flab-attention-fill);stroke:var(--flab-attention-text);stroke-width:2' }, g)
    const body = el('g', { class: 'body' }, g)
    shadow(body, -12, -12, 24, 24)
    box(body, -12, -12, 0, 24, 24, 20, c)
    poly(body, [at(-3, -12, 20), at(3, -12, 20), at(3, 12, 20), at(-3, 12, 20)], 'rgb(255 255 255 / 0.55)')
  }
  return g
}

/** Where the slots of each line are, for a number of slots in a row and of lines side by side. */
function plan(wrap: number, across: number) {
  const spots: P[][] = []
  let y = 0
  for (let i = 0; i < lines.length; i += across) {
    let x = 0
    let deep = 0
    for (const line of lines.slice(i, i + across)) {
      const slots = line.stages.length + 2
      spots.push(Array.from({ length: slots }, (_, s): P => [x + (s % wrap) * SW, y + Math.floor(s / wrap) * RD]))
      x += Math.min(slots, wrap) * SW + 80
      deep = Math.max(deep, Math.ceil(slots / wrap) * RD)
    }
    y += deep + 30
  }
  const corners = spots.flat().flatMap(([x, y]) => [at(x, y, 120), at(x + SW, y, 120), at(x, y + RD - 20), at(x + SW, y + RD - 20)])
  const xs = corners.map((c) => c[0])
  const ys = corners.map((c) => c[1])
  return { spots, x: Math.min(...xs), y: Math.min(...ys), w: Math.max(...xs) - Math.min(...xs), h: Math.max(...ys) - Math.min(...ys) }
}

function draw() {
  const W = document.body.clientWidth
  const H = document.body.clientHeight
  if (!W || !H) return
  const shown = lines
  if (!lines.length) lines = [{ name: '', stages: [1, 2, 3].map(() => ({ name: '', type: 'other' as const })), items: [], shipped: 0, scrapped: 0 }]
  let best: (ReturnType<typeof plan> & { k: number }) | undefined
  const longest = Math.max(...lines.map((l) => l.stages.length + 2))
  for (let wrap = Math.min(2, longest); wrap <= longest; wrap++)
    for (let across = 1; across <= Math.min(4, lines.length); across++) {
      const p = plan(wrap, across)
      const k = Math.min((W - 16) / p.w, (H - 24) / p.h, 1.4)
      if (!best || k >= best.k) best = { ...p, k }
    }
  const { spots, k } = best!
  const dx = (W - best!.w * k) / 2 - best!.x * k
  const dy = (H - best!.h * k) / 2 - best!.y * k
  svg.setAttribute('viewBox', `${-dx / k} ${-dy / k} ${W / k} ${H / k}`)
  const screen = ([x, y]: P): P => [x * k + dx, y * k + dy]

  ground.replaceChildren()
  const focused = (document.activeElement as HTMLElement | null)?.dataset.key
  names.replaceChildren()
  places.clear()
  const taken: [number, number, number, number][] = []
  const labels: { node: HTMLElement; p: P; rank: number }[] = []
  const label = (node: HTMLElement, p: P, rank: number) => labels.push({ node, p: screen(p), rank })
  const text = (words: string, cls: string) => {
    const d = document.createElement('div')
    d.className = cls
    d.textContent = words
    d.title = words
    return d
  }
  const press = (key: string, words: string, cls: string, act: (e: MouseEvent) => void) => {
    const b = document.createElement('button')
    b.type = 'button'
    b.dataset.key = key
    b.className = cls
    b.textContent = words
    b.onclick = (e) => { e.stopPropagation(); act(e) }
    return b
  }
  const openAt = (id: string, b: HTMLElement) => {
    const r = b.getBoundingClientRect()
    opener = b
    open(id, r.left, r.bottom + 4)
  }
  const seen = new Set<string>()

  lines.forEach((line, n) => {
    const color = colorOf(line.name)
    const s = spots[n]!
    const running = line.items.some((i) => i.kind === 'running')
    s.forEach(([x, y], i) => {
      poly(ground, [at(x, y), at(x + SW, y), at(x + SW, y + 180), at(x, y + 180)], mix('var(--flab-panel)', color, 10))
      box(ground, x, y + 100, 0, SW, 40, 8, mix('var(--flab-text-quiet)', 'var(--flab-panel)', 45))
      const [a, b] = [at(x, y + 120, 8), at(x + SW, y + 120, 8)]
      el('line', { class: running ? 'belt moving' : 'belt', x1: a[0], y1: a[1], x2: b[0], y2: b[1], style: 'stroke:var(--flab-panel);stroke-width:4;stroke-dasharray:10 10' }, ground)
      const stage = line.stages[i - 1]
      const here = line.items.filter((item) =>
        i === 0 ? !['succeeded', 'failed', 'cancelled'].includes(item.kind) && !line.stages.some((st) => st.name === item.stage)
          : stage ? !['succeeded', 'failed', 'cancelled'].includes(item.kind) && item.stage === stage.name : false)
      let top = 40
      if (stage) {
        top = machine(x, y, stage.type, color, here.some((h) => h.kind === 'running'), here.some((h) => h.kind === 'waiting'))
        if (stage.name) label(text(stage.name, 'quiet'), at(x + SW / 2, y + 172), 3)
      } else if (i === 0) {
        box(ground, x + 30, y + 30, 0, 60, 50, 8, mix(color, 'black', 15))
        if (line.name) label(text(line.name, 'factory'), at(x + SW / 2, y + 172), 2)
      } else {
        // The dock: what shipped on a truck, what didn't in a bin.
        shadow(ground, x + 15, y + 15, 100, 55)
        box(ground, x + 15, y + 20, 10, 62, 45, 36, mix('var(--flab-good-text)', 'var(--flab-panel)', 35))
        box(ground, x + 77, y + 24, 10, 24, 37, 24, color)
        for (const wx of [30, 62, 90]) {
          const [cx, cy] = at(x + wx, y + 66, 9)
          el('circle', { cx, cy, r: 9, style: 'fill:var(--flab-text)' }, ground)
        }
        box(ground, x + 108, y + 100, 8, 26, 34, 20, mix('var(--flab-bad-text)', 'var(--flab-panel)', 35))
        if (line.name) label(text(`${line.shipped} shipped · ${line.scrapped} scrapped, 7d`, 'quiet'), at(x + SW / 2, y + 172), 3)
        const done = line.items.filter((item) => ['succeeded', 'failed', 'cancelled'].includes(item.kind))
        const good = done.filter((d) => d.kind === 'succeeded').slice(0, 3)
        const bad = done.filter((d) => d.kind !== 'succeeded').slice(0, 2)
        for (const [list, spot] of [[good, (j: number): [number, number, number] => [x + 26 + j * 19, y + 42, 46]], [bad, (j: number): [number, number, number] => [x + 121, y + 108 + j * 18, 28]]] as const)
          list.forEach((item, j) => {
            const [px, py, pz] = spot(j)
            const p = at(px, py, pz)
            const g = crate(item, color)
            g.style.transform = `translate(${p[0]}px, ${p[1]}px) scale(0.7)`
            seen.add(item.run.ref.id)
            const b = press(item.run.ref.id, '', `hit${marked === item.run.ref.id ? ' marked' : ''}`, () => openAt(item.run.ref.id, b))
            b.setAttribute('aria-label', `${item.run.title}, ${item.kind}`)
            b.title = `${item.run.title} (${item.kind})`
            const c = screen([p[0], p[1] - 8])
            const size = Math.max(14, 22 * k)
            Object.assign(b.style, { left: `${c[0] - size / 2}px`, top: `${c[1] - size / 2}px`, width: `${size}px`, height: `${size}px` })
            names.append(b)
          })
      }
      const order: Kind[] = ['waiting', 'running', 'unknown', 'queued']
      here.sort((a, b) => order.indexOf(a.kind) - order.indexOf(b.kind))
      here.forEach((item, j) => {
        if (j > 5) return
        const id = item.run.ref.id
        const p = at(x + 20 + (j % 3) * 38 + (j > 2 ? 18 : 0), y + (j > 2 ? 133 : 112), 8)
        const g = crate(item, color)
        g.style.transform = `translate(${p[0]}px, ${p[1]}px)`
        places.set(id, screen(p))
        seen.add(id)
      })
      here.slice(0, 3).forEach((item, j) => {
        const id = item.run.ref.id
        const extra = j === 2 && here.length > 3 ? ` +${here.length - 3}` : ''
        const why = item.kind === 'unknown' ? 'Runner gone: ' : item.kind === 'queued' ? 'Queued: ' : !item.read ? 'Stage unknown: ' : ''
        const title = item.run.title.length > 28 ? `${item.run.title.slice(0, 27)}…` : item.run.title
        const b = press(id, `${why}${title}${extra}`, `${item.kind}${marked === id ? ' marked' : ''}`, () => (extra ? openList(here, b) : openAt(id, b)))
        b.title = item.run.title
        if (item.run.question) {
          const q = document.createElement('span')
          q.textContent = item.run.question.text
          b.append(q)
        }
        label(b, at(x + SW / 2, y + 45, top + 12), item.kind === 'waiting' ? 0 : 1)
      })
    })
  })
  for (const [id, g] of crates) if (!seen.has(id)) { g.remove(); crates.delete(id) }

  if (message) {
    const sign = text(message, 'factory')
    Object.assign(sign.style, { left: '8px', right: '8px', top: '8px', textAlign: 'center', whiteSpace: 'normal' })
    names.append(sign)
  }
  for (const { node, p, rank } of labels.sort((a, b) => a.rank - b.rank)) {
    names.append(node)
    if (rank > 1) node.style.maxWidth = `${Math.max(60, SW * k * (rank === 3 ? 1 : 1.3))}px`
    const w = node.offsetWidth
    const h = node.offsetHeight
    const left = Math.max(2, Math.min(W - w - 2, p[0] - w / 2))
    let y = Math.max(2, Math.min(H - h - 2, rank > 1 ? p[1] - h / 2 : p[1] - h))
    const hit = () => taken.find(([l, t, r, b]) => left < r && left + w > l && y < b && y + h > t)
    for (let other = hit(); other && rank < 2 && other[1] - h - 2 >= 0; other = hit()) y = other[1] - h - 2
    // A stage name with no room is left out, and the machine stays.
    if (rank === 3 && hit()) { node.remove(); continue }
    taken.push([left, y, left + w, y + h])
    Object.assign(node.style, { left: `${left}px`, top: `${y}px` })
  }
  if (focused) names.querySelector<HTMLElement>(`[data-key="${CSS.escape(focused)}"]`)?.focus()
  lines = shown
}

function showCard(x: number, y: number, ...content: HTMLElement[]) {
  card.replaceChildren(...content)
  card.hidden = false
  anchor = [x, y]
  const left = Math.max(6, Math.min(document.body.clientWidth - card.offsetWidth - 6, x - card.offsetWidth / 2))
  const top = Math.max(6, Math.min(document.body.clientHeight - card.offsetHeight - 6, y))
  Object.assign(card.style, { left: `${left}px`, top: `${top}px` })
}
function close() {
  card.hidden = true
  openId = undefined
  // The floor may have been drawn again since, so look for the button by its run.
  const key = opener?.dataset.key
  if (key) names.querySelector<HTMLElement>(`[data-key="${CSS.escape(key)}"]`)?.focus()
}
function make<K extends 'p' | 'div' | 'button'>(tag: K, words = '', cls = '') {
  const e = document.createElement(tag)
  e.textContent = words
  if (cls) e.className = cls
  return e
}
function openList(items: Item[], from: HTMLElement) {
  const r = from.getBoundingClientRect()
  openId = undefined
  opener = from
  const all = make('div')
  for (const item of items) {
    const b = make('button', item.run.title)
    b.onclick = (e) => { e.stopPropagation(); open(item.run.ref.id, r.left + r.width / 2, r.bottom + 4) }
    all.append(b)
  }
  showCard(r.left + r.width / 2, r.bottom + 4, make('p', `${items.length} runs here`), all)
  all.querySelector('button')?.focus()
}

function open(id: string, x: number, y: number, note = '', again = false) {
  const line = lines.find((l) => l.items.some((i) => i.run.ref.id === id))
  const item = line?.items.find((i) => i.run.ref.id === id)
  if (!line || !item) return close()
  openId = id
  const { run } = item
  if (!again) {
    marked = id
    void flab.select('run', run.ref)
    draw()
  }
  const title = make('p', run.title)
  title.style.fontWeight = '600'
  const state = { queued: 'Queued', running: 'Running', waiting: 'Waits for you', unknown: 'Its runner is gone', succeeded: 'Succeeded', failed: 'Failed', cancelled: 'Cancelled' }[item.kind]
  const content: HTMLElement[] = [title, make('p', [state, item.stage ? `at ${item.stage}` : 'stage not known', line.name, run.product].filter(Boolean).join(' · '))]
  if (run.reason) content.push(make('p', run.reason))
  const buttons = make('div')
  const q = run.question
  if (q) {
    content.push(make('p', q.text, 'q'))
    for (const option of q.options) {
      const b = make('button', option)
      b.onclick = async (e) => {
        e.stopPropagation()
        const answer = await flab.request('flab/run.answer', run.ref, { question: q.id, answer: option })
        if (answer.result === 'done') return close()
        if (answer.result !== 'declined') open(id, anchor[0], anchor[1], ('reason' in answer && answer.reason) || 'It may not have been sent.', true)
      }
      buttons.append(b)
    }
  }
  const go = make('button', 'Open run')
  go.onclick = () => void flab.show(run.ref)
  buttons.append(go)
  content.push(buttons)
  if (note) content.push(make('p', note))
  showCard(x, y, ...content)
  if (!again) buttons.querySelector('button')?.focus()
}

document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && !card.hidden) close() })
document.addEventListener('click', (e) => { if (!card.hidden && !card.contains(e.target as Node)) close() })
new ResizeObserver(() => { card.hidden = true; openId = undefined; draw() }).observe(document.body)
flab.onSelected('run', (ref: Ref | null) => { marked = ref?.id; draw() })

flab.watch(async (_, view) => {
  try {
    const all = (await view.list('flab/run')).filter((r) => !r.tool)
    const kindOf = (r: RunSummary): Kind => (r.state === 'finished' ? (r.result ?? 'cancelled') : r.state)
    const factoryOf = (r: RunSummary) => r.factory?.split('@')[0] ?? 'Unknown factory'
    const open = all.filter((r) => r.state !== 'finished')
    const ended = all.filter((r) => r.state === 'finished').sort((a, b) => String(b.ended).localeCompare(String(a.ended)))
    const newest = new Map<string, RunSummary>()
    for (const r of all) if (!newest.has(factoryOf(r))) newest.set(factoryOf(r), r)
    const wanted = new Map([...open.slice(0, 40), ...ended.slice(0, 8), ...newest.values()].map((r) => [r.ref.id, r]))
    const details = new Map<string, Run>()
    await Promise.all([...wanted.values()].map(async (r) => {
      try { details.set(r.ref.id, await view.read(r.ref)) } catch { /* Shown as not known. */ }
    }))
    const week = Date.now() - 7 * 86_400_000
    lines = [...newest.keys()].sort().map((name) => {
      const mine = [...open, ...ended].filter((r) => factoryOf(r) === name)
      const stages: Line['stages'] = [...(details.get(newest.get(name)!.ref.id)?.stages ?? [])]
      const items = mine.map((run): Item => {
        const d = details.get(run.ref.id)
        const stage = d?.visits.at(-1)?.stage ?? run.question?.stage
        // A run of an older version of the factory can be at a stage that isn't there any more.
        if (run.state !== 'finished' && stage && !stages.some((s) => s.name === stage)) stages.push({ name: stage, type: 'other' })
        return { run, kind: kindOf(run), stage, read: !!d || !!stage }
      })
      const recent = mine.filter((r) => r.ended && Date.parse(r.ended) >= week)
      return { name, stages, items, shipped: recent.filter((r) => r.result === 'succeeded').length, scrapped: recent.filter((r) => r.result !== 'succeeded').length }
    })
    message = all.length ? '' : 'The floor is quiet: there are no runs yet.'
    const waiting = open.filter((r) => r.state === 'waiting').length
    count.textContent = all.length ? `${open.filter((r) => r.state === 'running').length} running · ${waiting} waiting for you` : ''
  } catch (error) {
    message = `The runs can’t be read. ${error instanceof Error ? error.message : ''}`
  }
  draw()
  if (openId) open(openId, anchor[0], anchor[1], '', true)
})

draw()

import '@forkline/flab-tool/base.css'
import './style.css'
import { connect, type Ref, type Run } from '@forkline/flab-tool'

type Point = [x: number, y: number, z: number]
interface Machine {
  name: string
  /** Agents work with an arm, checks scan, and a person opens the gate. */
  type: 'arm' | 'scanner' | 'gate'
  x: number
  hand: Point
}
interface Parcel {
  ref: Ref<'flab/run'>
  title: string
  color: string
  /** The stage where the run is. After the last one, it is done. */
  stage: number
  question: { id: number; options: string[] } | undefined
  at: Point
  /** On its way back, the corners that it goes by. */
  detour: Point[]
  /** Where it is going along the belt. */
  goal: number
  speed: number
  fall: number
  flash: number
  since: string
  /** How many are before it at its stage. */
  place: number
  /** Where its name is, on the screen. */
  label: [x: number, y: number] | undefined
  tag: HTMLButtonElement
}

const flab = await connect<{ selects: { run: 'flab/run' } }>()
const canvas = document.body.appendChild(document.createElement('canvas'))
const paint = canvas.getContext('2d') as CanvasRenderingContext2D
const count = document.body.appendChild(document.createElement('div'))
count.className = 'count'
const isCalm = matchMedia('(prefers-reduced-motion: reduce)').matches

const BELT = 0.36
const RETURN = 1.95
const STEP = 2.8
/** How far the arms reach above the floor. */
const TALL = 1.3
/** Where one step along the belt and one towards you lead on the screen. */
const ALONG = [0.95, 0.3] as const
const NEARER = [-0.62, 0.42] as const
const parcels = new Map<string, Parcel>()
const sparks: { at: Point; speed: Point; age: number }[] = []
const rings: { at: Point; age: number }[] = []
let machines: Machine[] = []
let shipped: { id: string; color: string }[] = []
let selected: string | undefined
let opened = 0
let isFirst = true

const end = () => machines.length * STEP + 0.5
const lerp = (a: number, b: number, share: number) => a + (b - a) * share
const between = (value: number) => Math.min(1, Math.max(0, value))
/** Goes a little too far, and comes back. */
const pop = (t: number) => 1 + 2.2 * (between(t) - 1) ** 3 + 1.2 * (between(t) - 1) ** 2

// What the runs say

flab.watch(async (_, view) => {
  const all = await view.list('flab/run')
  const recent = all.filter(({ product }) => product).slice(0, 24)
  const runs = await Promise.all(recent.map(({ ref }) => view.read(ref)))
  const line = runs.find(({ stages }) => stages.length > 0)?.stages ?? []
  if (line.map(({ name }) => name).join() !== machines.map(({ name }) => name).join()) {
    machines = line.map(({ name, type }, index) => ({
      name,
      type: type === 'ask' ? 'gate' : type === 'checks' || type === 'run' ? 'scanner' : 'arm',
      x: index * STEP + 1.6,
      hand: [index * STEP + 1.3, -0.75, 2.1],
    }))
    opened = 0
  }
  const active = runs.filter(({ state }) => state !== 'finished')
  // The oldest one has the first colour, and keeps it.
  const colorOf = (id: string) =>
    tone(groups[(all.length - all.findIndex(({ ref }) => ref.id === id)) % 5])
  for (const run of active.toReversed()) place(run, colorOf(run.ref.id))
  for (const [id, parcel] of parcels) {
    const run = runs.find(({ ref }) => ref.id === id)
    if (run && run.state !== 'finished') continue
    if (run?.result === 'succeeded') ship(id, parcel)
    else remove(id, parcel)
  }
  if (isFirst)
    shipped = runs
      .filter(({ result }) => result === 'succeeded')
      .map(({ ref }) => ({ id: ref.id, color: colorOf(ref.id) }))
  isFirst = false
  queue()
})

function place(run: Run, hue: string) {
  const visit = run.visits.at(-1)
  const stage = Math.max(
    0,
    machines.findIndex(({ name }) => name === visit?.stage),
  )
  let parcel = parcels.get(run.ref.id)
  if (!parcel) {
    const tag = document.body.appendChild(document.createElement('button'))
    parcel = {
      ref: run.ref,
      title: run.title,
      color: hue,
      stage,
      question: undefined,
      at: [isFirst ? stationOf(stage) : -0.7, 0, 0],
      detour: [],
      goal: 0,
      speed: 0,
      fall: isFirst ? -1.15 - 0.16 * stage : 0,
      flash: 0,
      since: '',
      place: 0,
      label: undefined,
      tag,
    }
    parcels.set(run.ref.id, parcel)
    tag.style.setProperty('--color', parcel.color)
    tag.style.opacity = '0'
    tag.onclick = () => press(run.ref.id)
  }
  if (stage < parcel.stage) {
    // Something wasn't right, so it goes back on the other belt.
    parcel.flash = 1
    const back = stationOf(stage) - 1.25
    const turn = parcel.at[0] + 0.9
    parcel.detour = [
      [turn, 0, 0],
      [turn, RETURN, 0],
      [back, RETURN, 0],
      [back, 0, 0],
    ]
  }
  parcel.stage = stage
  parcel.since = visit?.started ?? ''
  parcel.question = run.question && { id: run.question.id, options: run.question.options }
  const { question } = run
  parcel.tag.className = question ? 'tag asks' : 'tag'
  parcel.tag.replaceChildren(document.createElement('i'), question ? question.text : run.title)
  parcel.tag.title = run.title
}

/** The first one is in the machine, and the others wait before it. */
function queue() {
  for (const [stage] of machines.entries()) {
    const here = [...parcels.values()].filter((parcel) => parcel.stage === stage)
    here.sort((a, b) => a.since.localeCompare(b.since))
    here.forEach((parcel, place) => {
      parcel.place = place
      parcel.goal = stationOf(stage) - place * 1.05
    })
  }
}

const stationOf = (stage: number) =>
  (machines[stage]?.x ?? 0) - (machines[stage]?.type === 'gate' ? 0.6 : 0)

function ship(id: string, parcel: Parcel) {
  parcel.stage = machines.length
  parcel.question = undefined
  parcel.tag.className = 'tag'
  parcel.tag.replaceChildren(document.createElement('i'), parcel.title)
  parcel.goal = end()
  if (parcel.at[0] < end() - 0.01) return
  shipped = [{ id, color: parcel.color }, ...shipped]
  rings.push({ at: [end() + 1.3, 0, 0.5], age: 0 })
  remove(id, parcel)
}

function remove(id: string, parcel: Parcel) {
  parcel.tag.remove()
  parcels.delete(id)
}

/** Selects the run for the other tools, and answers what it asks. Flab asks you again first. */
async function press(id: string) {
  const parcel = parcels.get(id)
  if (!parcel) return
  selected = id
  await flab.select('run', parcel.ref)
  const [answer] = parcel.question?.options ?? []
  if (!parcel.question || !answer) return
  await flab.request('flab/run.answer', parcel.ref, { question: parcel.question.id, answer })
}

// Colours, from the theme

const groups = ['groups-a', 'groups-b', 'groups-e', 'groups-f', 'groups-d']
const theme = getComputedStyle(document.documentElement)
const tone = (name = 'text') => theme.getPropertyValue(`--flab-${name}`)
const mix = (color: string, other: string, share: number) =>
  `color-mix(in srgb, ${color}, ${other} ${Math.round(share * 100)}%)`

// Drawing. x goes along the belt, y towards you, and z up.

let unit = 40
let left = 0
let above = 0
const flat = (x: number, y: number, z = 0): [number, number] => [
  left + (x * ALONG[0] + y * NEARER[0]) * unit,
  above + (x * ALONG[1] + y * NEARER[1] - z) * unit,
]

function shape(points: [number, number][], fill: string, stroke?: string, width = 1) {
  paint.beginPath()
  for (const [x, y] of points) paint.lineTo(x, y)
  paint.closePath()
  paint.fillStyle = fill
  paint.fill()
  if (!stroke) return
  paint.strokeStyle = stroke
  paint.lineWidth = width
  paint.stroke()
}

function box([x, y, z]: Point, [w, d, h]: Point, color: string, edge?: string) {
  const [x2, y2, z2] = [x + w, y + d, z + h]
  const line = edge ?? mix(color, 'white', 0.22)
  shape(
    [flat(x, y2, z), flat(x2, y2, z), flat(x2, y2, z2), flat(x, y2, z2)],
    mix(color, 'black', 0.2),
  )
  shape(
    [flat(x2, y, z), flat(x2, y2, z), flat(x2, y2, z2), flat(x2, y, z2)],
    mix(color, 'black', 0.42),
  )
  shape(
    [flat(x, y, z2), flat(x2, y, z2), flat(x2, y2, z2), flat(x, y2, z2)],
    mix(color, 'white', 0.1),
    line,
  )
}

function glow([x, y, z]: Point, size: number, color: string, strength: number) {
  const [cx, cy] = flat(x, y, z)
  const light = paint.createRadialGradient(cx, cy, 0, cx, cy, size * unit)
  light.addColorStop(0, `rgb(from ${color} r g b / ${strength})`)
  light.addColorStop(1, `rgb(from ${color} r g b / 0)`)
  paint.fillStyle = light
  paint.fillRect(cx - size * unit, cy - size * unit, 2 * size * unit, 2 * size * unit)
}

function stroke(points: Point[], width: number, color: string) {
  paint.beginPath()
  for (const [x, y, z] of points) paint.lineTo(...flat(x, y, z))
  paint.lineWidth = width * unit
  paint.lineCap = 'round'
  paint.lineJoin = 'round'
  paint.strokeStyle = color
  paint.stroke()
}

function belt(from: number, to: number, y: number, way: 1 | -1, now: number) {
  if (to <= from) return
  const steel = tone('quiet')
  box(
    [from, y - 0.62, 0],
    [to - from, 1.24, BELT],
    mix(steel, 'white', 0.06),
    mix(steel, 'white', 0.3),
  )
  const speed = (now * 0.0011 * way) % 0.5
  for (let x = Math.ceil(from * 2) / 2 - 0.5; x < to; x += 0.5) {
    const at = x + ((speed + 0.5) % 0.5)
    if (at < from + 0.1 || at > to - 0.1) continue
    const tip = at + 0.12 * way
    paint.beginPath()
    paint.moveTo(...flat(at, y - 0.42, BELT))
    paint.lineTo(...flat(tip, y, BELT))
    paint.lineTo(...flat(at, y + 0.42, BELT))
    paint.strokeStyle = mix(steel, tone('text-quiet'), 0.4)
    paint.lineWidth = unit * 0.05
    paint.stroke()
  }
}

/** The name of a stage, painted on the floor. */
function sign(text: string, x: number, y: number, isBusy: boolean, share: number) {
  const [cx, cy] = flat(x, y)
  paint.save()
  paint.transform(...ALONG, ...NEARER, cx, cy)
  paint.font = `700 ${unit * 0.72}px ${tone('type-title')}`
  paint.textAlign = 'center'
  paint.textBaseline = 'middle'
  paint.globalAlpha = share * (isBusy ? 0.95 : 0.4)
  paint.fillStyle = (isBusy ? tone('selected-text') : tone('text-quiet')) as string
  paint.fillText(text.toUpperCase(), 0, 0)
  paint.restore()
}

/** What stands behind the parcels. */
function machineBack({ type, x }: Machine, share: number, now: number, working?: Parcel) {
  const steel = mix(tone('quiet'), tone('text-quiet'), 0.22)
  if (type === 'arm') {
    box([x - 0.75, -2.35, 0], [1.5, 1.35, 0.95 * share], steel)
    for (let light = 0; light < 3; light++) {
      const isOn = working && Math.sin(now / 90 + light * 2.1 + x) > -0.2
      const [cx, cy] = flat(x - 0.45 + light * 0.3, -1, 0.6 * share)
      paint.fillStyle = isOn ? tone('measure') : mix(steel, 'black', 0.35)
      paint.fillRect(cx - unit * 0.07, cy - unit * 0.05, unit * 0.14, unit * 0.14)
    }
    return
  }
  const height = 2.1 * share
  box([x - 0.32, -1.25, 0], [0.64, 0.4, height], steel)
  if (type === 'scanner') return
  const amber = tone('attention-text')
  box(
    [x - 0.2, -1.15, height],
    [0.4, 0.2, 0.34 * share],
    working ? amber : mix(steel, 'black', 0.2),
  )
  if (working) glow([x, -1.05, height + 0.2], 2.1, amber, 0.28 + 0.22 * Math.sin(now / 190))
}

function arm(one: Machine, share: number, now: number, working?: Parcel) {
  const { x } = one
  const circle = [Math.sin(now / 230) * 0.24, Math.cos(now / 170) * 0.2]
  const goal: Point = working
    ? [x + (circle[0] ?? 0), circle[1] ?? 0, BELT + 0.98 + Math.abs(Math.sin(now / 120)) * 0.14]
    : [x - 0.35, -0.6, 1.75 + Math.sin(now / 900 + x) * 0.05]
  one.hand = one.hand.map((from, axis) => lerp(from, goal[axis] ?? 0, 0.14)) as Point
  const [hx, hy, hz] = one.hand
  const root: Point = [x, -1.65, 0.95 * share]
  const elbow: Point = [lerp(x, hx, 0.35), lerp(-1.65, hy, 0.3), (hz * 0.55 + 1.55) * share]
  const hand: Point = [hx, hy, hz * share]
  const steel = mix(tone('quiet'), tone('text-quiet'), 0.4)
  const hue = working ? tone('measure') : steel
  stroke([root, elbow], 0.34, mix(hue, 'black', 0.3))
  stroke([root, elbow], 0.22, hue)
  stroke([elbow, hand], 0.24, mix(hue, 'black', 0.2))
  stroke([elbow, hand], 0.13, mix(hue, 'white', 0.25))
  for (const joint of [root, elbow]) {
    paint.beginPath()
    paint.arc(...flat(...joint), unit * 0.2, 0, 7)
    paint.fillStyle = mix(tone('panel'), 'white', 0.12)
    paint.fill()
    paint.lineWidth = unit * 0.05
    paint.strokeStyle = mix(hue, 'white', 0.4)
    paint.stroke()
  }
}

/** What stands in front of the parcels. */
function machineFront(one: Machine, share: number, now: number, open: number, working?: Parcel) {
  const { x } = one
  if (one.type === 'arm') return arm(one, share, now, working)
  const steel = mix(tone('quiet'), tone('text-quiet'), 0.22)
  const height = 2.1 * share
  if (one.type === 'scanner') {
    const sweep = x + Math.sin(now / 260) * 0.42
    if (working) {
      const color = tone('good-text')
      paint.globalCompositeOperation = 'lighter'
      const ends = [
        flat(sweep, -0.55, BELT),
        flat(sweep, 0.55, BELT),
        flat(sweep, 0.55, height),
        flat(sweep, -0.55, height),
      ] as [number, number][]
      shape(ends, `color-mix(in srgb, ${color} 26%, transparent)`)
      paint.globalCompositeOperation = 'source-over'
      stroke(
        [
          [sweep, -0.6, BELT],
          [sweep, 0.6, BELT],
        ],
        0.06,
        color,
      )
    }
    box([x - 0.32, 0.82, 0], [0.64, 0.4, height], steel)
    box(
      [x - 0.42, -1.35, height],
      [0.84, 2.67, 0.5 * share],
      working ? mix(steel, tone('good-text'), 0.3) : steel,
    )
    return
  }
  const angle = open * 1.35
  const tip: Point = [x, -1 + Math.cos(angle) * 2, (1.05 + Math.sin(angle) * 2) * share]
  const amber = tone('attention-text')
  const base: Point = [x, -1, 1.05 * share]
  stroke([base, tip], 0.17, amber)
  for (let part = 0.12; part < 1; part += 0.24) {
    const at = (share: number) =>
      base.map((from, axis) => lerp(from, tip[axis] as number, share)) as Point
    stroke([at(part), at(part + 0.07)], 0.12, tone('background'))
  }
}

function parcelBox(parcel: Parcel) {
  const [x, y, z] = parcel.at
  const size = 0.42
  const color =
    parcel.flash > 0 ? mix(parcel.color, tone('bad-text'), parcel.flash * 0.8) : parcel.color
  const shadow = [
    [-1, -1],
    [1, -1],
    [1, 1],
    [-1, 1],
  ].map(([a = 0, b = 0]) => flat(x + a * size * 1.15 + 0.06, y + b * size * 1.15 + 0.06, BELT))
  if (z < 2) shape(shadow, `rgb(0 0 0 / ${0.35 * (1 - z / 2)})`)
  const isChosen = parcel.ref.id === selected
  box(
    [x - size, y - size, BELT + z],
    [2 * size, 2 * size, 0.78],
    color,
    isChosen ? 'white' : undefined,
  )
  // The tape.
  const top = BELT + z + 0.78
  shape(
    [
      flat(x - size, y - 0.09, top),
      flat(x + size, y - 0.09, top),
      flat(x + size, y + 0.09, top),
      flat(x - size, y + 0.09, top),
    ],
    mix(color, 'white', 0.55),
  )
}

// Moving

function move(parcel: Parcel, seconds: number) {
  if (parcel.fall < 1) {
    parcel.fall += seconds * 1.6
    const t = between(parcel.fall)
    // Two small jumps at the end.
    const bounce =
      t < 0.55 ? 1 - (t / 0.55) ** 2 : t < 0.83 ? 0.1 * (1 - ((t - 0.69) / 0.14) ** 2) : 0
    parcel.at[2] = Math.max(0, bounce) * 5
    if (parcel.fall < 0) parcel.at[2] = 99
    return
  }
  parcel.flash = Math.max(0, parcel.flash - seconds * 0.45)
  const goal = parcel.detour[0] ?? [parcel.goal, 0, 0]
  const distance = Math.hypot(goal[0] - parcel.at[0], goal[1] - parcel.at[1])
  const isLast = parcel.detour.length === 0
  const wanted = isLast ? Math.min(4.2, 0.5 + distance * 3.4) : 4.6
  parcel.speed = isCalm ? 1e6 : lerp(parcel.speed, wanted, between(seconds * 9))
  const step = Math.min(distance, parcel.speed * seconds)
  if (distance > 0) {
    parcel.at[0] += ((goal[0] - parcel.at[0]) / distance) * step
    parcel.at[1] += ((goal[1] - parcel.at[1]) / distance) * step
  }
  if (distance - step < 0.005) {
    if (parcel.detour.length > 0) parcel.detour.shift()
    else if (parcel.stage === machines.length) ship(parcel.ref.id, parcel)
  }
}

let last = 0
let gate = 0
function draw(now: number) {
  requestAnimationFrame(draw)
  const seconds = Math.min(0.05, (now - last) / 1000)
  last = now
  const { innerWidth: width, innerHeight: height, devicePixelRatio: scale } = window
  if (canvas.width !== Math.round(width * scale) || canvas.height !== Math.round(height * scale)) {
    canvas.width = Math.round(width * scale)
    canvas.height = Math.round(height * scale)
  }
  paint.setTransform(scale, 0, 0, scale, 0, 0)
  paint.clearRect(0, 0, width, height)
  if (machines.length === 0) return
  opened = isCalm ? 9 : opened + seconds

  // The whole floor fits, whatever the size of the panel.
  const [from, to, back, front] = [-1.5, end() + 2.4, -2.7, 3.6]
  const [wide, high] = [
    (to - from) * ALONG[0] - (front - back) * NEARER[0],
    (to - from) * ALONG[1] + (front - back) * NEARER[1] + TALL + 0.4,
  ]
  unit = Math.min((width - 16) / wide, (height - 24) / high)
  left = (width - wide * unit) / 2 - (from * ALONG[0] + front * NEARER[0]) * unit
  above = (height - high * unit) / 2 - 6 + (TALL - from * ALONG[1] - back * NEARER[1]) * unit

  const floor = pop(opened / 0.5)
  const [mx, my] = [(from + to) / 2, (front + back) / 2]
  const [w, d] = [((to - from) / 2) * floor, ((front - back) / 2) * floor]
  box(
    [mx - w, my - d, -0.4],
    [2 * w, 2 * d, 0.4],
    mix(tone('background'), tone('quiet'), 0.55),
    tone('line'),
  )
  paint.strokeStyle = tone('line')
  paint.lineWidth = 1
  paint.globalAlpha = 0.5 * between(opened * 2)
  paint.beginPath()
  for (let x = Math.ceil(mx - w); x < mx + w; x++) {
    paint.moveTo(...flat(x, my - d))
    paint.lineTo(...flat(x, my + d))
  }
  for (let y = Math.ceil(my - d); y < my + d; y++) {
    paint.moveTo(...flat(mx - w, y))
    paint.lineTo(...flat(mx + w, y))
  }
  paint.stroke()
  paint.globalAlpha = 1

  const all = [...parcels.values()]
  for (const parcel of all) move(parcel, seconds)
  const workingAt = (index: number) =>
    all.find(
      ({ stage, at, fall }) =>
        stage === index && fall >= 1 && at[1] === 0 && Math.abs(at[0] - stationOf(index)) < 0.05,
    )
  const share = (index: number) =>
    pop((opened - 0.45 - index * 0.13) / 0.45) * Number(opened > 0.45 + index * 0.13)
  const grown = (delay: number) => 1 - (1 - between((opened - delay) / 0.6)) ** 3

  machines.forEach(({ name, x }, index) => {
    sign(name, x, 3.1, Boolean(workingAt(index)), between((opened - 0.7 - index * 0.1) / 0.3))
  })
  const line = [-1.2, end() + 0.45] as const
  machines.forEach((one, index) => {
    if (share(index) > 0)
      machineBack(
        one,
        share(index),
        now,
        one.type === 'gate' ? all.find((p) => p.question) : workingAt(index),
      )
  })
  // An arm reaches over the belt, so the belt is below everything, and what is nearer comes later.
  belt(line[0], lerp(line[0], line[1], grown(0.2)), 0, 1, now)
  const returns = [0.2, end() - 1.6] as const
  belt(lerp(returns[1], returns[0], grown(0.4)), returns[1], RETURN, -1, now)
  pallet(grown(0.6))

  const isOpen = all.some(({ stage, at }) => stage === machines.length && at[0] < end() - 0.2)
  gate = lerp(gate, isOpen ? 1 : 0, between(seconds * 11))
  const things = [
    ...all.map((parcel) => ({ depth: parcel.at[0] + parcel.at[1], draw: () => parcelBox(parcel) })),
    ...machines.map((one, index) => ({
      depth: one.x + (one.type === 'arm' ? 0.2 : 0.3),
      draw: () => {
        if (share(index) <= 0) return
        const busy = workingAt(index)
        machineFront(one, share(index), now, gate, busy)
        if (busy && one.type === 'arm' && !isCalm) work(one, busy)
      },
    })),
  ]
  for (const { draw } of things.sort((a, b) => a.depth - b.depth)) draw()
  shine(seconds)
  labels(all, seconds)
}

function work({ hand: [x, y, z] }: Machine, { color }: Parcel) {
  glow([x, y, z], 0.95, color, 0.55)
  glow([x, y, z], 0.32, 'white', 0.9)
  if (Math.random() < 0.55)
    sparks.push({
      at: [x, y, z],
      speed: [Math.random() * 4 - 2, Math.random() * 4 - 2, 1.5 + Math.random() * 2.5],
      age: 0,
    })
}

function shine(seconds: number) {
  for (const spark of sparks) {
    const before = [...spark.at] as Point
    spark.speed[2] -= 11 * seconds
    spark.at = spark.at.map((from, axis) => from + (spark.speed[axis] as number) * seconds) as Point
    spark.age += seconds
    stroke([before, spark.at], 0.055, mix('#ffd27a', 'white', between(1 - spark.age * 4)))
  }
  for (const ring of rings) {
    ring.age += seconds
    const [cx, cy] = flat(...ring.at)
    paint.beginPath()
    paint.ellipse(cx, cy, unit * (0.6 + ring.age * 3), unit * (0.6 + ring.age * 3) * 0.55, 0, 0, 7)
    paint.lineWidth = unit * 0.12 * between(1 - ring.age * 1.4)
    paint.strokeStyle = tone('good-text')
    if (ring.age < 0.7) paint.stroke()
  }
  const isOver = (thing: { age: number }) => thing.age > 0.7
  if (sparks[0] && isOver(sparks[0])) sparks.shift()
  if (rings[0] && isOver(rings[0])) rings.shift()
}

/** What is done stands at the end, at most eight of them. */
function pallet(share: number) {
  if (share < 0.05) return
  const x = end() + 0.75
  const wood = mix('#8a6a45', tone('panel'), 0.35)
  box([x, -0.95, 0], [1.6 * share, 1.9, 0.22], wood)
  shipped
    .slice(0, 8)
    .toReversed()
    .forEach(({ color }, place) => {
      if (opened < 1 + place * 0.06) return
      const [column, row, floor] = [place % 2, Math.floor(place / 2) % 2, Math.floor(place / 4)]
      box(
        [x + 0.08 + row * 0.74, -0.8 + column * 0.8, 0.22 + floor * 0.66],
        [0.7, 0.74, 0.64],
        mix(color, tone('panel'), 0.25),
      )
    })
}

function labels(all: Parcel[], seconds: number) {
  for (const parcel of all) {
    const { tag, at, ref, stage, question, detour, place } = parcel
    // A question is above its parcel, and so is a name on its way back or out. The others are behind
    // the machines, out of the way.
    const isAbove = question !== undefined || detour.length > 0 || stage === machines.length
    const goal = isAbove
      ? flat(at[0], at[1], at[2] + BELT + 1.25)
      : flat(at[0] + 0.75, -2.1, 1.5 + place * 0.45)
    goal[0] -= isAbove ? tag.offsetWidth / 2 : 0
    goal[0] = Math.max(8, Math.min(goal[0], innerWidth - tag.offsetWidth - 8))
    const from = parcel.fall < 1 ? goal : (parcel.label ?? goal)
    const share = isCalm ? 1 : between(seconds * 12)
    parcel.label = [lerp(from[0], goal[0], share), lerp(from[1], goal[1], share)]
    tag.style.transform = `translate(${parcel.label[0].toFixed(2)}px, ${parcel.label[1].toFixed(2)}px) translateY(-50%)`
    tag.style.opacity = at[2] > 0.4 ? '0' : '1'
    tag.setAttribute('aria-pressed', String(ref.id === selected))
  }
  const [x, y] = flat(end() + 1.6, 0, 2.2)
  count.textContent = shipped.length > 0 ? `${shipped.length} shipped` : ''
  count.style.transform = `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px) translate(-50%, -100%)`
  // A name on its way out needs the room.
  const isLeaving = all.some(({ stage }) => stage === machines.length)
  count.style.opacity = opened > 1.2 && !isLeaving ? '1' : '0'
}
requestAnimationFrame(draw)

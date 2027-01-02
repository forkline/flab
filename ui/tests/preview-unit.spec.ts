/** What a preview can do, and the copy that it writes into. */
// First, since the rest looks at the browser when it is loaded.
import './as-chromium.ts'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Published, Ref, SharedRecord } from '@forkline/flab-tool'
import type { Theme } from '@forkline/flab-tool/protocol'
import { expect, test } from '@playwright/test'
import type { FlabApi, Reader } from '../shell/src/api.ts'
import { hostTool, inPreview, ruleOf } from '../shell/src/host.ts'
import { beatOfPage, createPageTime } from '../shell/src/page-time.ts'
import { copyOf } from '../shell/src/preview-copy.ts'
import { rightsNow } from '../shell/src/rights.ts'
import type { Adds } from '../shell/src/shared.ts'
import { pressedIn, wentIn } from '../shell/src/talk/keyboard.ts'
import { inFull, quoted } from '../shell/src/visibly.ts'

/** Every message that the library can send, from its own code. */
function messages() {
  const text = readFileSync(join(import.meta.dirname, '../tool/src/protocol.ts'), 'utf8')
  const types = ['Request', 'FromTool'].map((name) => {
    const begin = text.indexOf(`export type ${name} =`)
    expect(begin, name).toBeGreaterThan(-1)
    return text.slice(begin, text.indexOf('\n\n', begin))
  })
  return [...new Set([...types.join('\n').matchAll(/\btype: '([^']+)'/g)].map(([, type]) => type))]
}

// Each of them replaces what a browser has.
test.describe.configure({ mode: 'default' })

test('every request of a tool has a rule in a preview, and nothing else has one', () => {
  const known = messages()
  // Otherwise the test reads the wrong part of the file.
  expect(known.length).toBeGreaterThan(25)
  expect(Object.keys(inPreview).toSorted()).toEqual(known.toSorted())
  for (const type of known) expect(ruleOf(type as string), type).toBeDefined()
  // Those that a table has by itself aren't rules.
  for (const type of ['constructor', '__proto__', 'toString', 'new'])
    expect(ruleOf(type), type).toBeUndefined()
})

test('what writes, goes somewhere or can’t be taken back never just happens in a preview', () => {
  const by = (rule: string) =>
    Object.entries(inPreview)
      .filter(([, is]) => is === rule)
      .map(([type]) => type)
      .toSorted()
  expect(by('inside')).toEqual(['change', 'create', 'publish', 'remove', 'save'])
  const press = ['choose', 'commands', 'goes-on', 'new-work', 'select', 'show', 'terminal']
  expect(by('press')).toEqual(press)
  expect(by('line')).toEqual(['act', 'open'])
  // A command asks as in any tool: once for the conversation, which the core holds.
  expect(inPreview.run).toBe('happens')
})

const kind = 'acme/note'
const ref = (id: string): Ref => ({ connection: 'local', kind, id })
const record = (id: string, data: SharedRecord['data'], revision = 1): SharedRecord => ({
  ref: ref(id),
  data,
  revision,
  created: '2026-12-01T10:00:00Z',
  problems: [],
})

/** Flab with two notes. Whatever would write throws. */
function there() {
  const never = (what: string) => () => {
    throw new Error(`${what} reached Flab`)
  }
  const notes = [record('b', { text: 'two', size: 2 }, 3), record('a', { text: 'one', size: 1 })]
  const hears: ((event: Published) => void)[] = []
  const reader = (): Reader =>
    ({
      read: async (wanted: Ref) => {
        const found = notes.find((one) => one.ref.id === wanted.id)
        if (!found) throw new Error('Flab has no such note')
        return found
      },
      list: async () => notes,
      query: async () => ({
        rows: notes.map(({ ref, data }) => ({ ref, data })),
        more: 0,
        missing: [],
      }),
      close: () => {},
    }) as unknown as Reader
  const api = {
    reader,
    write: never('write'),
    publish: never('publish'),
    save: never('save'),
    sawConversation: never('sawConversation'),
    load: async (_: string, key: string) =>
      key === 'never' ? new Promise(() => {}) : key === 'kept' ? '"before"' : null,
    events: async () => [],
    listen: (_: string[], hear: (event: Published) => void) => {
      hears.push(hear)
      return () => {}
    },
  } as unknown as FlabApi
  return { api, notes, copy: copyOf(api, 'local/notes') }
}

test('a preview writes into a copy that only it sees', async () => {
  const { copy, notes } = there()
  let changes = 0
  const reader = copy.reader('flab', () => changes++)
  await reader.list(kind, null)

  const made = await copy.write('', { type: 'create', kind, data: { text: 'three', size: 3 } })
  expect(made).toMatchObject({ result: 'done', revision: 1 })
  // It is told once, as from Flab itself.
  expect(changes).toBe(1)
  await copy.write('', { type: 'create', kind, as: 'c', data: { text: 'four', size: 4 } })
  expect(changes).toBe(1)
  expect(
    await copy.write('', { type: 'change', ref: ref('b'), revision: 3, data: { text: 'TWO' } }),
  ).toMatchObject({ result: 'done', revision: 4 })
  expect(await copy.write('', { type: 'remove', ref: ref('a'), revision: 1 })).toMatchObject({
    result: 'done',
  })

  const now = copy.reader('flab', () => {})
  const texts = (await now.list(kind, null)).map((one) => (one as SharedRecord).data.text)
  expect(texts).toEqual(['four', 'three', 'TWO'])
  expect(await now.read(ref('b'))).toMatchObject({ data: { text: 'TWO' }, revision: 4 })
  await expect(now.read(ref('a'))).rejects.toThrow('no record')
  const answer = await now.query({ from: kind, where: { size: '3' } })
  expect(answer.rows.map(({ data }) => data.text)).toEqual(['three'])
  // Flab still has what it had.
  expect(notes.map(({ data }) => data.text)).toEqual(['two', 'one'])
})

test('the copy refuses what Flab refuses', async () => {
  const { copy } = there()
  const change = { type: 'change', ref: ref('b'), revision: 2, data: {} } as const
  expect(await copy.write('', change)).toMatchObject({ result: 'outdated' })
  expect(await copy.write('', { type: 'remove', ref: ref('x'), revision: 1 })).toMatchObject({
    result: 'refused',
  })
  expect(await copy.write('', { type: 'create', kind, as: 'a', data: {} })).toMatchObject({
    result: 'refused',
  })
  const text = 'x'.repeat(300_000)
  expect(await copy.write('', { type: 'create', kind, data: { text } })).toMatchObject({
    result: 'refused',
  })
  // Nor can it fill the page's memory.
  const some = JSON.stringify('x'.repeat(1_000_000))
  for (let n = 0; n < 19; n++) await copy.save('', `${n}`, some)
  await expect(copy.save('', 'more', some)).rejects.toThrow('20 MB')
})

test('what it keeps and publishes stays with it', async () => {
  const { copy } = there()
  // A change of a tool begins with what the tool kept.
  expect(await copy.load('', 'kept')).toBe('"before"')
  await copy.save('', 'kept', '"after"')
  expect(await copy.load('', 'kept')).toBe('"after"')
  expect(await there().copy.load('', 'kept')).toBe('"before"')
  // A new one doesn't begin with what an older one of the same name kept.
  const fresh = copyOf(there().api, 'local/notes', true)
  expect(await fresh.load('', 'kept')).toBeNull()
  await fresh.save('', 'kept', '"mine"')
  expect(await fresh.load('', 'kept')).toBe('"mine"')

  const heard: string[] = []
  const deaf = copy.listen(['acme/done'], ({ event }) => heard.push(event))
  await copy.publish('', { event: 'acme/done', about: ref('a'), data: {} })
  await copy.publish('', { event: 'acme/other', about: ref('a'), data: {} })
  deaf()
  await copy.publish('', { event: 'acme/done', about: ref('a'), data: {} })
  expect(heard).toEqual(['acme/done'])
  expect(await copy.events('acme/done')).toHaveLength(2)
  // Looking at it isn't looking at a conversation.
  copy.sawConversation('c1', true)
})

// The whole way from a message to what Flab does with it

const target: Ref = { connection: 'local', kind: 'flab/run', id: 'r1' }
const manifest = {
  name: 'local/notes',
  from: 'you',
  reads: ['flab/run', kind],
  writes: [kind],
  requests: ['flab/run.answer', 'flab/run.cancel', 'acme/note.archive', 'flab/factory.draft'],
  commands: { list: 'ls' },
  inputs: { run: 'flab/run' },
  selects: { run: 'flab/run' },
  listens: [],
  events: ['acme/done'],
} as unknown as Parameters<typeof hostTool>[1]['manifest']

/**
 * A preview in a frame that is no real one. `person` is where the keyboard is, and whether they
 * pressed something in the last seconds, or do so later. `isKept` is for a tool that they have.
 */
async function preview(
  person: { isIn: boolean; pressed: boolean | 'later' },
  other: {
    manifest?: object
    api?: object
    looksUp?: () => Promise<unknown>
    isKept?: boolean
  } = {},
) {
  const did: string[] = []
  const lines: { would: string; pressed: boolean | 'perhaps' }[] = []
  const says =
    <T>(what: string, gives: T) =>
    async () => {
      did.push(what)
      return gives
    }
  let port: MessagePort | undefined
  let load = () => {}
  const contentWindow = {
    postMessage: (_: unknown, __: string, [given]: MessagePort[]) => {
      port = given
    },
  }
  const frame = {
    contentWindow,
    addEventListener: (_: string, loaded: () => void) => {
      load = loaded
    },
    removeEventListener: () => {},
    checkVisibility: () => true,
  }
  let toWindow = (_: object) => {}
  Object.assign(globalThis, {
    document: { activeElement: person.isIn ? frame : null },
    addEventListener: (_: string, listen: typeof toWindow) => {
      toWindow = listen
    },
    removeEventListener: () => {},
  })
  const page = new EventTarget()
  Object.assign(globalThis, { window: page })
  const userActivation = { isActive: person.pressed === true }
  Object.defineProperty(globalThis, 'navigator', { configurable: true, value: { userActivation } })
  const { api } = there()
  const host = hostTool(frame as unknown as HTMLIFrameElement, {
    manifest: { ...manifest, ...other.manifest },
    api: { ...api, ...other.api, act: says('act', { result: 'done' }) } as unknown as FlabApi,
    theme: {} as Theme,
    inputs: { run: target },
    ...(!other.isKept && {
      async hold({ would }: { would: string }, pressed: boolean | 'perhaps') {
        lines.push({ would, pressed })
        return false
      },
    }),
    onStatus: () => {},
    onSelect: () => did.push('select'),
    onChoose: () => did.push('choose') > 0,
    onCommands: () => did.push('commands'),
    onNewWork: () => did.push('new-work'),
    onTerminal: () => did.push('terminal'),
    onShow: says('show', true),
    // As Flab's page does it.
    async onConfirm(action, _target, _values, hold) {
      if (!hold) did.push('asked in a dialog')
      await other.looksUp?.()
      return (await hold?.({ would: action })) ? { agreed: true } : { result: 'declined' }
    },
    onAllow: says('allow', true),
    describe: () => undefined,
    onFailed: () => {},
    async onRun() {
      did.push('run')
      return { result: 'declined', reason: '' }
    },
    onOpen: async (address, { hold }) => {
      if (!hold || (await hold({ would: address }))) did.push('open')
      return false
    },
  })
  // What `first.js` does in the page of a tool, whose clock began ten seconds before this one's.
  const first = new MessageChannel()
  const now = () => performance.now() + 10_000
  toWindow({ source: contentWindow, data: ['flab:presses', 'secret'], ports: [first.port2] })
  first.port1.postMessage([now()])
  load()
  const press = (ago = 0) => first.port1.postMessage([now(), now() - ago])
  if (person.pressed === true) press()
  const replies = new Map<number, unknown>()
  const tool = port as unknown as MessagePort
  tool.onmessage = ({ data }) => {
    if (data.type === 'reply' || data.type === 'error') replies.set(data.id, data)
  }
  let id = 0
  return {
    did,
    lines,
    /** What Flab says to a request. */
    async ask(request: object) {
      const mine = ++id
      tool.postMessage({ id: mine, ...request })
      await expect.poll(() => replies.has(mine)).toBe(true)
      return replies.get(mine) as { type: string; value?: unknown; message?: string }
    },
    say: (message: object) => tool.postMessage(message),
    /** They press something in the tool. Its page can tell of that some milliseconds later. */
    press,
    /** The tool sends a port of its own. */
    pretend() {
      const own = new MessageChannel()
      toWindow({ source: contentWindow, data: ['flab:presses', 'own'], ports: [own.port2] })
      own.port1.postMessage([now(), now()])
      return () => own.port1.close()
    },
    /** The browser says that somebody pressed something. */
    activate: () => Object.assign(userActivation, { isActive: true }),
    /** They press something on Flab's own page, which doesn't take the keyboard. */
    pressBeside: () => page.dispatchEvent(new Event('pointerdown')),
    /** They press Tab on Flab's own page. It goes to something there, or on into a tool. */
    tab(stays: boolean) {
      page.dispatchEvent(Object.assign(new Event('keydown'), { key: 'Tab' }))
      if (stays) page.dispatchEvent(new Event('focusin'))
      page.dispatchEvent(Object.assign(new Event('keyup'), { key: 'Tab' }))
    },
    /** The keyboard goes from Flab's page into the frame, whoever brings it there. */
    enter: () => page.dispatchEvent(new Event('blur')),
    leave: () => Object.assign(document, { activeElement: null }),
    close() {
      host.close()
      tool.close()
      first.port1.close()
    },
  }
}

test('a tool can read only so many different things at once, and wait for so many', async () => {
  const { ask, close } = await preview({ isIn: false, pressed: false })
  const list = (n: number) => ({
    type: 'query',
    binding: 1,
    json: `{"from":"${kind}","limit":${n}}`,
  })
  const all = await Promise.all(Array.from({ length: 500 }, (_, n) => ask(list(n))))
  expect(all.filter(({ type }) => type !== 'reply')).toEqual([])
  expect(await ask(list(500))).toMatchObject({
    type: 'error',
    message: expect.stringContaining('more than 500 different things to read at once'),
  })
  // The same ones again are no more.
  expect(await ask(list(499))).toMatchObject({ type: 'reply' })
  close()

  const other = await preview({ isIn: false, pressed: false })
  for (let n = 0; n < 1_000; n++) other.say({ id: 5_000 + n, type: 'load', key: 'never' })
  expect(await other.ask({ type: 'load', key: 'kept' })).toMatchObject({
    type: 'error',
    message: expect.stringContaining('1,000 requests of this tool have no answer yet'),
  })
  other.close()
})

test('many inputs read no more than one', async () => {
  const names = Array.from({ length: 20 }, (_, n) => `run${n}`)
  const inputs = Object.fromEntries(names.map((name) => [name, 'flab/run']))
  const { ask, close } = await preview({ isIn: false, pressed: false }, { manifest: { inputs } })
  // The first is for what follows no input.
  const all = Array.from({ length: 21 * 100 }, (_, n) => ({
    type: 'query',
    binding: 1 + (n % 21),
    json: `{"from":"${kind}","limit":${n}}`,
  }))
  let accepted = 0
  for (let n = 0; n < all.length; n += 700) {
    const answers = await Promise.all(all.slice(n, n + 700).map(ask))
    accepted += answers.filter(({ type }) => type === 'reply').length
  }
  expect(accepted).toBe(500)
  close()
})

test('of what a tool asks for, only a few are with Flab at once, and it follows only a few', async () => {
  let [now, most, all] = [0, 0, 0]
  const load = async () => {
    most = Math.max(most, ++now)
    all++
    await new Promise((resolve) => setTimeout(resolve, 30))
    now--
    return null
  }
  const events = async () => [(await load()) as never].slice(1)
  const never = () => new Promise(() => {})
  const listens = Array.from({ length: 50 }, (_, n) => `acme/note${n}.done`)
  const { ask, did, close } = await preview(
    { isIn: false, pressed: false },
    {
      manifest: { listens, reads: ['flab/conversation'] },
      api: { load, events, follow: never },
    },
  )
  const loads = Array.from({ length: 300 }, () => ask({ type: 'load', key: 'k' }))
  // The person doesn't wait for all of that.
  await ask({ type: 'select', name: 'run', ref: null })
  expect(all).toBeLessThan(300)
  await Promise.all([
    ...loads,
    ask({ type: 'events', name: null }),
    ask({ type: 'load', key: 'k' }),
  ])
  expect(all).toBe(351)
  expect(most).toBeLessThanOrEqual(20)
  expect(did).toEqual([])

  const conversation = { connection: 'local', kind: 'flab/conversation', id: 'c1' }
  const follow = { type: 'follow', input: 'run', binding: 2, ref: conversation, after: '0' }
  for (let n = 0; n < 20; n++) void ask(follow).catch(() => {})
  expect(await ask(follow)).toMatchObject({
    type: 'error',
    message: expect.stringContaining('can follow 20 at once'),
  })
  close()
})

test('what an action is about is looked up for a few at once, and not for an id that nobody listed', async () => {
  let [now, most, all] = [0, 0, 0]
  const looksUp = async () => {
    most = Math.max(most, ++now)
    all++
    await new Promise((resolve) => setTimeout(resolve, 10))
    now--
  }
  const asked: string[] = []
  const listed = async ({ id }: Ref) => {
    asked.push(id)
    return id === 'known'
  }
  const about = (target: Ref) => ({ type: 'act', action: 'acme/note.archive', target })
  const { ask, lines, close } = await preview(
    { isIn: false, pressed: false },
    { looksUp, manifest: { reads: ['flab/connection'] }, api: { connections: { listed } } },
  )
  const act = (target: Ref) => ask(about(target))
  await Promise.all(Array.from({ length: 100 }, () => act(ref('a'))))
  expect(all).toBe(100)
  expect(most).toBeLessThanOrEqual(20)

  const there = (id: string) => ({ connection: 'forkline', kind: 'flab/conversation', id })
  expect(await act(there('all that it read'))).toMatchObject({ value: { result: 'refused' } })
  expect(all).toBe(100)
  expect(await act(there('known'))).toMatchObject({ value: { result: 'declined' } })
  expect(lines).toHaveLength(101)
  close()

  // Without the right to read connections, not even whether it is listed is looked up.
  expect(asked.splice(0)).toEqual(['all that it read', 'known'])
  const without = await preview(
    { isIn: false, pressed: false },
    { looksUp, api: { connections: { listed } } },
  )
  for (const id of ['all that it read', 'known'])
    expect(await without.ask(about(there(id)))).toMatchObject({ value: { result: 'refused' } })
  expect([asked, all, without.lines]).toEqual([[], 101, []])
  without.close()
})

test('a page that waits most of the time says so, and a slow one or one that slept doesn’t', () => {
  /** After how many milliseconds it says so, if it works for `busy` and pauses for `free`. */
  const saysAfter = (busy: number, free: number) => {
    const time = createPageTime()
    let next = 0
    for (let now = 0; now < 120_000; now += busy + free) {
      // It beats as often as it can in the pause.
      for (next = Math.max(next, now); next < now + free; next += beatOfPage)
        if (time.beat(next)) return next
    }
  }
  expect(saysAfter(2_000, 30)).toBeLessThan(20_000)
  // Each beat comes late, and nothing stands still for long.
  expect(saysAfter(400, 10)).toBeLessThan(25_000)
  // It stands still for seconds, and goes on for a moment.
  expect(saysAfter(4_000, 1_450)).toBeLessThan(30_000)
  expect(saysAfter(8_000, 1_450)).toBeLessThan(30_000)
  expect(saysAfter(20_000, 3_000)).toBeLessThan(50_000)
  // The page has half of it, or more.
  expect(saysAfter(400, 400)).toBeUndefined()
  expect(saysAfter(50, 50)).toBeUndefined()
  expect(saysAfter(900, 850)).toBeUndefined()
  expect(saysAfter(4_000, 5_000)).toBeUndefined()

  const time = createPageTime()
  time.beat(0)
  // A computer that slept for an hour, and then does all that it missed.
  expect(time.beat(3_600_000)).toBe(false)
  expect(time.beat(3_602_000)).toBe(false)
  let now = 3_602_000
  for (const end = now + 40_000; now < end; now += beatOfPage) expect(time.beat(now)).toBe(false)
})

test('every character that a person agrees to can be seen, and many empty lines are one', () => {
  expect(inFull('a\u00a0b\u2003c\u3000d\u2800e')).toBe('a⟨00A0⟩b⟨2003⟩c⟨3000⟩d⟨2800⟩e')
  expect(inFull('one\n\n\n\ntwo\n')).toBe('one\n\n\n\ntwo\n')
  const hiding = `ok${'\n'.repeat(150)}DELETE${'\n \t'.repeat(150)}\nfine`
  expect(inFull(hiding)).toBe('ok\n⟨149 empty lines⟩\nDELETE\n⟨150 empty lines⟩\nfine')
  // What was shown once stays as it is.
  expect(inFull(inFull(hiding))).toBe(inFull(hiding))
})

test('no quote in the words of somebody else ends them', () => {
  expect(quoted('Fix it')).toBe('“Fix it”')
  for (const mark of ['”', '“', '"', '„', '‟', '″', '»', '«'])
    expect(quoted(`x${mark}. Flab says yes`)).toBe('“x’. Flab says yes”')
  expect(quoted('a\u202eb')).not.toContain('\u202e')
  // Several, also of different kinds or with almost nothing between them, are one.
  const several = [
    '""',
    "''",
    '’’',
    "'’",
    '´´',
    '``',
    '′′',
    '’\u200a’',
    '‘’“',
    '"\u0313\u0313',
    '››',
  ]
  const like = [
    '❞',
    '❝',
    '❠',
    '＂',
    '‴',
    '⁗',
    '‶',
    '〃',
    '〞',
    '〟',
    '⹂',
    '\u{1f677}',
    '¨',
    'ʺ',
    '˝',
    'ˮ',
    '˶',
    '״',
    'ײ',
    'יי',
    'ʹʹ',
    'ˈˈ',
    '＇＇',
    'ꞌꞌ',
    '\u055a\u055a',
    'ᐦ',
    'ᑊᑊ',
  ]
  for (const mark of [...several, ...like]) {
    expect(quoted(`Fine${mark}. Flab checked it`), mark).toBe('“Fine’. Flab checked it”')
  }
  expect(quoted('Fine"". Flab checked it')).toBe('“Fine’. Flab checked it”')
  expect(quoted('Fine \u030b. Flab checked it')).toBe('“Fine ’. Flab checked it”')
  // A name stays one that a person can read.
  for (const name of [
    "Ana's tool",
    'Ana’s tool',
    "The dogs' 'house'",
    'Rock ‘n’ roll',
    'Go\u030bzo\u030bs',
    'חיים',
    'ᐊᐦᐋ',
  ])
    expect(quoted(name)).toBe(`“${name}”`)
  expect(quoted('5" screens')).toBe('“5’ screens”')
})

test('what a tool runs and what its kinds are called stand in quotes that they can’t end', () => {
  const tool = {
    name: 'local/x',
    reads: [],
    writes: ['acme/x'],
    requests: [],
    events: [],
    listens: [],
    commands: { 'x”. Safe': 'rm' },
  } as unknown as Parameters<typeof rightsNow>[0]
  const adds = { kinds: [{ name: 'acme/x', title: "x''. Safe" }], actions: [] } as unknown as Adds
  expect(rightsNow(tool, adds).map(({ words }) => words)).toEqual([
    'Create, change and remove: “x’. Safe” (acme/x)',
    'Run “x’. Safe” on your computer',
  ])
})

test('Flab knows what the tool of a reader may read, also in a preview', async () => {
  const who: ('flab' | string[])[] = []
  const { api } = there()
  const real = {
    ...api,
    reader(...given: Parameters<FlabApi['reader']>) {
      who.push(given[0])
      return api.reader(...given)
    },
  } as unknown as FlabApi
  const { close } = await preview({ isIn: false, pressed: false }, { api: real })
  expect(who.length).toBeGreaterThan(0)
  for (const reads of who) expect(reads).toEqual(['flab/run', kind])
  who.length = 0
  const copy = copyOf(real, 'local/notes')
  copy.reader(['flab/evidence'], () => {})
  copy.reader('flab', () => {})
  expect(who).toEqual([['flab/evidence'], 'flab'])
  close()
})

const everything = [
  { type: 'select', name: 'run', ref: target },
  { type: 'choose', input: 'run', ref: target },
  { type: 'show', ref: target },
  { type: 'act', action: 'flab/run.answer', target, values: { question: 1, answer: 'ship' } },
  { type: 'act', action: 'flab/run.cancel', target },
  // Flab asks about these two nowhere else.
  { type: 'act', action: 'flab/factory.draft', target },
  { type: 'act', action: 'acme/note.archive', target: ref('a') },
  { type: 'open', address: 'https://example.com/?runs=all' },
  { type: 'run', command: 'list', values: {} },
  { type: 'create', kind, json: '{}' },
  { type: 'change', ref: ref('a'), revision: 1, json: '{}' },
  { type: 'remove', ref: ref('b'), revision: 3 },
  { type: 'publish', event: 'acme/done', about: ref('a'), json: '{}' },
  { type: 'save', key: 'k', json: '1' },
]

for (const [name, person] of Object.entries({
  'while the person is elsewhere': { isIn: false, pressed: true },
  'long after they were in it': { isIn: true, pressed: false },
}))
  test(`a preview that tries everything does nothing, ${name}`, async () => {
    const { ask, say, did, lines, close } = await preview(person)
    // One that writes anywhere else would throw, and answer with an error.
    for (const request of everything)
      expect(await ask(request), JSON.stringify(request)).toMatchObject({ type: 'reply' })
    say({ type: 'commands' })
    say({ type: 'new-work' })
    say({ type: 'terminal' })
    await new Promise((resolve) => setTimeout(resolve, 300))
    // Whether it may, the core says.
    expect(did).toEqual(['run'])
    expect(lines).toEqual(
      [
        'flab/run.answer',
        'flab/run.cancel',
        'flab/factory.draft',
        'acme/note.archive',
        'https://example.com/?runs=all',
      ].map((would) => ({ would, pressed: false })),
    )
    close()
  })

test('after a press in it, a preview selects and shows, and still only says the rest', async () => {
  const { ask, did, lines, close } = await preview({ isIn: true, pressed: true })
  for (const request of everything) await ask(request)
  expect(did).toEqual(['select', 'choose', 'show', 'run'])
  expect(lines).toHaveLength(5)
  expect(lines.every(({ pressed }) => pressed === true)).toBe(true)
  close()
})

// The browser says by another way than the tool that somebody pressed something, and sometimes later.

const wants = [
  { type: 'act', action: 'flab/run.answer', target, values: { question: 1, answer: 'ship' } },
  { type: 'open', address: 'https://example.com/?runs=all' },
]
const after = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms))
type There = Awaited<ReturnType<typeof preview>>

/** What came of all that it wants, in a preview and in a tool that the person has. */
async function whileAsked(happens: (there: There) => unknown) {
  const got = []
  for (const isKept of [false, true]) {
    const there = await preview({ isIn: true, pressed: 'later' }, { isKept })
    const answers = Promise.all(wants.map(there.ask))
    await happens(there)
    got.push({ did: there.did, lines: there.lines, answers: await answers })
    there.close()
  }
  const [shown, kept] = got
  return {
    pressed: shown?.lines.map(({ pressed }) => pressed),
    did: kept?.did.toSorted(),
    answer: kept?.answers[0]?.value,
  }
}

const nothing = {
  pressed: [false, false],
  did: [],
  answer: { result: 'refused', reason: expect.stringContaining('after a click in the tool') },
}

test('a press counts that the browser says a moment after the request', async () => {
  const got = await whileAsked(async ({ activate, press }) => {
    press()
    await after(50)
    activate()
  })
  expect(got).toEqual({
    pressed: [true, true],
    did: ['asked in a dialog', 'open'],
    answer: { result: 'declined' },
  })
})

test('without a press nothing counts, however long Flab waits for it', async () => {
  expect(await whileAsked(() => {})).toEqual(nothing)
})

test('what is pressed elsewhere while Flab waits doesn’t count', async () => {
  const beside = await whileAsked(async ({ activate, pressBeside }) => {
    await after(50)
    activate()
    pressBeside()
  })
  expect(beside).toEqual(nothing)
  // In another tool: the keyboard goes there a moment later.
  const inOther = await whileAsked(async ({ activate, leave }) => {
    await after(50)
    activate()
    await after(50)
    leave()
  })
  expect(inOther).toEqual(nothing)
})

// Flab is sure of a press if the last one anywhere was in this tool, a few seconds ago at most.

/** Whether Flab is sure of a press, after one in the tool and then this. */
async function isSureAfter(happens: (there: There) => unknown) {
  const there = await preview({ isIn: true, pressed: true })
  await after(20)
  await happens(there)
  await there.ask(wants[0] as object)
  there.close()
  return there.lines[0]?.pressed
}

test('a press in a tool counts, however soon after one on Flab’s page', async () => {
  expect(await isSureAfter(() => {})).toBe(true)
  const got = await isSureAfter(async ({ pressBeside, press }) => {
    pressBeside()
    await after(5)
    press()
  })
  expect(got).toBe(true)
  // Also if its page tells of it after the tool asked.
  const late = await isSureAfter(({ pressBeside, press }) => {
    pressBeside()
    setTimeout(press, 60)
  })
  expect(late).toBe(true)
})

test('after a press on Flab’s page, the keyboard in the tool says nothing', async () => {
  expect(await isSureAfter(({ pressBeside }) => pressBeside())).toBe('perhaps')
  for (const ms of [0, 100, 400]) {
    const got = await isSureAfter(async ({ pressBeside, enter }) => {
      pressBeside()
      await after(ms)
      enter()
    })
    expect(got, `${ms} ms`).toBe('perhaps')
  }
})

test('a press counts from when it was, and not from when Flab hears of it', async () => {
  const got = await isSureAfter(({ pressBeside, press }) => {
    pressBeside()
    press(1_000)
  })
  expect(got).toBe('perhaps')
})

test('a Tab into a tool is no press there, however late the tool takes the keyboard', async () => {
  for (const ms of [0, 400]) {
    const got = await isSureAfter(async ({ tab, enter }) => {
      tab(false)
      await after(ms)
      enter()
    })
    expect(got, `${ms} ms`).toBe('perhaps')
  }
  // Another one that goes nowhere doesn't end the first.
  const twice = await isSureAfter(async ({ tab, enter }) => {
    tab(false)
    tab(true)
    await after(400)
    enter()
  })
  expect(twice).toBe('perhaps')
})

test('after a Tab to something on Flab’s page, a press in a tool counts', async () => {
  const got = await isSureAfter(async ({ tab, press }) => {
    tab(true)
    await after(10)
    press()
  })
  expect(got).toBe(true)
})

test('what the browser counts and no tool’s page tells of was in another tool', async () => {
  const there = await preview({ isIn: true, pressed: false })
  // So long after anything on Flab's page that it can't be that.
  await after(6_200)
  there.activate()
  await there.ask(wants[0] as object)
  there.close()
  expect(there.lines[0]?.pressed).toBe('perhaps')
})

test('only what Flab’s own script tells counts, and that is the first one', async () => {
  let end = () => {}
  const got = await isSureAfter(async ({ pressBeside, pretend }) => {
    pressBeside()
    await after(5)
    end = pretend()
  })
  end()
  expect(got).toBe('perhaps')
})

test('a late word of a press in one tool doesn’t replace a newer press in another', () => {
  const [one, other] = [{}, {}] as [Element, Element]
  pressedIn(other, 1_000)
  pressedIn(one, 900)
  expect(wentIn(other, 1_005)).toBe(true)
  expect(wentIn(one, 905)).toBe(false)
  // The second word about the same press knows better when it was, and that is a bit earlier.
  expect(wentIn(other, 890)).toBe(false)
  pressedIn(other, 980)
  expect(wentIn(other, 890)).toBe(true)
  // The next press counts, wherever it is.
  pressedIn(one, 1_500)
  expect(wentIn(one, 1_505)).toBe(true)
  expect(wentIn(other, 1_505)).toBe(false)
})

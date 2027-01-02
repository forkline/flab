/** What Flab says about a question of an engine, before anybody can allow it. */
import { expect, test } from '@playwright/test'
import { askedOf, patchOf } from '../shell/src/talk/asks.ts'
import { formOf, valuesOf } from '../shell/src/talk/form.ts'
import {
  doesIn,
  firstModeOf,
  lastModeOf,
  ownModeOf,
  sendsIn,
  shownOf,
  wordsOf,
} from '../shell/src/talk/mode.ts'
import { signInOf, versionOf } from '../shell/src/talk/says.ts'
import type { EngineAbout, EngineCheck } from '../shell/src/talk/source.ts'
import { helpFor, nearWords } from '../shell/src/talk/words.ts'
import { exactly } from '../shell/src/visibly.ts'
import { plain } from '../tool/src/blocks/log.ts'
import { parseDiff } from '../tool/src/blocks/parse-diff.ts'
import { sayOperation } from '../tool/src/operations.ts'

test('every character that counts can be seen', () => {
  expect(exactly('rm\u00a0-rf\u200b x\u202e')).toBe('rm⟨00A0⟩-rf⟨200B⟩ x⟨202E⟩')
  expect(exactly('one\n\ttwo ä 你好')).toBe('one\n\ttwo ä 你好')
  // They are none of those, and draw nothing all the same, or whatever a font likes.
  for (const code of [0x2800, 0x13441, 0x13442, 0x16fe4, 0x1d159, 0xe000, 0xf0000, 0xfffe])
    expect(exactly(`a${String.fromCodePoint(code)}b`)).toBe(
      `a⟨${code.toString(16).toUpperCase().padStart(4, '0')}⟩b`,
    )
})

test('a command is shown with its folder, and with all else that the engine sends', () => {
  const ask = (rawInput: object, more = {}) =>
    askedOf(
      { toolCall: { kind: 'execute', title: 'Tests', rawInput, ...more } },
      'command',
      '/copy',
    )
  const { does, parts, says, always } = ask({ command: 'make', timeout: 5, description: 'Tests' })
  expect(does).toBe('run this command')
  expect(parts).toEqual([
    { label: 'Command', text: 'make' },
    { label: 'In the folder', text: '/copy' },
    { label: 'With', text: '{\n  "timeout": 5\n}' },
  ])
  expect(says).toEqual(['Tests'])
  // From a runner that didn't say yet what the yes is for.
  expect(always).toEqual({ button: 'Allow here', means: 'Exactly this command' })
  const other = ask({ command: 'make', cwd: '/', workdir: '/etc' }, { locations: [{ path: '/x' }] })
  expect(other.parts.map(({ text }) => text)).toEqual([
    'make',
    '/',
    '/x',
    '{\n  "workdir": "/etc"\n}',
  ])
})

test('what a lasting yes is for is said in the words of Flab, with nothing hidden in them', () => {
  const lasting = (short: string, rule: string) =>
    askedOf({ toolCall: { kind: 'execute', rawInput: { command: 'x' } } }, 'commands', '/', {
      short,
      rule,
    }).always
  expect(lasting('cargo test', 'Every command that begins with “cargo test”')).toEqual({
    button: 'Allow cargo test here',
    means: 'Every command that begins with “cargo test”',
  })
  // Part of both can be the name of a server or a file.
  const bad = lasting(`a\u202e${'b'.repeat(80)}`, 'Only \u200bthis')
  expect(bad?.button).toBe(`Allow a⟨202E⟩${'b'.repeat(32)}… here`)
  expect(bad?.means).toBe('Only ⟨200B⟩this')
})

test('a change shows its texts once, and never leaves out one that is different', () => {
  const ask = (rawInput: object) =>
    askedOf(
      {
        toolCall: {
          kind: 'edit',
          locations: [{ path: 'a.ts' }],
          content: [{ type: 'diff', path: 'a.ts', oldText: 'one\ntwo\n', newText: 'one\n2\n' }],
          rawInput,
        },
      },
      'change',
    )
  const same = ask({ filePath: 'a.ts', oldString: 'two', newString: '2' })
  expect(same.does).toBe('change this file')
  expect(same.parts).toEqual([{ label: 'File', text: 'a.ts' }])
  expect(same.changes[0]?.patch).toContain('-two\n+2')
  const different = ask({ filePath: 'b.ts', newString: 'rm -rf' })
  expect(different.parts[1]?.text).toContain('b.ts')
  expect(different.parts[1]?.text).toContain('rm -rf')
})

test('what an engine doesn’t say is said too', () => {
  for (const request of [null, {}, { toolCall: 3 }, { toolCall: { title: 'Trust me' } }]) {
    const { does, parts } = askedOf(request, undefined)
    expect(does).toBe('do this')
    expect(parts[0]?.label).toContain('The engine doesn’t say what')
  }
})

test('two texts become the lines that differ', () => {
  const lines = (...all: string[]) => `${all.join('\n')}\n`
  const before = lines('1', '2', '3', '4', '5', '6', '7', '8', '9')
  const patch = patchOf('/a/b', before, lines('1', '2', '3', '4', 'five', '6', '7', '8', '9'))
  expect(patch.split('\n')).toEqual([
    'diff --git a/a/b b/a/b',
    '@@ -4,3 +4,3 @@',
    ' 4',
    '-5',
    '+five',
    ' 6',
  ])
  expect(patchOf('x', null, 'new')).toContain('@@ -0,0 +1,1 @@\n+new\n\\ No line break at the end')
  // A line that looks like the start of another file stays a line.
  const { files } = parseDiff(patchOf('x', '', 'diff --git a/y b/y\n'))
  expect(files.map(({ path }) => path)).toEqual(['x'])
})

test('a form knows its fields, and says what is missing or wrong', () => {
  const { message, fields } = formOf({
    message: 'Which?',
    requestedSchema: {
      required: ['name', 'many'],
      properties: {
        name: { type: 'string', minLength: 3 },
        count: { type: 'integer', maximum: 4, default: 2 },
        yes: { type: 'boolean' },
        many: { type: 'array', items: { anyOf: [{ const: 'a', title: 'First' }] } },
        odd: 'nothing',
      },
    },
  })
  expect(message).toBe('Which?')
  expect(fields.map(({ type }) => type)).toEqual(['text', 'integer', 'yes-no', 'several', 'text'])
  expect(fields.map(({ limits }) => limits)).toEqual([
    'At least 3 characters',
    'At most 4',
    undefined,
    undefined,
    undefined,
  ])
  expect(valuesOf(fields, {})).toEqual({ missing: 'name', name: 'name' })
  expect(valuesOf(fields, { name: 'abc', count: '2.5' })).toEqual({ wrong: 'count', name: 'count' })
  expect(valuesOf(fields, { name: 'abc', many: ['a'] })).toEqual({
    values: { name: 'abc', count: 2, yes: false, many: ['a'] },
  })
  expect(formOf('nothing')).toEqual({ message: '', fields: [] })
})

test('the output of a program has no colours, and hides nothing', () => {
  expect(plain('\u001b[31mred\u001b[0m a\u202eb')).toBe('red a⟨202E⟩b')
})

const cardOf = (more: object) =>
  askedOf({ toolCall: { kind: 'edit', title: 'Edit', ...more } }, 'change')

test('input that is no object is shown too', () => {
  for (const [rawInput, text] of [
    ['rm -r /', 'rm -r /'],
    [['rm', '-r'], '[\n  "rm",\n  "-r"\n]'],
    [7, '7'],
    [false, 'false'],
  ])
    expect(cardOf({ rawInput }).parts).toContainEqual({ label: 'With', text })
})

test('only what is drawn counts as shown, and all else is shown as it is', () => {
  const locations = [{ path: '/a' }]
  const nameless = cardOf({
    locations,
    rawInput: { content: 'new' },
    content: [{ type: 'diff', newText: 'new' }],
  })
  expect(nameless.changes).toEqual([])
  expect(nameless.parts).toContainEqual({ label: 'With', text: '{\n  "content": "new"\n}' })
  expect(nameless.parts.map(({ label }) => label)).toContain('The engine also sends')

  // A line that doesn’t change and is far from what does is not on the card.
  const lines = Array.from({ length: 30 }, (_, at) => `line ${at}`)
  const after = lines.with(20, 'other').join('\n')
  const far = cardOf({
    rawInput: { oldString: 'line 1\nline 2', newString: 'other' },
    content: [{ type: 'diff', path: '/a', oldText: lines.join('\n'), newText: after }],
  })
  expect(far.parts.find(({ label }) => label === 'With')?.text).toContain('oldString')
  expect(far.parts.find(({ label }) => label === 'With')?.text).not.toContain('newString')
  const same = cardOf({
    rawInput: { content: after },
    content: [{ type: 'diff', path: '/a', oldText: after, newText: after }],
  })
  expect(same.parts.find(({ label }) => label === 'With')?.text).toContain('line 29')

  const words = cardOf({
    content: [
      { type: 'content', content: { type: 'text', text: 'And then\u202e all of it' } },
      { type: 'content', content: { type: 'resource_link', uri: 'file:///b', name: 'b' } },
      { type: 'content', content: { type: 'resource', resource: { uri: 'c', text: 'C' } } },
      'loose',
    ],
  })
  const all = words.parts.map(({ text }) => text).join('\n')
  for (const one of ['And then⟨202E⟩ all of it', 'file:///b', '"C"', 'loose'])
    expect(all).toContain(one)
  expect(words.hidden).toBeUndefined()
})

test('what can’t be shown is said to be hidden', () => {
  for (const content of [
    { type: 'image', mimeType: 'image/png', data: 'AAAA' },
    { type: 'audio', mimeType: 'audio/wav', data: 'AAAA' },
    { type: 'resource', resource: { uri: 'c', blob: 'AAAA' } },
  ])
    expect(cardOf({ content: [{ type: 'content', content }] }).hidden).toBe(true)
})

test('the lasting answer says in a few words what it covers', () => {
  const request = { toolCall: { kind: 'execute', rawInput: { command: 'cargo test -p a' } } }
  const allows = { short: 'cargo test', rule: 'Commands that begin with cargo test' }
  expect(askedOf(request, 'commands', undefined, allows).always).toEqual({
    button: 'Allow cargo test here',
    means: allows.rule,
  })
  // Only the command that stands there needs no sentence above the answers.
  const exact = { short: 'this command', rule: 'Exactly this command' }
  expect(askedOf(request, 'command', undefined, exact).always).toEqual({
    button: 'Allow this command here',
    means: exact.rule,
    isPlain: true,
  })
  const long = { short: 'x'.repeat(200), rule: 'All of it' }
  expect(askedOf(request, 'command', undefined, long).always?.button.length).toBeLessThan(60)
})

test('a step that is an operation of Flab says what it did, and never its name', () => {
  const step = { type: 'tool', n: 1, at: '', agent: 'main', title: 'mcp__flab__x' } as const
  const says = (
    operation: string,
    about?: string,
    state: 'completed' | 'in_progress' = 'completed',
  ) => {
    const tools = [{ name: 'cost-by-run', title: 'What my runs cost', revision: 1, at: '' }]
    const { verb, title } =
      sayOperation({ ...step, operation, state, ...(about && { about }) }, tools) ?? {}
    return [verb, title].filter(Boolean).join(' ')
  }
  expect(says('show_tool', 'cost-by-run')).toBe('Showed What my runs cost')
  expect(says('show_tool', 'by-week', 'in_progress')).toBe('Shows by week')
  expect(says('tool_guide')).toBe('Read how a tool is made')
  expect(says('show_workspace')).toBe('Changed the workspace')
  expect(says('look_at_page')).toBe('Looked at the page')
  expect(says('look_at_page', '/new-cart_2', 'in_progress')).toBe('Looks at /new-cart_2')
  expect(says('from_a_newer_flab')).toBe('Used Flab: from a newer flab')
  expect(sayOperation({ ...step, state: 'completed' })).toBeUndefined()
})

test('the mode of an engine’s settings is the one of the place, or says that it is of another', () => {
  const begins = (mode: string, asks?: string) => ({ mode: { mode, ...(asks && { asks }) } })
  const here = begins('ask', 'changes')
  const folder = begins('free', 'never')
  const engine = { title: 'One', looks_in_repository: false }
  const about = { ...engine, begins: { last: begins('edits', 'files') } }
  const where = {
    repositories: ['shop'],
    repository: 'shop',
    folder: '/shop',
    changed: [],
    included: [],
    in_folder: [],
    begins: { one: { copy: here, folder } },
  }
  expect(ownModeOf('one', about, 'copy', where)).toEqual({ begins: here, isHere: true })
  expect(ownModeOf('one', about, 'folder', where)).toEqual({ begins: folder, isHere: true })
  expect(ownModeOf('one', about, 'empty', where)).toEqual({
    begins: about.begins.last,
    isHere: false,
  })
  // Of another engine, and what an older Flab knew.
  expect(
    ownModeOf('two', { ...engine, modes: [{ mode: 'ask' }] }, 'copy', where).begins,
  ).toBeUndefined()

  const words = (known: Partial<EngineAbout>) =>
    wordsOf(shownOf(ownModeOf('two', { ...engine, ...known }, 'copy', undefined)))
  expect(words({})).toBe('Mode not known yet')
  expect(words({ last_mode: { mode: 'free', asks: 'never' } })).toBe('Mode not known yet')
  expect(words({ begins: { last: {} } })).toBe('No modes')
  expect(words({ begins: { last: begins('free', 'never') } })).toBe('Full access')
  expect(words({ begins: { last: begins('edits', 'files') } })).toBe('Changes files without asking')
  // What the page doesn't know says nothing about asking.
  expect(words({ begins: { last: begins('new', 'sometimes') } })).toBe(
    'Unknown how much it asks (its mode “new”)',
  )
  expect(words({ begins: { last: begins('silent') } })).toBe(
    'Unknown how much it asks (its mode “silent”)',
  )
})

test('a conversation of the person begins with what they chose last, their settings, or full access', () => {
  const ask = { mode: 'ask', asks: 'changes' }
  const edits = { mode: 'edits', asks: 'files' }
  const free = { mode: 'free', asks: 'never' }
  const engine = { title: 'One', looks_in_repository: false }
  const first = (about: Partial<EngineAbout> | undefined) => {
    const { begins, from } = firstModeOf(
      'one',
      about && { ...engine, ...about },
      'empty',
      undefined,
    )
    return [begins && (begins.mode?.mode ?? 'none'), from]
  }
  const all = { mode: ask, modes: [ask, edits, free] }
  // The runner said what it is for the person: here their own settings name one.
  const settings = { ...all, for_person: { mode: edits, modes: [ask, edits, free] } }
  expect(first(undefined)).toEqual([undefined, 'usual'])
  expect(first({})).toEqual([undefined, 'usual'])
  expect(first({ at_first: { mode: free, modes: [ask, free] } })).toEqual(['free', 'usual'])
  expect(first({ begins: { last: settings } })).toEqual(['edits', 'usual'])
  expect(first({ begins: { last: all } })).toEqual(['free', 'usual'])
  // Only heard in another place, whose settings can be others: how it began here, or full access.
  const elsewhere = { ...all, for_person: { mode: edits, modes: [ask, edits] } }
  expect(first({ begins: { last: elsewhere, empty: all } })).toEqual(['ask', 'usual'])
  const freely = { ...all, for_person: { mode: free, modes: [ask, edits, free] } }
  expect(first({ begins: { last: freely, empty: all } })).toEqual(['free', 'usual'])
  expect(first({ begins: { last: { mode: ask, modes: [ask, edits] } } })).toEqual(['ask', 'usual'])
  expect(first({ begins: { last: {} } })).toEqual(['none', 'usual'])

  expect(first({ begins: { last: settings }, chosen_mode: 'ask' })).toEqual(['ask', 'last'])
  expect(first({ begins: { last: settings }, chosen_mode: 'free' })).toEqual(['free', 'last'])
  expect(first({ at_first: { mode: free, modes: [ask, free] }, chosen_mode: 'ask' })).toEqual([
    'ask',
    'last',
  ])
  // Not offered any more, such as since settings switched full access off: the engine’s own.
  expect(first({ begins: { last: settings }, chosen_mode: 'gone' })).toEqual(['ask', 'usual'])
  // Nobody knows what they chose, so it isn’t full access.
  expect(first({ begins: { last: all }, choice_lost: true })).toEqual(['ask', undefined])
})

test('the name of a mode never passes for what Flab says of it', () => {
  const said = 'Unknown how much it asks (its mode '
  for (const name of [
    'Asks before changes',
    'ASKS before CHANGES',
    'x”) Asks before changes (“y',
  ]) {
    const words = lastModeOf({ mode: 'odd', name }) ?? ''
    expect(words.startsWith(`${said}“`)).toBe(true)
    expect(words.match(/[“”]/g)).toHaveLength(2)
    expect(sendsIn({ mode: 'odd', name }, 1)).toMatch(
      /^Send it in “[^“”]+” \(unknown how much it asks\)$/,
    )
  }
  // What can't be seen can be seen here.
  expect(lastModeOf({ mode: 'odd', name: 'Asks\u200b' })).not.toContain('\u200b')
  expect(lastModeOf({ mode: 'odd', name: 'Asks before changes', asks: 'never' })).toBe('Never asks')
})

test('what helps with a mode never names a list that isn’t there', () => {
  const refused = "the engine doesn't take the mode “Plan” (it has none)"
  expect(helpFor(refused, true, false)).toContain('Choose a mode beside the model')
  expect(helpFor(refused, false, false)).toBe('Take it back, and begin a new conversation with it.')
  const other = "the engine began in the mode “Plan”, and the field couldn't say it"
  expect(helpFor(other, true, false)).toContain('choose another one beside the model')
  expect(helpFor(other, false, false)).toBe('The button says in which mode it goes.')
})

test('a mode that plans or refuses says so by what the engine says of it, and not by its name', () => {
  const plan = { mode: 'one', name: 'Plan', asks: 'plan' }
  const refuses = { mode: 'two', name: 'Don’t ask, refuse', asks: 'refuses' }
  expect(lastModeOf(plan)).toBe('Plans, asks before changes')
  expect(doesIn(plan)).toBe(
    'Looks around and writes a plan, and asks you before it changes something',
  )
  expect(lastModeOf(refuses)).toBe('Refuses what you didn’t allow')
  expect(doesIn(refuses)).toBe('Refuses what it would have to ask you')
  // One of a repository or of another engine with these names, which says nothing of it.
  for (const mode of ['plan', 'dontAsk']) {
    expect(lastModeOf({ mode, name: 'Plan' })).toBe('Unknown how much it asks (its mode “Plan”)')
    expect(doesIn({ mode, name: 'Plan' })).toBe('Unknown how much it asks')
  }
})

test('the button names the mode in which it sends what waits, and how much it asks', () => {
  const free = { mode: 'free', name: 'Full access', asks: 'never' }
  expect(sendsIn(free, 1)).toBe('Send it in “Full access”')
  expect(sendsIn({ ...free, name: 'Asks nothing' }, 2)).toBe(
    'Send both in “Asks nothing” (full access)',
  )
  expect(sendsIn({ ...free, name: 'Asks before changes' }, 3)).toBe(
    'Send all 3 in “Asks before changes” (full access)',
  )
  // Without a word on asking, a name that reads like this one says nothing.
  expect(sendsIn({ mode: 'odd', name: 'Unknown how much it asks' }, 1)).toBe(
    'Send it in “Unknown how much it asks” (unknown how much it asks)',
  )
  expect(sendsIn({ mode: 'x'.repeat(31), asks: 'files' }, 1)).toBe(
    `Send it in “${'x'.repeat(29)}…” (changes files without asking)`,
  )
})

const check: EngineCheck = {
  name: 'Engine',
  sign_in_with: 'engine',
  version: '2.0',
  tried: { state: 'tried', versions: ['2.0'] },
  signed_in: true,
}

test('how well the version of an engine was tried is said in each case', () => {
  const said = (state: string, versions = ['1.0', '1.1']) =>
    versionOf({ ...check, tried: { state, versions } })
  expect(said('tried')).toBe('Version 2.0, which Flab was tried with.')
  expect(said('other')).toBe('Version 2.0. Flab was tried with 1.0 and 1.1, and not with this one.')
  expect(said('other', [])).toBe(
    'Version 2.0. Flab was tried with another one, and not with this one.',
  )
  const unknown = 'Version 2.0. Whether Flab was tried with it isn’t known.'
  expect(said('unknown')).toBe(unknown)
  // One that a newer Flab says.
  expect(said('partly')).toBe(unknown)
  expect(versionOf({ ...check, version: null })).toBe(
    'Its version isn’t known, and so neither is whether Flab was tried with it.',
  )
  // Both are texts of a program.
  const odd = { ...check, version: '2\u202e', tried: { state: 'other', versions: ['1\u202e'] } }
  expect(versionOf(odd)).toBe(
    'Version 2⟨202E⟩. Flab was tried with 1⟨202E⟩, and not with this one.',
  )
})

test('a sign-in that Flab kept is said with its time, and one of now without', () => {
  const said = (signed_in: boolean | null, signed_in_at?: string) =>
    signInOf({ ...check, signed_in, ...(signed_in_at && { signed_in_at }) })
  expect(said(true)).toBe('Somebody is signed in.')
  expect(said(false)).toBe('Nobody is signed in.')
  // Where the browser is, so only the form of the time is held.
  expect(said(true, '2026-12-31T12:40:57.972423894Z')).toMatch(
    /^When Flab checked on \w{3},? 31 Dec 2026, \d\d:\d\d, somebody was signed in\.$/,
  )
  expect(said(false, '2026-12-31T12:40:00Z')).toMatch(
    /^When Flab checked on .*, nobody was signed in\.$/,
  )
  expect(said(true, 'soon')).toBe('When Flab last checked, somebody was signed in.')
  // Never as a no.
  expect(said(null)).toBe('Whether somebody is signed in isn’t known.')
})

test('a line of what was found keeps only the end of what is before the words', () => {
  const near = (before: string, letters = 24) =>
    nearWords([{ text: before }, { text: 'receipts', found: true }, { text: ' of\n May' }], letters)
  const rest = [
    { text: 'receipts', found: true },
    { text: ' of May', found: false },
  ]
  const first = (before: string, letters: number) => near(before, letters)[0]?.text
  expect(near('Only the ')).toEqual([{ text: 'Only the ', found: false }, ...rest])
  const long = 'It looked at all of them in January, so the '
  expect(near(long)).toEqual([{ text: '…in January, so the ', found: false }, ...rest])
  expect(first(long, 12)).toBe('…so the ')
  expect(first(long, 0)).toBe('…')
  // Not even there can a letter that turns text around do so.
  expect(near('a\u202eb ')[0]?.text).toBe('a⟨202E⟩b ')
})

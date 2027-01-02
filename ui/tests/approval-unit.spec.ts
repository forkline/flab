/** What the card of an approval says, with what the runner wrote down about its files. */

import type { Shows } from '@forkline/flab-tool'
import { expect, test } from '@playwright/test'
import { askedOf, patchOf } from '../shell/src/talk/asks.ts'
import { hunksOf } from '../tool/src/blocks/patch.ts'

const path = '/home/me/shop/src/receipt.ts'
const lines = Array.from({ length: 60 }, (_, at) => `line ${at + 1}`)
const file = `${lines.join('\n')}\n`
const inFile = {
  files: [{ path, short: 'src/receipt.ts' }],
  said: ['cwd', 'file_path', 'replace_all'],
}

/** As the adapter for Claude Code sends an `Edit`. */
const edit = (before: string, after: string, input: object, shows?: Shows, meta?: object) =>
  askedOf(
    {
      toolCall: {
        name: 'Edit',
        kind: 'edit',
        title: `Edit ${path}`,
        locations: [{ path }],
        rawInput: { file_path: path, ...input, cwd: '/home/me/shop' },
        content: [
          { type: 'diff', path, oldText: before, newText: after, ...(meta && { _meta: meta }) },
        ],
      },
    },
    'changes',
    undefined,
    undefined,
    shows,
  )
const whole = { 'flab/part': false }

test('one line in the middle of a file has its real number, and its path stands there once', () => {
  const input = { old_string: 'line 41', new_string: 'line 41, rounded', replace_all: false }
  const after = file.replace('line 41', 'line 41, rounded')
  const asked = edit(file, after, input, inFile, whole)
  expect(asked.does).toBe('change this file')
  expect(asked.parts).toEqual([{ label: 'File', text: 'src/receipt.ts' }])
  expect(asked.says).toEqual([])
  expect(asked.notes).toBeUndefined()
  expect(asked.changes[0]?.patch).toContain('@@ -38,7 +38,7 @@')
  expect(asked.changes[0]?.patch).not.toContain('No line break')
  expect(asked.changes[0]?.isPart).toBeUndefined()
})

test('every place that changes is there with its own number, and it is said in words', () => {
  const input = { old_string: 'line 1', new_string: 'row 1', replace_all: true }
  const notes = ['Every place in the file with this text changes, and not only one.']
  const asked = edit(file, file.replaceAll('line 1', 'row 1'), input, { ...inFile, notes }, whole)
  expect(asked.notes).toEqual(notes)
  expect(asked.changes[0]?.patch.match(/^@@.*$/gm)).toEqual([
    '@@ -1,4 +1,4 @@',
    '@@ -7,16 +7,16 @@',
  ])
  expect(JSON.stringify(asked)).not.toContain('replace_all')
})

test('a part of a file has no number that could be taken for one, and nothing about its end', () => {
  const input = { old_string: 'line 41', new_string: 'line 42' }
  for (const [meta, shows] of [
    [{ 'flab/part': true }, inFile],
    // A record from before, whose adapter didn’t say it.
    [undefined, undefined],
  ] as const) {
    const [change] = edit('line 41', 'line 42', input, shows, meta).changes
    expect(change?.isPart).toBe(true)
    expect(change?.patch).toContain('-line 41\n+line 42')
    expect(change?.patch).not.toContain('No line break')
  }
  // The whole file is what the tool was given, and the adapter says so.
  const [change] = edit('line 41', 'line 42', input, inFile, whole).changes
  expect(change?.isPart).toBeUndefined()
  expect(change?.patch).toContain('No line break at the end')
})

test('a missing line break at the end is said only where the line is that has none', () => {
  const missing = '\\ No line break at the end'
  expect(patchOf('a', 'one\ntwo\n', 'one\n2\n')).not.toContain(missing)
  expect(patchOf('a', 'one\ntwo', 'one\n2').split(missing).length - 1).toBe(2)
  expect(patchOf('a', 'one\ntwo', 'one\ntwo\n')).toContain(`-two\n${missing}\n+two`)
  // The end is far away from the change, and not on the card.
  const open = lines.join('\n')
  expect(patchOf('a', open, open.replace('line 2\n', '2\n'))).not.toContain(missing)
  expect(patchOf('a', null, 'new\n')).not.toContain(missing)
  expect(patchOf('a', null, 'new')).toContain(missing)
})

test('a file that is outside or behind a link keeps its whole path, and it is said', () => {
  const ask = (shows: Shows) => edit(file, `${file}x\n`, {}, shows, whole).parts[0]
  const outside = 'It is outside of the folder of this conversation.'
  expect(ask({ files: [{ path, outside: true }] })).toEqual({
    label: 'File',
    text: path,
    notes: [outside],
  })
  expect(ask({ files: [{ path, outside: true, leads_to: '/etc/hosts' }] })).toEqual({
    label: 'File',
    text: path,
    notes: [outside, 'It leads to /etc/hosts'],
  })
  expect(ask({ files: [{ path, unsure: true }] })?.notes).toEqual([
    'Flab can’t tell where this leads.',
  ])
  // Nothing was written down about this one, so nothing is shortened.
  expect(ask({ files: [{ path: '/other', short: 'other' }] })?.text).toBe(path)
})

test('what Flab doesn’t know is in sight', () => {
  const change = [file, file.replace('line 41', 'x')] as const
  const input = { old_string: 'line 41', new_string: 'x' }
  for (const beside of [
    { preserve: true },
    { encoding: { name: 'a' } },
    { args: ['--force'] },
    { env: { PATH: '/x' } },
    { edits: [{ old_string: 'a', new_string: 'b' }] },
    { other_file: '/etc/hosts' },
    // One that is known, in a form that isn't.
    { file_paths: [path] },
    { content: ['x'] },
    { description: { run: 'rm' } },
    // An engine that Flab doesn't know can act on it.
    { description: 'Round it' },
  ]) {
    const { parts } = edit(...change, { ...input, ...beside }, inFile, whole)
    expect(parts).toHaveLength(2)
    expect(parts[1]?.label).toBe('With')
    expect(JSON.parse(parts[1]?.text ?? '')).toEqual(beside)
  }
  // Also without a change to look at, and with a record from before.
  const worded = { ...input, description: 'Round it', odd: 1 }
  const call = { kind: 'edit', locations: [{ path }] }
  const bare = { file_path: path, description: 'Round it' }
  const parts = [
    ...askedOf({ toolCall: { ...call, rawInput: bare } }, undefined, '/', undefined, inFile).parts,
    ...edit(...change, worded).parts,
  ]
  const others = parts.filter(({ label }) => label === 'With')
  expect(others).toHaveLength(2)
  for (const { text } of others) expect(text).toContain('Round it')
})

test('every file that a request names is there, also the folder itself and both ends of a link', () => {
  const remove = (files: Shows['files'] = []) =>
    askedOf(
      { toolCall: { name: 'remove', kind: 'delete', title: 'remove', locations: files } },
      undefined,
      '/w',
      undefined,
      { files },
    )
  const all = remove([
    { path: '/w', short: '' },
    { path: '/w/a.rs', short: 'a.rs' },
  ])
  expect(all.does).toBe('delete these files')
  expect(all.parts).toEqual([
    { label: 'File', text: '/w', notes: ['It is the folder of this conversation.'] },
    { label: 'File', text: 'a.rs' },
  ])
  const link = remove([
    { path: '/w/link', short: 'link', leads_to: 'a.rs' },
    { path: '/w/a.rs', short: 'a.rs' },
  ])
  expect(link.parts).toEqual([
    { label: 'File', text: 'link', notes: ['It leads to a.rs'] },
    { label: 'File', text: 'a.rs' },
  ])
})

test('strange characters in a path can be seen, and none ends its line', () => {
  const strange = '/home/me/shop/a\u202eb\nFile\u00a0c.ts'
  const asked = askedOf(
    { toolCall: { kind: 'edit', title: `Write ${strange}`, locations: [{ path: strange }] } },
    undefined,
    undefined,
    undefined,
    { files: [{ path: strange, short: 'a\u202eb\nFile\u00a0c.ts' }] },
  )
  expect(asked.parts[0]?.text).toBe('a⟨202E⟩b⟨000A⟩File⟨00A0⟩c.ts')
})

test('several files stand above their own changes', () => {
  const files = ['a.ts', 'b.ts'].map((short) => ({ path: `/w/${short}`, short }))
  const content = files.map(({ path }) => ({ type: 'diff', path, oldText: '1\n', newText: '2\n' }))
  const request = { toolCall: { kind: 'edit', name: 'patch', title: 'patch', content } }
  const asked = askedOf(request, undefined, undefined, undefined, { files })
  expect(asked.does).toBe('change these files')
  expect(asked.parts).toEqual([])
  expect(asked.changes.map((change) => change.file?.text)).toEqual(['a.ts', 'b.ts'])
})

test('a command says where it runs in a few words, and what its settings mean', () => {
  const ask = (input: object, shows: Shows, locations: object[] = []) =>
    askedOf(
      { toolCall: { name: 'Bash', kind: 'execute', title: 'Tests', locations, rawInput: input } },
      'command',
      '/w',
      undefined,
      shows,
    )
  const input = { command: 'make', cwd: '/w', timeout: 120_000, args: ['x'], env: { A: 'b' } }
  const notes = ['It ends after 2 minutes.']
  const here = ask(input, {
    folder: { path: '/w', short: '' },
    notes,
    said: ['cwd', 'timeout'],
  })
  expect(here.parts).toEqual([
    { label: 'Command', text: 'make' },
    { label: 'In the folder of this conversation' },
    { label: 'With', text: expect.any(String) },
  ])
  expect(JSON.parse(here.parts[2]?.text ?? '')).toEqual({ args: ['x'], env: { A: 'b' } })
  expect(here.notes).toEqual(notes)
  const there = ask(
    { command: 'make', cwd: '/etc' },
    {
      folder: { path: '/etc', outside: true },
      files: [{ path: '/x', outside: true }],
      said: ['cwd'],
    },
    [{ path: '/x' }],
  )
  expect(there.parts.slice(1).map(({ label, text }) => [label, text])).toEqual([
    ['In the folder', '/etc'],
    ['It also names', '/x'],
  ])
  for (const part of there.parts.slice(1)) expect(part.notes?.[0]).toContain('outside')
  // As the adapter for Claude Code says it for an agent below the main one.
  const nowhere = ask(
    { command: 'make', cwd: 'unknown' },
    { folder: { path: 'unknown', unsure: true }, said: ['cwd'] },
  )
  expect(nowhere.parts[1]).toEqual({
    label: 'In the folder',
    text: 'unknown',
    notes: ['Flab doesn’t know in which folder it runs.'],
  })
  // Such as below a file, where no folder can be.
  const beyond = ask(
    { command: 'make', cwd: '/etc/hosts/x' },
    { folder: { path: '/etc/hosts/x', outside: true, unsure: true }, said: ['cwd'] },
  )
  expect(beyond.parts[1]?.notes).toEqual([
    'It is outside of the folder of this conversation.',
    'Flab doesn’t know in which folder it runs.',
  ])
})

test('in a very long file, only the lines that change are drawn as changes', () => {
  const long = Array.from({ length: 5_000 }, (_, at) => `line ${at}`)
  const other = long.with(1, 'x').with(4_990, 'y')
  const changed = hunksOf(long, other).filter((line) => /^[-+]/.test(line))
  expect(changed).toEqual(['-line 1', '+x', '-line 4990', '+y'])
})

/**
 * The keys of Flab's actions: the one list of them, how keys are written, and which ones count. A
 * person changes them in Settings, and `settings.json` keeps what they chose as `keys`. See
 * `docs/decisions/0014-isolated-tools.md#the-keys-of-flab-are-a-list-that-you-can-change`.
 */

export interface Action {
  name: string
  usual: string
  /** It also counts while a tool has the keyboard. `search`: only one that finds words in itself. */
  inTools?: boolean | 'search'
}

export const ACTIONS = {
  commands: { name: 'Commands', usual: 'Ctrl+K', inTools: true },
  new_conversation: { name: 'New conversation', usual: 'Ctrl+Shift+O', inTools: true },
  new_work: { name: 'New work item', usual: 'Ctrl+I', inTools: true },
  find: { name: 'Find in this conversation', usual: 'Ctrl+F', inTools: 'search' },
  terminal: { name: 'Show or hide the terminal', usual: 'Ctrl+`', inTools: true },
  arrange_undo: { name: 'Undo while arranging', usual: 'Ctrl+Z' },
  arrange_redo: { name: 'Redo while arranging', usual: 'Ctrl+Shift+Z' },
} satisfies Record<string, Action>

export type ActionId = keyof typeof ACTIONS

const ids = Object.keys(ACTIONS) as ActionId[]
const actionOf = (id: ActionId): Action => ACTIONS[id]

/**
 * Keys are written as `Ctrl+Alt+Shift+K`, with the modifiers that they have. `Ctrl` is ⌘ too on a
 * Mac, but not with the key above Tab, which ⌘ uses there to go to another window.
 * `server/first.js` writes the same for the keys in a tool, since it can't use this.
 */
export function chordOf(event: KeyboardEvent): string {
  const { code = '', altKey, shiftKey, ctrlKey, metaKey } = event
  let key = event.key
  if (code.startsWith('Digit')) key = code.slice(5)
  else if (code === 'Backquote') key = '`'
  // With Alt, some keyboards type another sign than the one on the key.
  else if (altKey && code.startsWith('Key')) key = code.slice(3)
  if (key === ' ') key = 'Space'
  if (key.length === 1) key = key.toUpperCase()
  const control = ctrlKey || (metaKey && key !== '`')
  const meta = metaKey && key === '`' ? 'Meta+' : ''
  return `${control ? 'Ctrl+' : ''}${meta}${altKey ? 'Alt+' : ''}${shiftKey ? 'Shift+' : ''}${key}`
}

/** Keys that somebody wrote, as {@link chordOf} writes them. Nothing if that can't be read. */
export function readChord(written: string): string | undefined {
  // `+` is the key itself where it stands last.
  const parts = written.endsWith('++')
    ? [...written.slice(0, -2).split('+'), '+']
    : written.split('+')
  let key = parts.pop() ?? ''
  const given = new Set(parts.map((part) => part.trim().toLowerCase()))
  const modifiers = ['Ctrl', 'Alt', 'Shift']
  if (given.size !== parts.length) return
  if ([...given].some((part) => !modifiers.some((one) => one.toLowerCase() === part))) return
  if (key !== ' ') key = key.trim()
  const named = [...needed, ...Array.from({ length: 12 }, (_, at) => `F${at + 1}`)]
  const known = named.find((name) => name.toLowerCase() === key.toLowerCase())
  if (known) key = known
  else if (key.length === 1) key = key === ' ' ? 'Space' : key.toUpperCase()
  else return
  return [...modifiers.filter((one) => given.has(one.toLowerCase())), key].join('+')
}

/** Keys that typing and moving around need, whatever is held with them. */
const needed = [
  'Tab',
  'Enter',
  'Escape',
  'Space',
  'Backspace',
  'Delete',
  'Insert',
  'Home',
  'End',
  'PageUp',
  'PageDown',
  'ArrowUp',
  'ArrowDown',
  'ArrowLeft',
  'ArrowRight',
]

const typing = ['A', 'C', 'V', 'X', 'Y', 'Z'].map((key) => `Ctrl+${key}`)
const browser = [
  // Windows and tabs, the address, reloading, finding, saving, printing and zooming.
  ...['W', 'T', 'N', 'L', 'R', 'Q', 'F', 'G', 'P', 'S', 'O', '+', '-', '=', '0'],
  ...['1', '2', '3', '4', '5', '6', '7', '8', '9'],
].map((key) => `Ctrl+${key}`)
const shifted = ['W', 'T', 'N', 'R', 'Q', 'I', 'J', 'C'].map((key) => `Ctrl+Shift+${key}`)
const functions = ['F1', 'F3', 'F5', 'F6', 'F7', 'F10', 'F11', 'F12']

/** Why these keys can't be used, in a sentence. The usual ones of an action always can. */
export function refusal(chord: string, id: ActionId): string | undefined {
  if (chord === actionOf(id).usual) return
  const key = chord.endsWith('++') ? '+' : chord.slice(chord.lastIndexOf('+') + 1)
  const held = chord.slice(0, -key.length)
  if (needed.includes(key)) return `${key} is needed to type and to move around.`
  if (held.includes('Meta+')) return `The computer needs ${chord}.`
  if (!held.includes('Ctrl') && !held.includes('Alt') && !/^F\d+$/.test(key))
    return `${chord} is what you type. Hold Ctrl or Alt with it.`
  if (held.includes('Ctrl') && held.includes('Alt'))
    return `${chord} types a sign on some keyboards.`
  if (typing.includes(chord) || chord === 'Ctrl+Shift+V' || chord === 'Ctrl+Shift+Z')
    return `Typing needs ${chord}.`
  if (browser.includes(chord) || shifted.includes(chord) || functions.includes(key))
    return `The browser needs ${chord}.`
  const closes = key === 'F4' && held !== '' && held !== 'Shift+'
  if (closes || (held === 'Alt+' && ['D', 'E', 'F'].includes(key)))
    return `The browser needs ${chord}.`
}

/** The action that has these keys already, other than this one. */
export const takenBy = (chord: string, id: ActionId, keys: Keys): ActionId | undefined =>
  ids.find((other) => other !== id && keys[other] === chord)

export const taken = (chord: string, other: ActionId) =>
  `${chord} is taken by “${actionOf(other).name}”.`

export type Keys = Record<ActionId, string>

export interface Resolved {
  keys: Keys
  /** The actions whose keys `settings.json` says and which count. */
  changed: ReadonlySet<ActionId>
  /** What of `settings.json` doesn't count, each with why. */
  problems: string[]
}

/** The keys that count, from what `settings.json` has as `keys`. */
export function resolve(written: unknown): Resolved {
  const keys = Object.fromEntries(ids.map((id) => [id, actionOf(id).usual])) as Keys
  const changed = new Set<ActionId>()
  const problems: string[] = []
  const done = () => ({ keys, changed, problems })
  if (written === undefined || written === null) return done()
  if (typeof written !== 'object' || Array.isArray(written)) {
    problems.push('`keys` has to be an object of actions and their keys. The usual keys count.')
    return done()
  }
  for (const [name, value] of Object.entries(written)) {
    const id = ids.find((one) => one === name)
    if (!id) {
      problems.push(`Flab has no action “${name}”, so its keys are ignored.`)
      continue
    }
    if (value === null) continue
    const chord = typeof value === 'string' ? readChord(value) : undefined
    const why = chord === undefined ? 'That isn’t keys that Flab can read.' : refusal(chord, id)
    if (chord === undefined || why) {
      const { name: of, usual } = actionOf(id)
      problems.push(`“${of}” has ${JSON.stringify(value)}. ${why} ${usual} counts.`)
    } else {
      keys[id] = chord
      changed.add(id)
    }
  }
  // Going back to the usual keys of one can run into another's, so look until nothing does.
  for (;;) {
    const id = [...ids].reverse().find((one) => changed.has(one) && takenBy(keys[one], one, keys))
    if (!id) return done()
    const other = takenBy(keys[id], id, keys) as ActionId
    const { name, usual } = actionOf(id)
    problems.push(`“${name}”: ${taken(keys[id], other)} ${usual} counts.`)
    keys[id] = usual
    changed.delete(id)
  }
}

/** For `aria-keyshortcuts`. */
export const shortcut = (chord: string) => chord.replace('Ctrl+', 'Control+')

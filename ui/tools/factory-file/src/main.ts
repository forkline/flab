import '@forkline/flab-tool/base.css'
import './style.css'
import {
  type ActionResult,
  connect,
  type Factory,
  type FactoryProblem,
  type Ref,
  type View,
} from '@forkline/flab-tool'
import { isMixed, plain } from './breaks.ts'
import { editor } from './editor.ts'
import { type Sending, Sheet } from './sheet.ts'

const flab = await connect<{ inputs: { factory: 'flab/factory'; stage: 'flab/stage' } }>()

const make = <K extends keyof HTMLElementTagNameMap>(tag: K, text = '', id = '') =>
  Object.assign(document.createElement(tag), { textContent: text, id })
const button = (words: string, act: () => unknown) => {
  const one = make('button', words)
  one.type = 'button'
  one.onclick = () => void act()
  return one
}

const empty = make('p')
empty.className = 'empty'
const header = make('header')
const about = make('p')
const save = button('Save…', () => saveIt())
save.className = 'main'
const discard = button('Throw away draft', () => throwAway())
const back = button('Bring back what was thrown away', () => bringBack())
// Those that come and go are after Save, which so stays where it is.
header.append(about, save, discard, back)
const notice = make('div', '', 'notice')
notice.setAttribute('role', 'alert')
const status = make('p', '', 'status')
status.setAttribute('role', 'status')
const problems = make('ul', '', 'mistakes')
problems.setAttribute('aria-label', 'Mistakes')
document.body.append(empty, header, notice)
const code = editor(document.body)
document.body.append(status, problems)
code.field.setAttribute('aria-describedby', 'status')

let factory: Factory | undefined
let sheet: Sheet | undefined
let view: View | undefined
/** The stage that is selected, by the id of its reference. */
let stage: string | undefined
/** What came of the last thing that you asked for. */
let said = ''

/** Who waits for the factory to be read again. */
const waiting: (() => void)[] = []
const readAgain = () => new Promise<void>((resolve) => waiting.push(resolve))

/** A read of a view that isn't the last one never settles, so this asks the next one then. */
async function read(ref: Ref<'flab/factory'>): Promise<Factory> {
  for (;;) {
    const found = await Promise.race([(view as View).read(ref), readAgain()])
    if (found) return found
  }
}

const sending: Sending = {
  draft: (ref, values) => flab.request('flab/factory.draft', ref, values),
  read,
  changed(changed) {
    if (changed === sheet) show()
  },
}

/** The text that was thrown away last, of each factory by its id. It can be brought back. */
const thrown = new Map<string, string>()
const thrownOf = (id: string) => `thrown ${id}`

function toss({ ref }: Sheet, text: string | undefined) {
  if (text === undefined) thrown.delete(ref.id)
  else thrown.set(ref.id, text)
  void flab.store.set(thrownOf(ref.id), text ?? null).catch(() => {
    said = 'Flab couldn’t keep what was thrown away. It can be brought back until you close this.'
    show()
  })
}

/** What was typed into another factory and didn't get to the core, by its id. */
const held = new Map<string, Sheet>()

function close() {
  // What was typed goes to the draft of the factory that it belongs to.
  const left = sheet
  if (left) {
    if (!left.isKept) held.set(left.ref.id, left)
    void left.flush().then(() => {
      if (left.isKept && held.get(left.ref.id) === left) held.delete(left.ref.id)
      show()
    })
  }
  factory = sheet = undefined
  said = ''
}

async function load(ref: Ref<'flab/factory'>, next: View) {
  try {
    const read = await next.read(ref)
    if (!thrown.has(ref.id)) {
      const kept = await flab.store.get<string | null>(thrownOf(ref.id)).catch(() => undefined)
      if (typeof kept === 'string') thrown.set(ref.id, kept)
    }
    // By now another factory may be shown, or this one as it is later. That load finishes the job.
    if (view !== next) return
    factory = read
    if (sheet) sheet.saw(read)
    else {
      sheet = new Sheet(read, sending)
      const old = held.get(ref.id)
      held.delete(ref.id)
      if (old) sheet.restore(old.text, old.sent)
      code.setText(plain(sheet.text))
      code.field.scrollTop = 0
    }
    show()
  } catch (error) {
    if (view !== next) return
    status.textContent = `The factory can’t be read. ${(error as Error).message}`
  }
  for (const one of waiting.splice(0)) one()
}

/** The plan and the mistakes of the draft, or of the file without one. */
const current = () => factory?.draft ?? factory

function selectedStage() {
  const [name, one] = stage?.split('/') ?? []
  if (name !== factory?.name) return
  return current()?.plan.stages.find((planned) => planned.name === one)
}

const linesOf = ({ from, to }: { from: number; to: number }) =>
  from === to ? `line ${from}` : `lines ${from} to ${to}`

const inFile = ({ file }: FactoryProblem) => file === factory?.file

function show() {
  const open = factory !== undefined && sheet !== undefined
  empty.hidden = open
  for (const part of [header, code.element, status, problems]) part.hidden = !open
  if (!factory || !sheet) {
    notice.hidden = true
    return
  }
  code.setText(plain(sheet.text))
  code.field.setAttribute('aria-label', `factory.yaml of ${factory.name}`)
  code.field.readOnly = factory.text === null && !factory.draft
  const mistakes = current()?.problems ?? []
  const lines = selectedStage()
  code.mark({
    stage: lines,
    // One sign for a line, however many mistakes it has.
    wrong: [...new Set(mistakes.filter(inFile).flatMap(({ line }) => line ?? []))],
  })

  const isTyping = sheet.text !== sheet.sent
  const state = sheet.hasDraft
    ? 'a draft that isn’t saved'
    : factory.changed
      ? 'not committed'
      : 'as committed'
  about.textContent = `${factory.file}, ${isTyping ? 'typing' : state}`
  discard.hidden = !sheet.hasDraft && !factory.damaged
  const old = thrown.get(sheet.ref.id)
  back.hidden = old === undefined || old === sheet.text || code.field.readOnly
  save.setAttribute('aria-disabled', String(whyNotSave() !== undefined))

  const words = [
    mistakes.length === 0
      ? 'No mistakes.'
      : mistakes.length === 1
        ? '1 mistake.'
        : `${mistakes.length} mistakes.`,
    lines ? `Stage ${lines.name} is marked, ${linesOf(lines)}.` : '',
    sheet.problem ? `Your draft isn’t kept yet. ${sheet.problem}` : '',
    said,
    isMixed(sheet.file)
      ? 'This file has two kinds of line breaks. Lines that you add get the more common one. Lines from your first change to your last one can end up with the other kind, also those that you didn’t change.'
      : '',
    ...[...held.values()].map(
      ({ ref }) => `What you typed into ${ref.id} isn’t kept yet. Select it again to see it.`,
    ),
  ]
  const now = words.filter(Boolean).join(' ')
  // Said again only if it's different, so that typing isn't interrupted.
  if (status.textContent !== now) status.textContent = now
  list(mistakes)
  warn()
}

let listed = ''
function list(mistakes: FactoryProblem[]) {
  const now = JSON.stringify(mistakes)
  if (now === listed) return
  listed = now
  problems.replaceChildren(
    ...mistakes.map((one) => {
      const item = make('li')
      const where = inFile(one) ? '' : `${one.file}, `
      const line = one.line === null ? '' : `line ${one.line}: `
      const words = `${where}${line}${one.message} ${one.fix}`
      const at = inFile(one) ? one.line : null
      item.append(button(words.charAt(0).toUpperCase() + words.slice(1), () => at && code.goTo(at)))
      return item
    }),
  )
}

let warned = ''
/** What has to be decided, or known, before typing goes on. */
function warn() {
  if (!factory || !sheet) return
  const moved = sheet.hasDraft && sheet.base !== factory.base
  const kind =
    sheet.theirs !== undefined ? 'theirs' : factory.damaged ? 'damaged' : moved ? 'moved' : ''
  notice.hidden = kind === ''
  if (kind === warned) return
  warned = kind
  if (kind === 'theirs') {
    notice.replaceChildren(
      make('p', 'The draft was changed somewhere else while you typed here.'),
      button('Keep what I typed', () => settle(true)),
      button('Show the other one', () => settle(false)),
    )
  } else if (kind === 'damaged') {
    notice.replaceChildren(
      make('p', 'The draft of this factory can’t be read. Throw it away to go on.'),
    )
  } else if (kind === 'moved') {
    notice.replaceChildren(
      make('p', 'The file changed since your draft began. When you save, Flab shows you both.'),
    )
  } else notice.replaceChildren()
}

/** The one of the two texts that isn't kept can be brought back. */
function settle(keep: boolean) {
  if (sheet?.theirs === undefined) return
  toss(sheet, keep ? sheet.theirs : sheet.text)
  sheet.settle(keep)
  show()
}

function bringBack() {
  const old = sheet && thrown.get(sheet.ref.id)
  if (!sheet || old === undefined) return
  // What is there now goes where that was, so that neither is lost.
  toss(sheet, sheet.text === sheet.file ? undefined : sheet.text)
  said = ''
  sheet.type(plain(old))
  show()
  code.field.focus()
}

function whyNotSave() {
  if (!factory || !sheet) return 'No factory is selected.'
  if ((current()?.problems.length ?? 0) > 0) return 'Correct the mistakes first.'
  if (!sheet.hasDraft && !factory.changed && sheet.text === sheet.sent) {
    return 'Nothing is different from the last commit.'
  }
}

/** Why what is on the screen can't be saved or thrown away as it is. */
function whyNotKept(mine: Sheet, done: string) {
  if (mine.theirs !== undefined) {
    return `Not ${done}: the draft was changed somewhere else. Decide above which text to keep first.`
  }
  if (mine.text !== mine.sent) {
    return `Not ${done}: Flab doesn’t have what you typed yet. Try again in a moment.`
  }
}

/** Whether the factory that was read last is older than what the core has from here. */
const isBehind = (mine: Sheet) =>
  factory !== undefined && (factory.draft?.text ?? factory.text ?? '') !== mine.sent

let saving = false
async function saveIt() {
  const mine = sheet
  if (!mine || saving) return
  saving = true
  try {
    // First what was just typed, so that it is what gets checked.
    await mine.flush()
    // The mistakes have to be those of what is there now, so this waits until they are read.
    while (mine === sheet && mine.theirs === undefined && isBehind(mine)) await readAgain()
    if (mine !== sheet) return
    said = whyNotKept(mine, 'saved') ?? whyNotSave() ?? ''
    if (said) return show()
    show()
    const answer = await flab.request('flab/factory.save', mine.ref, { revision: mine.revision })
    if (mine !== sheet) return
    said = whatCameOf(answer)
    show()
  } finally {
    saving = false
  }
}

function whatCameOf(answer: ActionResult) {
  const reason = 'reason' in answer ? answer.reason : undefined
  if (answer.result === 'done') return 'Saved with a commit.'
  if (answer.result === 'refused') return `Not saved. ${reason}`
  if (answer.result === 'unknown') return reason ?? 'Flab didn’t answer, so it may be saved or not.'
  return 'Not saved.'
}

async function throwAway() {
  const mine = sheet
  if (!mine) return
  const before = mine.text
  const answer = await mine.discard(() => factory?.base ?? null)
  const isGone = answer !== 'theirs' && answer.result === 'done'
  if (isGone && before !== mine.file && before !== mine.text) toss(mine, before)
  if (mine !== sheet) return
  if (answer === 'theirs') said = whyNotKept(mine, 'thrown away') ?? ''
  else if (answer.result === 'outdated') {
    said = 'Not thrown away: the draft was just changed somewhere else. Look at it and try again.'
  } else if (answer.result !== 'done') said = whatCameOf(answer)
  else {
    said =
      mine.text !== mine.file
        ? 'The draft is gone. What you typed since is a new one.'
        : 'The draft is gone.'
    code.field.focus()
  }
  show()
}

code.field.addEventListener('input', () => {
  if (!sheet) return
  said = ''
  sheet.type(code.field.value)
  // Only what can't wait for the core: the rest follows its answer.
  show()
})

/** Selects the stage that the caret is in, so that the drawing shows it too. */
function choose() {
  if (!factory) return
  const line = code.line()
  const found = current()?.plan.stages.find(({ from, to }) => line >= from && line <= to)
  if (!found || `${factory.name}/${found.name}` === stage) return
  const id = `${factory.name}/${found.name}`
  void flab.choose('stage', { connection: 'local', kind: 'flab/stage', id })
}

code.field.addEventListener('click', choose)
code.field.addEventListener('keyup', ({ key }) => {
  if (/^(Arrow|Page|Home|End)/.test(key)) choose()
})

// Last, because these call back at once, and need all of the above.
flab.watch('factory', (ref, next) => {
  if (!next.isUpdate) close()
  view = next
  if (ref) void load(ref, next)
  else void showNone(next)
})

/** There may be none to choose, which is a different thing to say. */
async function showNone(next: View) {
  const found = await next.list('flab/factory').catch(() => undefined)
  if (view !== next) return
  empty.textContent =
    found?.length === 0
      ? 'No factory yet, so there is no file to show.'
      : 'Choose a factory, and its file is here.'
  show()
}

flab.watch('stage', (ref) => {
  stage = ref?.id
  show()
  const lines = selectedStage()
  // With the caret in the field, you are where you want to be.
  if (lines && document.activeElement !== code.field) code.reveal(lines.from)
})

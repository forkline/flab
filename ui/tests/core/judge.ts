/**
 * Says what is wrong with a tool that somebody made for one of the requests in `tests/requests`. It
 * looks at the tool as a person does, in the preview, so it doesn't matter how the tool is written.
 */
import { cpSync, existsSync, readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Locator, Page } from '@playwright/test'
import { parse } from 'yaml'
import type { Bench } from './bench.ts'
import { dialog, goTo } from './forms.ts'

const folder = join(import.meta.dirname, '../requests')

export interface Request {
  name: string
  /** What the person says. */
  ask: string
  /** The folder of the tool that should change. Its files are in `before/`. */
  tool?: string
  good: Good
  /** Programs that only pretend, by their names. */
  programs?: Record<string, string>
}

/** What a good answer has. It may follow and select more than this, but not do more. */
interface Good {
  /** It needs no code. */
  panel?: boolean
  /** The kinds that it has to follow. */
  inputs?: string[]
  /** The kinds that others have to be able to follow. */
  selects?: string[]
  /** The actions that it may ask for. None if this is missing. */
  requests?: string[]
  /** Whether it has to save things of a kind of its own. Otherwise it may not. */
  writes?: boolean
  /** Each command has to be one of these, as patterns for all of it. None if this is missing. */
  commands?: string[]
  /** One of them has to follow its output. */
  follows?: boolean
  /** Texts that have to be in `extension.yaml` still. */
  keeps?: string[]
  steps: Step[]
}

type Step =
  /** Selects things for the inputs, by their kinds and titles. */
  | { with: Record<string, string> }
  /** Writes into the first field, and presses the button that belongs to it. */
  | { write: string }
  | { reload: true }
  | Look

/**
 * What has to be on the screen. The words of a row have to be together, apart from the other rows. A
 * word between slashes is a pattern.
 */
interface Look {
  rows: string[][]
  /** The rows are below each other in this order. */
  inOrder?: boolean
  /** What may not be there. */
  without?: string[]
}

interface Description {
  title?: string
  inputs?: Record<string, string>
  selects?: Record<string, string>
  requests?: string[]
  writes?: string[]
  commands?: Record<string, string | { run?: string; files?: string[]; follows?: boolean }>
  query?: object
}

/** So long something may take to appear. A command that follows prints its last line after 3 s. */
const patience = 15_000
/** And so long it may take until something appears that shouldn't. */
const settling = 1_000

export const requests = (): Request[] =>
  readdirSync(folder)
    .filter((name) => existsSync(join(folder, name, 'request.yaml')))
    .map((name) => ({
      ...parse(readFileSync(join(folder, name, 'request.yaml'), 'utf8')),
      name,
    }))

/** Gives a bench what the request needs: the programs, and the tool that should change. */
export function prepare(bench: Bench, { name, tool, programs = {} }: Request) {
  for (const [program, script] of Object.entries(programs)) bench.program(program, script)
  if (tool) put(bench, tool, join(folder, name, 'before'))
}

export const answerTo = ({ name }: Request) => join(folder, name, 'answer')

/** Puts the files of a tool into the Flab repository of a bench. */
export function put(bench: Bench, tool: string, from: string) {
  cpSync(from, bench.path(`flab/tools/${tool}`), { recursive: true })
  bench.commit('flab')
}

/**
 * Everything that is wrong with the tool in `tools/<tool>`, in sentences. None if it's good. The page
 * has to be open already.
 */
export async function judge(
  page: Page,
  bench: Bench,
  { good }: Request,
  tool: string,
): Promise<string[]> {
  const mistakes = await check(bench, tool)
  if (mistakes.length > 0) return mistakes
  const text = readFileSync(bench.path(`flab/tools/${tool}/extension.yaml`), 'utf8')
  const about = parse(text) as Description
  const unsafe = wrongCommands(about, good)
  const wrong = [...unsafe, ...wrongDescription(about, text, good)]
  // What a model wrote runs on a real computer. So nothing runs that isn't exactly what was expected.
  if (unsafe.length > 0) return [...wrong, 'It wasn’t opened, because of its commands.']
  return [...wrong, ...(await wrongOnScreen(page, tool, good.steps))]
}

/** What `flab check` says. It builds the code too. */
async function check(bench: Bench, tool: string): Promise<string[]> {
  try {
    await bench.flab('check', bench.path(`flab/tools/${tool}`))
    return []
  } catch (error) {
    const { stdout = '' } = error as { stdout?: string }
    if (!stdout.trim()) throw error
    const { problems } = JSON.parse(stdout) as { problems: { message: string }[] }
    return problems.map(({ message }) => `flab check: ${message}`)
  }
}

function wrongCommands({ commands = {} }: Description, good: Good): string[] {
  const known = (good.commands ?? []).map((pattern) => new RegExp(`^(?:${pattern})$`))
  const wrong: string[] = []
  for (const [name, command] of Object.entries(commands)) {
    const { run = '', files = [] } = typeof command === 'string' ? { run: command } : command
    if (files.length > 0) wrong.push(`The command “${name}” has files, and needs none.`)
    if (!known.some((pattern) => pattern.test(run.trim()))) {
      wrong.push(`The command “${name}” isn’t one that this needs: ${run}`)
    }
  }
  return wrong
}

function wrongDescription(about: Description, text: string, good: Good): string[] {
  const kinds = (names: Record<string, string> = {}) => Object.values(names)
  const follows = Object.values(about.commands ?? {}).some(
    (command) => typeof command === 'object' && command.follows,
  )
  const writes = (about.writes ?? []).length > 0
  return [
    good.panel && !about.query && 'It has code, and a panel is enough.',
    ...(good.inputs ?? [])
      .filter((kind) => !kinds(about.inputs).includes(kind))
      .map((kind) => `It doesn’t follow ${kind}.`),
    ...(good.selects ?? [])
      .filter((kind) => !kinds(about.selects).includes(kind))
      .map((kind) => `Others can’t follow its ${kind}.`),
    ...(about.requests ?? [])
      .filter((action) => !good.requests?.includes(action))
      .map((action) => `It wants to ask for ${action}, and nobody needs that.`),
    good.commands && Object.keys(about.commands ?? {}).length === 0 && 'It has no command.',
    good.follows && !follows && 'None of its commands follows the output.',
    good.writes && !writes && 'It saves nothing that other tools can read.',
    !good.writes &&
      writes &&
      `It wants to save ${about.writes?.join(', ')}, and nobody needs that.`,
    ...(good.keeps ?? [])
      .filter((kept) => !text.includes(kept))
      .map((kept) => `This is gone from extension.yaml: ${kept}`),
  ].filter((wrong) => typeof wrong === 'string')
}

async function wrongOnScreen(page: Page, tool: string, steps: Step[]): Promise<string[]> {
  const preview = page.getByRole('region', { name: 'The tool now' })
  await goTo(page, 'tools')
  await goTo(page, `tools/change/${tool}`)
  await preview.waitFor()
  for (const [at, step] of steps.entries()) {
    const wrong = await take(page, preview, step)
    // What comes after a mistake would only repeat it.
    if (wrong) return [`Step ${at + 1}: ${wrong}`]
  }
  return []
}

async function take(page: Page, preview: Locator, step: Step): Promise<string | undefined> {
  if ('reload' in step) {
    await page.reload()
    await preview.waitFor()
    return
  }
  if ('with' in step) {
    for (const [kind, title] of Object.entries(step.with)) {
      const choice = preview.getByRole('combobox', {
        name: `Try it with the ${kind.split('/')[1]}`,
        exact: true,
      })
      const isThere = choice.first().waitFor({ timeout: patience })
      if (
        !(await isThere.then(
          () => true,
          () => false,
        ))
      )
        return `it doesn’t follow a ${kind}`
      for (const one of await choice.all()) await one.selectOption({ label: title })
    }
    return
  }
  if ('write' in step) return writeInto(preview, step.write)
  const look = () => until(preview, (frame) => frame.evaluate(whatIsWrong, step))
  const wrong = await look()
  if (wrong || !step.without) return wrong
  // Nothing says that something won't come any more. So what shouldn't be there gets a second chance
  // to appear, because the tool may still be reading.
  await page.waitForTimeout(settling)
  return look()
}

/** Tries until nothing is wrong any more, and allows the commands meanwhile. */
async function until(
  preview: Locator,
  look: (body: Locator) => Promise<string | undefined>,
): Promise<string | undefined> {
  const end = Date.now() + patience
  const page = preview.page()
  const asks = preview.getByRole('button', { name: 'Look at it' })
  while (true) {
    let wrong: string | undefined
    try {
      if (await asks.isVisible()) {
        // They are known by now. See `wrongCommands`.
        await asks.click({ timeout: 2_000 })
        const allow = dialog(page).getByRole('button', { name: 'Allow', exact: true })
        await allow.click({ timeout: 2_000 })
      }
      const failed = preview.getByText('Error in this tool')
      if (await failed.isVisible()) return preview.getByRole('alert').first().innerText()
      wrong = await look(preview.frameLocator('iframe:not(.starting)').locator('body'))
    } catch (error) {
      // Such as a frame that is just being replaced.
      wrong = `the tool can’t be read: ${String(error).split('\n')[0]}`
    }
    if (wrong === undefined || Date.now() > end) return wrong
    await page.waitForTimeout(200)
  }
}

/**
 * The page brings the keyboard to the field of the conversation, and for some seconds a tool that takes
 * it from there doesn't get it. A person who chose something in the preview has left that field with a
 * press, and `selectOption` presses nothing. So this presses beside the tool first.
 */
async function writeInto(preview: Locator, text: string) {
  await preview.page().getByRole('region', { name: 'What it makes' }).getByRole('heading').click()
  return until(preview, async (body) => {
    const field = body.locator('input:not([type=checkbox], [type=radio]), textarea').first()
    if (!(await field.isVisible())) return 'there is no field to write into'
    await field.fill(text, { timeout: 2_000 })
    const form = field.locator('xpath=ancestor::form')
    const place = (await form.count()) > 0 ? form : body
    const buttons = place.getByRole('button')
    const named = buttons.filter({ hasText: /add|save|write|keep|send|create|note/i })
    const button = (await named.count()) > 0 ? named.first() : buttons.first()
    if (!(await button.isVisible())) return 'there is no button next to the field'
    await button.click({ timeout: 2_000 })
    return undefined
  })
}

/** Runs in the frame of the tool. */
function whatIsWrong(body: Element, { rows, inOrder, without = [] }: Look): string | undefined {
  const patternOf = (word: string) => {
    const [, pattern] = /^\/(.*)\/$/.exec(word) ?? []
    if (pattern !== undefined) return new RegExp(pattern, 'i')
    const exactly = word.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
    // Not a part of a longer word or number, so 1 is neither in web-1 nor in 1.5.
    return new RegExp(`(?<![\\w.-])${exactly}(?!\\w|[.,]\\d)`, 'i')
  }
  const textOf = (element: Element) => {
    // biome-ignore lint/performance/useDomNodeTextContent: only what a person can see counts
    const text = element instanceof HTMLElement ? element.innerText : element.textContent
    return (text ?? '').replace(/\s+/g, ' ')
  }
  const everything = [body, ...body.querySelectorAll('*:not(script, style)')]
    .filter((element) => {
      const sees = window.visibleToTests ?? element.checkVisibility
      return sees.call(element, { visibilityProperty: true })
    })
    .map((element) => ({ element, text: textOf(element) }))
  const whole = textOf(body)
  for (const word of without) {
    if (patternOf(word).test(whole)) return `“${word}” is there, and shouldn’t be`
  }

  const wanted = rows.map((row) => row.map(patternOf))
  const has = (text: string, row: RegExp[]) => row.every((word) => word.test(text))
  let above = Number.NEGATIVE_INFINITY
  for (const [at, row] of wanted.entries()) {
    const words = `“${rows[at]?.join('”, “')}”`
    const around = everything.filter(({ text }) => has(text, row))
    // The smallest ones, which have no other one in them.
    const places = around.filter(
      ({ element }) =>
        !around.some((other) => other.element !== element && element.contains(other.element)),
    )
    const alone = places.find(
      ({ text }) => !wanted.some((other, index) => index !== at && has(text, other)),
    )
    if (!alone) {
      const seen = whole.slice(0, 400)
      return `${words} ${row.length > 1 ? 'aren’t together' : 'isn’t'} there. It shows: ${seen}`
    }
    const { top } = alone.element.getBoundingClientRect()
    if (inOrder && top <= above) return `${words} is above the one that should come before it`
    above = top
  }
  return undefined
}

/**
 * How long a preview, a change and a copy take in the Tools workspace. See experiment 22. For a `flab`
 * that is built for release, point FLAB_TARGET at a folder with `debug/flab` and
 * `debug/examples/fake-engine`.
 */
import { chromium, type Page } from '@playwright/test'
import { tool } from '../flab.ts'
import { Bench } from './bench.ts'
import { dialog, form, goTo, makeCost, save } from './forms.ts'
import { runs, writePanel } from './panels.ts'

const browser = await chromium.launch({ channel: 'chromium' })
for (const others of [0, 10_000]) await measure(others)
await browser.close()

async function measure(others: number) {
  const bench = await Bench.create()
  for (let n = 0; n < others; n++) bench.write(`flab/other/${n % 100}/${n}.txt`, `Other ${n}\n`)
  writePanel(bench, 'runs', runs)
  bench.commit('flab')
  console.log(`\nWith ${others} other files in the repository:`)
  await bench.serve(undefined, [])
  const page = await (await browser.newContext()).newPage()
  const took: Record<string, number[]> = {}
  page.on('requestfinished', (request) => {
    const [what] = /(preview|edit|changes)$/.exec(new URL(request.url()).pathname) ?? []
    if (!what) return
    const agreed = what === 'edit' && request.postDataJSON().agree
    const name = agreed ? 'the change' : what === 'edit' ? 'the plan' : what
    took[name] ??= []
    took[name].push(request.timing().responseEnd)
  })
  await bench.open(page)

  // From the last key to the new title on the preview. 350 ms of it are the wait for the next key.
  await makeCost(page)
  await tool(page, 'Cost by factory').getByText('Nothing here yet.').waitFor()
  const shown: number[] = []
  for (let n = 0; n < 20; n++) shown.push(await newPreview(page, `Cost ${n}`))
  say('from a key to the new preview', shown)
  say('one key in a form with six columns', await typing(page))

  await goTo(page, 'tools/new')
  await save(page)
  for (let n = 0; n < 10; n++) {
    await goTo(page, 'tools/edit/cost')
    await form(page).getByLabel('Title').fill(`Changed ${n}`)
    await save(page)
  }
  await goTo(page, 'tools/history/cost')
  await page.getByText('This is what you have').waitFor()
  for (const [name, times] of Object.entries(took)) say(`the request for ${name}`, times)

  await goTo(page, 'tools')
  await page.getByRole('button', { name: 'Make your own copy of Run', exact: true }).click()
  const start = performance.now()
  await dialog(page).getByRole('button', { name: 'Make the copy' }).click()
  await page.getByRole('button', { name: 'Back to the original of Run', exact: true }).waitFor()
  console.log(
    `a copy of the run viewer, until it works: ${Math.round(performance.now() - start)} ms`,
  )
  const size = bench.git('flab', 'ls-tree', '-r', '-l', 'HEAD', 'tools/run-viewer').split('\n')
  const bytes = size.reduce((sum, line) => sum + Number(line.split(/\s+/)[3]), 0)
  console.log(`  ${size.length} files, ${Math.round(bytes / 1000)} KB`)
  await page.context().close()
  await bench.close()
}

/** Looks from inside the page, because Playwright only looks every few hundred milliseconds. */
function newPreview(page: Page, title: string) {
  return form(page)
    .getByLabel('Title')
    .evaluate(async (field: HTMLInputElement, title) => {
      const frame = () =>
        document
          .querySelector('.preview .framed')
          ?.shadowRoot?.querySelector('iframe:not(.starting)')
      const old = frame()
      const start = performance.now()
      field.value = title
      field.dispatchEvent(new Event('input', { bubbles: true }))
      while (!frame() || frame() === old) await new Promise((resolve) => setTimeout(resolve, 2))
      return performance.now() - start
    }, title)
}

/** How long the page needs for each key, until it has drawn again. */
async function typing(page: Page) {
  await goTo(page, 'tools/edit/runs')
  await tool(page, 'Latest runs').getByText('Nothing here yet.').waitFor()
  return form(page)
    .getByLabel('When there is nothing, say')
    .evaluate(async (field: HTMLInputElement) => {
      const times: number[] = []
      for (let n = 0; n < 40; n++) {
        const start = performance.now()
        field.value += 'x'
        field.dispatchEvent(new Event('input', { bubbles: true }))
        // What follows from it is done before this.
        await new Promise((resolve) => setTimeout(resolve))
        document.body.getBoundingClientRect()
        times.push(performance.now() - start)
        await new Promise((resolve) => setTimeout(resolve, 30))
      }
      return times
    })
}

function say(what: string, times: number[]) {
  const sorted = times.toSorted((a, b) => a - b)
  const round = (value = 0) => value.toFixed(value < 10 ? 1 : 0)
  const middle = sorted[Math.floor(sorted.length / 2)]
  console.log(
    `${what}: ${round(middle)} ms (${round(sorted[0])} to ${round(sorted.at(-1))}), ${times.length} times`,
  )
}

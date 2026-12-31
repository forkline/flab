/** What a person does in the Tools workspace, for the tests, the screenshots and the measurements. */
import { expect, type Page } from '@playwright/test'
import type { Bench } from './bench.ts'

export const form = (page: Page) => page.locator('main form')
export const preview = (page: Page) => page.getByRole('region', { name: 'Preview' })
/** The text that the form would write. */
export const file = (page: Page) => page.locator('main details pre')
export const dialog = (page: Page) => page.getByRole('dialog')

/** Opens a workspace, or a page of the Tools workspace, by its address. */
export async function goTo(page: Page, path: string) {
  await page.evaluate((path) => {
    location.hash = path
  }, path)
  // Connections were a page of Tools, and their old address still leads there.
  if (path.startsWith('tools/') && !path.startsWith('tools/connect'))
    await expect(
      page
        .getByRole('link', { name: 'All tools' })
        // Where a tool is made, the title leads back.
        .or(page.getByRole('heading', { level: 1 }).getByRole('link', { name: 'Tools' })),
    ).toBeVisible()
}

/** Types what a field has to say, and leaves the field. */
export async function fill(page: Page, label: string, text: string, at = 0) {
  const field = form(page).getByLabel(label, { exact: true }).nth(at)
  await field.fill(text)
  await field.blur()
}
/** Until the form of a connection says what saving allows, for what is in the fields now. */
export const saysWhatItMayDo = (page: Page) =>
  expect(form(page).locator('.allows')).toHaveAttribute('aria-busy', 'false')

export const choose = (page: Page, label: string, value: string, at = 0) =>
  form(page).getByLabel(label, { exact: true }).nth(at).selectOption(value)

/** "Cost by factory" of the documents. */
export async function makeCost(page: Page) {
  await goTo(page, 'tools/new')
  await fill(page, 'Title', 'Cost by factory')
  await fill(page, 'Folder', 'cost')
  await fill(page, 'Follow one more kind', 'flab/product')
  await choose(page, 'Group by', 'factory')
  await choose(page, 'Measure', 'sum')
  await choose(page, 'Of the field', 'cost')
}

/** "Pods" of the documents. */
export async function makePods(page: Page) {
  await goTo(page, 'tools/new')
  await fill(page, 'Title', 'Pods')
  await fill(page, 'Follow one more kind', 'flab/product')
  await choose(page, 'Show', '+')
  await fill(page, 'Name of the command', 'pods')
  await fill(page, 'Command', 'kubectl get pods --namespace={product} -o json')
  await choose(page, 'Show it as', 'list')
  await fill(page, 'Sort by', 'metadata.name')
  await fill(page, 'First line', 'metadata.name')
  await fill(page, 'State', 'status.phase')
  await fill(page, 'Id of a row', 'metadata.name')
  await fill(page, 'Let others follow a kind', 'k8s/pod')
}

/** Saves what is in the form, and says yes to the plan. */
export async function save(page: Page) {
  await form(page).getByRole('button', { name: 'Save', exact: true }).click()
  await dialog(page).getByRole('button', { name: 'Save it' }).click()
  await expect(dialog(page)).toHaveCount(0)
}

/** The messages of the commits, the newest first. */
export const log = (bench: Bench) => bench.git('flab', 'log', '--format=%s').split('\n')

/**
 * A request that was made as a run, as the page did before “Ask an agent” was a conversation. Those
 * stay readable, and can be finished. Opens it, and gives back the id of the run.
 */
export async function askFor(page: Page, text: string, tool?: string): Promise<string> {
  const run = await page.evaluate(
    async (body) => {
      const headers = {
        Authorization: `Bearer ${localStorage.getItem('key')}`,
        'Content-Type': 'application/json',
      }
      const answer = await fetch('/api/tool-requests', { method: 'POST', headers, body })
      if (!answer.ok) throw new Error(await answer.text())
      return answer.json()
    },
    JSON.stringify({ text, ...(tool && { tool }), key: crypto.randomUUID() }),
  )
  await goTo(page, `tools/ask/${run.ref.id}`)
  return run.ref.id
}

/** Looks at what the agent made, and keeps it. */
export async function keep(page: Page) {
  const button = page.getByRole('button', { name: 'Keep it…' })
  await expect(button).toBeVisible()
  await expect(button).toHaveAttribute('aria-disabled', 'false')
  await button.click()
  await dialog(page).getByRole('button', { name: 'Keep it' }).click()
  await page.waitForURL(/#tools$/)
}

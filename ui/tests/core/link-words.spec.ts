/** An address that reads like another place opens only after a question, also from Flab's own tools. */
import { expect, test } from './base.ts'
import { openTalk, talk, write } from './talking.ts'

test('a press on an address with a name before its host asks first', async ({
  page,
  create,
  context,
}) => {
  const address = 'http://localhost:3000@docs.example.org/guide'
  const asked: string[] = []
  await context.route(
    (url) => url.hostname === 'docs.example.org',
    (route) => {
      asked.push(route.request().url())
      return route.fulfill({ body: 'elsewhere' })
    },
  )
  const bench = await create({ talk: [[{ say: `The guide is at ${address}` }]] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Where is the guide?')
  const dialog = page.getByRole('dialog')
  const link = talk(page).getByRole('link', { name: address })
  await expect(talk(page).getByText('(goes to docs.example.org)')).toBeVisible()

  await link.click()
  await expect(dialog).toContainText('Open docs.example.org?')
  await expect(dialog).toContainText(address)
  await dialog.getByRole('button', { name: 'Don’t open it' }).click()
  await expect(dialog).toHaveCount(0)
  expect(context.pages()).toHaveLength(1)
  expect(asked).toEqual([])

  await link.click()
  const [other] = await Promise.all([
    context.waitForEvent('page'),
    dialog.getByRole('button', { name: 'Open it', exact: true }).click(),
  ])
  await expect(other.locator('body')).toHaveText('elsewhere')
  await other.close()
})

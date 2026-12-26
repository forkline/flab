/** A panel with the sample data. The rest of them is in `core/panels.spec.ts`. */
import { expect } from '@playwright/test'
import { command, openRuns, tool } from './flab.ts'
import { test } from './pressing.ts'

test('a panel works with the sample data', async ({ page }) => {
  await openRuns(page)
  await command(page, 'Open Cost by factory')
  const bars = tool(page, 'Cost by factory').getByRole('listitem')
  await expect(bars).toHaveCount(2)
  await expect(bars.first()).toContainText('feature')
  await expect(bars.first()).toContainText('$1.87')
  await expect(bars.first()).toContainText('and 1 run with unknown cost')
  await expect(bars.last()).toContainText('update-dependencies')
  await expect(bars.last()).toContainText('unknown')
})

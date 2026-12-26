import { expect, type Frame, type Page } from '@playwright/test'
import { command, openRuns } from './flab.ts'
import { frameOf } from './look.ts'

/** A tool as isolated as any other, with the whole library on its window. */
export async function openTry(page: Page): Promise<Frame> {
  await openRuns(page)
  await command(page, 'Open Try')
  const frame = await frameOf(page, 'Try')
  await expect(frame.locator('body')).toHaveText('Ready')
  await frame.evaluate(() => {
    document.body.textContent = ''
    window.said = []
  })
  return frame
}

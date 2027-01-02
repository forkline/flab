/** Pictures of the conversation and of Flab's part below it, with a fake engine. */
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, expect, type Page } from '@playwright/test'
import { command } from '../flab.ts'
import { Bench, type Step, type Turns } from './bench.ts'
import {
  choose,
  field,
  letItAsk,
  openTalk,
  press,
  ran,
  status,
  strip,
  talk,
  write,
} from './talking.ts'
import { add } from './work.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'talk',
)
mkdirSync(folder, { recursive: true })
const browser = await chromium.launch({ channel: 'chromium' })
const themes = process.env.THEMES?.split(',') ?? ['paper', 'night']
const only = process.env.SCENES?.split(',')

const answer = `The total is wrong because **each line is rounded** before they are added up.

\`\`\`ts
const total = lines.map(({ amount }) => round(amount)).reduce(add)
\`\`\`

Two ways out:

- Add up first, and round once at the end
- Keep the amounts as whole cents everywhere`

const testing: Step = {
  request: {
    toolCallId: 't1',
    name: 'bash',
    kind: 'execute',
    title: 'Run the tests of the receipts',
    locations: [],
    rawInput: {
      command: 'pnpm test receipts --reporter=dot && git diff --stat',
      workdir: 'packages/shop',
      description: 'Run the tests of the receipts',
    },
  },
}
const changing: Step = {
  request: {
    toolCallId: 't2',
    name: 'edit',
    kind: 'edit',
    title: 'src/receipt.ts',
    locations: [{ path: 'src/receipt.ts' }],
    rawInput: { filePath: 'src/receipt.ts' },
    content: [
      {
        type: 'diff',
        path: 'src/receipt.ts',
        oldText: 'const total = lines.map(round).reduce(add)\n',
        newText: 'const total = round(lines.reduce(add))\n',
      },
    ],
  },
}
const form: Step = {
  form: {
    way: { type: 'string', title: 'Where to round', enum: ['At the end', 'In each line'] },
    digits: { type: 'integer', title: 'Digits', minimum: 0, maximum: 4, default: 2 },
    note: { type: 'string', title: 'Anything else?' },
  },
}

const scenes: Record<
  string,
  {
    talk: Turns
    before?(bench: Bench): Promise<void>
    show(page: Page, bench: Bench): Promise<void>
  }
> = {
  answer: {
    talk: [
      [
        ran('1', 'pnpm test receipts', '14 passed\n1 failed\n', 1),
        ran('2', 'grep -rn round src', 'src/receipt.ts:12\n'),
        { say: answer },
        Bench.until('go'),
      ],
    ],
    async show(page) {
      await expect(talk(page).getByText('Keep the amounts')).toBeVisible()
      await field(page).fill('And for refunds?')
    },
  },
  permission: {
    talk: [
      [
        { say: 'I change the one place, and run the tests.' },
        testing,
        changing,
        'answered',
        'answered',
      ],
    ],
    async show(page) {
      await expect(strip(page).getByRole('article')).toHaveCount(2)
    },
  },
  form: {
    talk: [[form, 'answered']],
    async show(page) {
      await expect(strip(page).getByLabel('At the end')).toBeVisible()
      await strip(page).getByLabel('At the end').check()
    },
  },
  waiting: {
    talk: [[{ say: answer }, 'until_cancelled']],
    async show(page) {
      await expect(talk(page).getByText('Keep the amounts')).toBeVisible()
      await write(page, 'Only look at refunds, please')
      await expect(press(page, 'Stop and send')).toBeVisible()
      await field(page).fill('Another one')
    },
  },
  interrupted: {
    talk: [[{ say: answer }]],
    before: async (bench) => {
      const id = await bench.talk('Why is the total of a refund one cent off?')
      await expect.poll(async () => (await bench.flab('show', id)).runner).toBe(false)
      bench.cutLastTurn(id)
    },
    async show(page) {
      await choose(page, /Why is the total/)
      await expect(status(page)).toContainText('It was interrupted')
    },
  },
  new: {
    talk: [],
    async show(page, bench) {
      writeFileSync(bench.path('shop/greeting.txt'), 'hello there\n')
      writeFileSync(bench.path('shop/notes.md'), '# Refunds\n'.repeat(300))
      await page.reload()
      await command(page, 'New conversation')
      await expect(strip(page).getByText('files aren’t committed')).toBeVisible()
      await strip(page).getByLabel('notes.md').check()
      await field(page).fill('Why is the total of a refund one cent off?')
    },
  },
  list: {
    talk: [[{ say: 'One.' }]],
    async show(page) {
      await command(page, 'New conversation')
      await expect(talk(page).getByRole('list', { name: 'Conversations' })).toBeVisible()
    },
  },
}

for (const theme of themes) {
  for (const [size, width, height] of [
    ['desktop', 1440, 900],
    ['phone', 390, 844],
  ] as const) {
    for (const [name, scene] of Object.entries(scenes)) {
      if (only && !only.includes(name)) continue
      const bench = await Bench.create({ talk: scene.talk })
      await add(bench, 'Refunds are one cent off', '--product', 'shop')
      await scene.before?.(bench)
      await bench.serve(undefined, [])
      const context = await browser.newContext({
        viewport: { width, height },
        ...(size === 'phone' && { hasTouch: true, isMobile: true }),
      })
      const page = await context.newPage()
      await page.addInitScript((theme) => {
        if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
      }, theme)
      await openTalk(page, bench)
      if (name !== 'new' && !scene.before) {
        if (name === 'permission') await letItAsk(page)
        await write(page, 'Why is the total of a refund one cent off?')
        await expect(status(page)).toBeVisible()
      }
      await scene.show(page, bench)
      // Lets the last animation end, and the buttons get their colour.
      await page.waitForTimeout(900)
      await page.screenshot({ path: join(folder, `${name}-${size}-${theme}.png`) })
      await context.close()
      await bench.close()
      console.log(name, size, theme)
    }
  }
}
await browser.close()

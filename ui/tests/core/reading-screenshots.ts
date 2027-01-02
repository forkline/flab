/** Pictures of how a finished answer reads, with a short and a long turn and a fake engine. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, expect } from '@playwright/test'
import { Bench, type Step, type Turns } from './bench.ts'
import { choose, ended, more, openTalk, press, ran, strip, talk, write } from './talking.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'reading',
)
mkdirSync(folder, { recursive: true })
const browser = await chromium.launch({ channel: 'chromium' })

const short = `The total is wrong because **each line is rounded** before they are added up.

\`\`\`ts
// Once, at the end, and not in each line.
const total = round(lines.reduce((sum, { amount }) => sum + amount, 0), 2)
\`\`\`

I changed it in \`src/receipt.ts\`, and all tests pass.`

const long = `A refund is rounded in two places, and only one of them knows the currency. So I moved the rounding to where the receipt is written.

## What changed

- \`Money\` keeps whole cents, and never a fraction of one
- \`refund\` gives back what the receipt says, line by line

\`\`\`rust
/// What somebody gets back for these lines.
pub fn refund(lines: &[Line], currency: Currency) -> Result<Money, Error> {
    let cents = lines.iter().map(|line| line.cents).sum::<i64>();
    if cents < 0 {
        return Err(Error::new("a refund can't be less than nothing"));
    }
    Ok(Money { cents, currency })
}
\`\`\`

## How to try it

\`\`\`sh
# The receipts of last week, without sending anything
cargo run -- refund --since "7 days" --dry-run
\`\`\`

| Receipt | Before | Now |
| --- | ---: | ---: |
| 1041 | 12.34 | 12.35 |
| 1042 | 8.00 | 8.00 |

The one test that still fails was broken before: it asks a server that is not there.`

const what = 'How should half a cent be rounded?'
const question: Step = {
  question: [
    what,
    {
      q0: {
        type: 'string',
        title: 'Rounding',
        description: what,
        oneOf: [
          { const: 'Up', title: 'Up: 0.005 becomes 0.01' },
          { const: 'Even', title: 'Even: 0.005 becomes 0.00' },
        ],
      },
      q0_own: { type: 'string', title: 'Other', _meta: { 'flab/own_words': 'q0' } },
    },
  ],
}
const look = (from: number, names: string[]) =>
  names.map((name, n) => ran(`${from + n}`, `cat ${name}`, `${name}\n`))

const turns: Turns = [
  [
    { say: 'I look at where the total comes from.' },
    ...look(0, ['src/receipt.ts', 'src/round.ts']),
    { run: 'mkdir -p src; echo "one rounding, where the total is made" > src/receipt.ts' },
    ran('10', 'pnpm test receipts', '15 passed\n'),
    { say: short },
  ],
  [
    { say: 'I read how refunds work first.' },
    ...look(20, ['src/refund.rs', 'src/money.rs', 'src/line.rs', 'tests/refund.rs']),
    question,
    'answered',
    ...look(30, ['src/currency.rs', 'src/receipt.rs', 'src/print.rs', 'notes/refunds.md']),
    { say: 'Now I change it, and run the tests.' },
    ...look(40, ['Cargo.toml', 'src/lib.rs', 'src/main.rs', 'src/error.rs']),
    ran('50', 'cargo test refund', 'test server ... FAILED\n14 passed; 1 failed\n', 101),
    ...look(60, ['tests/server.rs', 'src/server.rs']),
    { say: long },
  ],
  [
    { say: 'First I read what there is.' },
    ...look(80, ['src/print.rs', 'src/line.rs', 'src/total.rs']),
    { say: 'Now I run all tests.' },
    ...look(90, ['tests/all.rs', 'tests/print.rs']),
    Bench.until('go'),
    { say: 'All of them pass.' },
  ],
]

for (const [width, height, theme] of [
  [1440, 900, 'paper'],
  [1024, 768, 'paper'],
  [390, 844, 'paper'],
  [1440, 900, 'night'],
] as const) {
  const bench = await Bench.create({ talk: turns })
  try {
    await bench.serve()
    const isPhone = width < 500
    const page = await browser.newPage({
      viewport: { width, height },
      ...(isPhone && { hasTouch: true, isMobile: true }),
    })
    await page.addInitScript((theme) => {
      if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
    }, theme)
    const picture = async (name: string) => {
      await page.waitForTimeout(400)
      await page.screenshot({ path: join(folder, `${name}-${width}-${theme}.png`) })
    }
    await openTalk(page, bench)
    await write(page, 'Why is the total of a receipt one cent off?')
    await ended(bench, 1)
    await expect(talk(page).getByRole('button', { name: /^Ran 4 commands/ })).toBeVisible()
    await picture('short')
    await write(page, 'And for refunds? Do the same there, please.')
    await strip(page).getByRole('radio', { name: /^Up/ }).check()
    await press(page, 'Answer').click()
    await ended(bench, 2)
    const line = talk(page).getByRole('button', { name: /^Ran 1\d commands/ })
    await expect(line).toBeAttached()
    await picture('long-ended')
    await page.reload()
    await choose(page, /one cent off/)
    await expect(line).toBeVisible()
    await picture('long')
    await line.click()
    await picture('long-open')
    await line.click()
    const code = talk(page).locator('.piece').filter({ hasText: 'Money' }).last()
    await code.scrollIntoViewIfNeeded()
    if (!isPhone) await code.hover()
    await picture('code')
    const find = talk(page).getByRole('search')
    if (isPhone) await more(page, /^Find in it/)
    else await page.keyboard.press('ControlOrMeta+F')
    await find.getByRole('textbox').fill('round')
    await expect(find.getByRole('status')).toHaveText(/^\d+ of \d+$/)
    await find.getByRole('textbox').press('Enter')
    await picture('find')
    await find.getByRole('textbox').press('Escape')
    await talk(page).getByText('The one test that still fails').click({ clickCount: 3 })
    const beside = talk(page).getByRole('group', { name: 'What you selected' })
    await expect(beside).toBeVisible()
    await picture('passage')
    await beside.getByRole('button', { name: 'Comment' }).click()
    await page.keyboard.type('Can it ask the one on this computer instead?')
    await picture('passage-comment')
    await page.keyboard.press('Enter')
    await expect(strip(page).getByRole('region', { name: 'What goes along' })).toContainText(
      'Can it',
    )
    await picture('passage-card')
    await write(page, 'Run everything once more.')
    await expect(talk(page).getByText('Now I run all tests.')).toBeVisible()
    await picture('works')
    bench.let('go')
    await ended(bench, 3)
    await page.waitForTimeout(5_500)
    await talk(page).getByRole('link', { name: 'src/receipt.ts' }).first().click()
    // The change is read and drawn in a panel of its own.
    await page.waitForTimeout(2_000)
    await picture('file')
    await page.close()
  } finally {
    await bench.close()
  }
}
await browser.close()

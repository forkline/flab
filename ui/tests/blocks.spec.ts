import type * as library from '@forkline/flab-tool'
import type { Block } from '@forkline/flab-tool'
import { expect, type Frame } from '@playwright/test'
import { test } from './pressing.ts'
import { openTry } from './try.ts'

/** The `try` tool puts these on its window. */
declare global {
  interface Window {
    blocks: typeof library
    // biome-ignore lint/suspicious/noExplicitAny: every test keeps another block here
    block: any
    said: unknown[]
  }
}

const said = (frame: Frame) => frame.evaluate(() => window.said)

/** Rows that every kind of block can show. */
const makeRows = `(count, from = 0) => Array.from({ length: count }, (_, n) => ({
  id: n + from, name: 'name ' + (n + from), title: 'title ' + (n + from), value: n + from,
  state: 'running', start: Date.UTC(2026, 11, 1) + (n + from) * 3600000, time: Date.UTC(2026, 11, 1 + n + from)
}))`

test('every block has the same shape', async ({ page }) => {
  const frame = await openTry(page)
  const found = await frame.evaluate((makeRows) => {
    const rows = new Function(`return ${makeRows}`)()(3)
    const { blocks } = window
    const data: Record<string, unknown> = {
      number: 4,
      status: 'waiting',
      text: 'Some *words*',
      log: 'one\ntwo',
      diff: 'diff --git a/a b/a\n@@ -1 +1 @@\n-one\n+two\n',
      form: { title: 'x' },
      stages: { visits: [{ stage: 'build', outcome: 'passed' }] },
      agents: [{ id: '1', title: 'Foreman', state: 'working' }],
    }
    const options: Record<string, object> = {
      table: { columns: ['name'] },
      form: { fields: [{ name: 'title' }] },
    }
    const names = [
      ...['table', 'list', 'board', 'number', 'bars', 'line', 'timeline'],
      ...['status', 'text', 'log', 'diff', 'form', 'stages', 'agents'],
    ]
    return names.map((name) => {
      const make = blocks[name as 'list'] as unknown as (
        place: Element,
        options?: object,
      ) => Block<unknown, object>
      const place = document.createElement('section')
      document.body.append(place)
      const block = make(place, { label: 'A label', ...options[name] })
      const states: (string | undefined)[] = [block.element.dataset.state]
      const step = (run: () => void) => {
        run()
        states.push(block.element.dataset.state)
      }
      step(() => block.show(data[name] ?? rows))
      step(() => block.show(undefined))
      step(() => block.show(data[name] ?? rows))
      // A refresh that fails leaves what was there.
      step(() => block.fail('What happened.', 'What to do.'))
      const alert = place.querySelector('[role=alert]')?.textContent
      const stays = (
        place.querySelector('.flab-block > :last-child') as HTMLElement
      ).checkVisibility()
      step(() => block.show(data[name] ?? rows))
      step(() => block.loading())
      step(() => block.change({ label: 'Another' }))
      const inside = block.element.parentElement === place
      block.remove()
      const left = place.innerHTML
      place.remove()
      return { name, states: states.join(' '), alert, stays, inside, left }
    })
  }, makeRows)
  const states = 'loading ready empty ready error ready loading loading'
  const alert = 'What happened. What to do.'
  expect(found).toEqual(
    found.map(({ name }) => ({ name, states, alert, stays: true, inside: true, left: '' })),
  )
})

test('data and options that make no sense are explained in the block', async ({ page }) => {
  const frame = await openTry(page)
  const messages = await frame.evaluate(() => {
    const { bars, board, diff, line, list, table } = window.blocks
    const all: [(place: Element) => { element: HTMLElement; show(data: never): void }, unknown][] =
      [
        [(place) => table(place, { columns: ['a'] }), { items: [] }],
        [(place) => list(place), 'text'],
        ...[
          ['state'],
          [],
          5,
          [{ where: { state: 'done' } }],
          [{ title: ' ' }],
          [{ title: 'Done', where: 'done' }],
          [{ title: 'Done', where: null }],
        ].map((columns): [(place: Element) => ReturnType<typeof board>, unknown] => [
          (place) => board(place, { columns: columns as never }),
          [{ state: 'done' }],
        ]),
        [(place) => board(place, { order: 'done' as never }), [{ state: 'done' }]],
        [(place) => line(place), [{ when: 1, value: 2 }]],
        [(place) => diff(place), 'no diff'],
        [
          (place) => bars(place),
          [
            { name: 'a', value: { amount: 1, currency: 'USD' } },
            { name: 'b', value: { amount: 1, currency: 'EUR' } },
          ],
        ],
      ]
    return all.map(([make, data]) => {
      const block = make(document.body)
      block.show(data as never)
      return block.element.querySelector('[role=alert]')?.textContent
    })
  })
  const lines = 'Its columns come from a field, or from a list of lines that each have a title.'
  const where = 'The `where` of a column says what fields have to be, as in a query.'
  const todo = 'Check the data and the options that this tool passes on.'
  expect(messages).toEqual([
    `This data can't be shown as table. It needs a list of rows. ${todo}`,
    `This data can't be shown as list. It needs a list of rows. ${todo}`,
    ...[lines, lines, lines, lines, lines, where, where].map(
      (why) => `This data can't be shown as board. ${why} ${todo}`,
    ),
    `This data can't be shown as board. The order is a list of values. ${todo}`,
    `This data can't be shown as line. No row has a time in "time". ${todo}`,
    `This data can't be shown as diff. It isn't the output of git diff. ${todo}`,
    `This data can't be shown as bars. Its amounts are in USD and EUR. Show one currency at a time. ${todo}`,
  ])
})

test('lines of a board with the same title are one column', async ({ page }) => {
  const frame = await openTry(page)
  const found = await frame.evaluate(() => {
    const columns = [
      { title: 'Open', where: { state: 'new' } },
      { title: 'Open', where: { state: 'waiting' } },
    ]
    const block = window.blocks.board(document.body, { columns, title: 'state' })
    block.show([{ state: 'new' }, { state: 'waiting' }])
    return [...block.element.querySelectorAll('h3')].map((heading) => heading.textContent)
  })
  expect(found).toEqual(['Open 2'])
})

test.describe('an update keeps your place', () => {
  test('in a table: scroll position, selection and focus', async ({ page }) => {
    const frame = await openTry(page)
    await frame.evaluate((makeRows) => {
      Object.assign(window, { rows: new Function(`return ${makeRows}`)() })
      window.block = window.blocks.table<{ id: number }>(document.body, {
        label: 'Runs',
        columns: ['name', 'value'],
        onSelect: ({ id }) => window.said.push(id),
      })
      // biome-ignore lint/suspicious/noExplicitAny: made above
      window.block.show((window as any).rows(10_000))
    }, makeRows)
    const table = frame.getByRole('grid', { name: 'Runs' })
    await expect(table).toHaveAttribute('aria-rowcount', '10001')
    await table.evaluate((element) => element.scrollTo(0, 44 * 5_000))
    await table.getByText('name 5003', { exact: true }).click()
    expect(await said(frame)).toEqual([5003])
    const at = () =>
      table.evaluate((element) => {
        const row = element.querySelector('[aria-selected=true]')
        return {
          top: Math.round(
            (row?.getBoundingClientRect().top ?? 0) - element.getBoundingClientRect().top,
          ),
          words: row?.textContent,
          focus: document.activeElement === element,
        }
      })
    const before = await at()
    expect(before).toMatchObject({ focus: true, words: 'name 50035,003' })
    // 100 new rows arrive above it.
    await frame.evaluate(() => {
      // biome-ignore lint/suspicious/noExplicitAny: made above
      const { rows } = window as any
      window.block.show([...rows(100, 20_000), ...rows(10_000)])
    })
    await expect(table).toHaveAttribute('aria-rowcount', '10101')
    expect(await at()).toEqual(before)
    // Nobody selected anything, so nothing is reported.
    expect(await said(frame)).toEqual([5003])
    // Another selection starts at the top.
    await frame.evaluate(() => {
      window.block.loading()
      // biome-ignore lint/suspicious/noExplicitAny: made above
      window.block.show((window as any).rows(500))
    })
    expect(await table.evaluate((element) => element.scrollTop)).toBe(0)
    await expect(table).toBeFocused()
  })

  test('in a list: the focus stays on its row, or goes to the next one', async ({ page }) => {
    const frame = await openTry(page)
    await frame.evaluate(() => {
      window.block = window.blocks.list<{ title: string }>(document.body, {
        label: 'Needs you',
        actions: [{ name: 'look', title: 'Look' }],
        onSelect: ({ title }) => window.said.push(title),
        onAction: (name, { title }) => window.said.push(`${name} ${title}`),
      })
      window.block.show(['a', 'b', 'c'].map((title) => ({ id: title, title })))
    })
    const list = frame.getByRole('list', { name: 'Needs you' })
    await list.getByRole('button', { name: 'Look: b' }).click()
    await list.getByRole('button', { name: 'b', exact: true }).click()
    expect(await said(frame)).toEqual(['look b', 'b'])
    const focused = () => frame.evaluate(() => document.activeElement?.textContent)
    await frame.evaluate(() =>
      window.block.show(['new', 'c', 'b', 'a'].map((title) => ({ id: title, title }))),
    )
    await expect(list.getByRole('listitem')).toHaveText(['newLook', 'cLook', 'bLook', 'aLook'])
    expect(await focused()).toBe('b')
    await expect(list.locator('[aria-current]')).toHaveText('b')
    await frame.evaluate(() =>
      window.block.show(['new', 'c', 'a'].map((title) => ({ id: title, title }))),
    )
    expect(await focused()).toBe('a')
  })

  test('in bars, a timeline and stages: selection and focus', async ({ page }) => {
    const frame = await openTry(page)
    const kept = await frame.evaluate((makeRows) => {
      const rows = new Function(`return ${makeRows}`)()
      const { bars, stages, timeline } = window.blocks
      const onSelect = () => {}
      const factory = {
        start: 'name 1',
        stages: { 'name 1': { next: 'name 2' }, 'name 2': { next: 'done' } },
      }
      const all: [Block<never, never>, unknown, unknown][] = [
        [bars(document.body, { onSelect }) as never, rows(5), rows(3)],
        [timeline(document.body, { onSelect }) as never, rows(5), rows(3)],
        [
          stages(document.body, { onSelect }) as never,
          factory,
          { ...factory, visits: [{ stage: 'name 1' }] },
        ],
      ]
      return all.map(([block, first, second]) => {
        block.show(first as never)
        const button = block.element.querySelectorAll('button')[1] as HTMLElement
        button.focus()
        button.click()
        block.show(second as never)
        const current = block.element.querySelector('[aria-current]')
        return document.activeElement === button && current === button
      })
    }, makeRows)
    expect(kept).toEqual([true, true, true])
  })

  test('in a form: what somebody typed', async ({ page }) => {
    const frame = await openTry(page)
    await frame.evaluate(() => {
      window.block = window.blocks.form(document.body, {
        fields: [{ name: 'title' }, { name: 'limit', type: 'number' }],
      })
      window.block.show({ title: 'Old', limit: 1 })
    })
    const title = frame.getByLabel('Title')
    await title.fill('Mine')
    await title.evaluate((input: HTMLInputElement) => input.setSelectionRange(2, 2))
    await frame.evaluate(() => window.block.show({ title: 'Theirs', limit: 7 }))
    await expect(title).toHaveValue('Mine')
    await expect(title).toBeFocused()
    await expect(frame.getByLabel('Limit')).toHaveValue('7')
    await page.keyboard.type('XX')
    await expect(title).toHaveValue('MiXXne')
  })

  test('in a diff: the same file at the same height', async ({ page }) => {
    const frame = await openTry(page)
    await frame.evaluate(() => {
      const file = (name: string, lines: number) =>
        `diff --git a/${name} b/${name}\n@@ -0,0 +1,${lines} @@\n${Array.from({ length: lines }, (_, n) => `+${name} ${n}`).join('\n')}\n`
      Object.assign(window, { file })
      window.block = window.blocks.diff(document.body)
      window.block.show(file('a', 300) + file('b', 300) + file('c', 300))
    })
    const diff = frame.getByRole('region', { name: 'Diff' })
    await diff.focus()
    await page.keyboard.press('n')
    await diff.evaluate((element) => element.scrollBy(0, 1_000))
    const top = () =>
      diff.evaluate((element) => {
        const { left, top } = element.getBoundingClientRect()
        const row = document.elementFromPoint(left + 200, top + 30)?.closest('.row')
        return row?.querySelector('.text')?.textContent
      })
    await expect.poll(top).toMatch(/^b \d+$/)
    const before = await top()
    await frame.evaluate(() => {
      // biome-ignore lint/suspicious/noExplicitAny: made above
      const { file } = window as any
      window.block.show(file('a', 500) + file('b', 300) + file('c', 300))
    })
    await expect.poll(top).toBe(before)
    await expect(diff).toBeFocused()
  })

  test('in text that is still being written: what is above stays the same', async ({ page }) => {
    const frame = await openTry(page)
    const same = await frame.evaluate(() => {
      const block = window.blocks.text(document.body)
      block.show('# One\n\nTwo\n\nThr')
      const before = [...(block.element.querySelector('.flab-words')?.children ?? [])]
      block.show('# One\n\nTwo\n\nThree **four**\n\nFive')
      const after = [...(block.element.querySelector('.flab-words')?.children ?? [])]
      return {
        count: after.length,
        same: before.filter((element) => after.includes(element)).length,
      }
    })
    expect(same).toEqual({ count: 4, same: 2 })
  })
})

test('a table can be used with the keyboard alone', async ({ page }) => {
  const frame = await openTry(page)
  await frame.evaluate((makeRows) => {
    window.block = window.blocks.table<{ id: number }>(document.body, {
      label: 'Runs',
      columns: ['name', 'value', { field: 'state', state: true }],
      onSelect: ({ id }) => window.said.push(id),
    })
    const rows = new Function(`return ${makeRows}`)()(1_000)
    rows[3].value = null
    window.block.show(rows)
  }, makeRows)
  const table = frame.getByRole('grid', { name: 'Runs' })
  await expect(table.getByRole('columnheader')).toHaveText(['Name', 'Value', 'State'])
  await expect(table.getByRole('row').nth(4).getByRole('gridcell').first()).toHaveText('unknown')
  await table.focus()
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('Enter')
  await page.keyboard.press('End')
  await page.keyboard.press('Enter')
  await page.keyboard.press('PageUp')
  await page.keyboard.press('Home')
  await page.keyboard.press(' ')
  const chosen = await said(frame)
  expect(chosen).toHaveLength(3)
  expect(chosen.slice(1)).toEqual([999, 0])
  const active = table.locator('[aria-selected=true]')
  await expect(active).toHaveAttribute('aria-rowindex', '2')
  await expect(table).toHaveAttribute(
    'aria-activedescendant',
    (await active.getAttribute('id')) ?? '',
  )

  // Sorting: the largest first, and what is unknown last, whichever way it goes.
  const header = table.getByRole('columnheader', { name: 'Value' })
  await header.getByRole('button').focus()
  await page.keyboard.press('Enter')
  await expect(header).toHaveAttribute('aria-sort', /ascending|descending/)
  const values = async () => {
    await table.evaluate((element) => element.scrollTo(0, 1e6))
    await expect(table.locator('[aria-rowindex="1001"]')).toContainText('unknown')
    await table.evaluate((element) => element.scrollTo(0, 0))
    return table.locator('[aria-rowindex="2"]').textContent()
  }
  const first = await values()
  await header.getByRole('button').focus()
  await page.keyboard.press('Enter')
  const second = await values()
  expect([first, second].toSorted()).toEqual(
    ['name 0' + '0Running', 'name 999' + '999Running'].map((w) => w.replace('Running', 'running')),
  )
})

test('charts say in words what they show, and can be read with the arrow keys', async ({
  page,
}) => {
  const frame = await openTry(page)
  await frame.evaluate(() => {
    const { bars, line, timeline } = window.blocks
    const usd = { format: 'money', currency: 'USD' } as const
    line(document.body, { label: 'Cost per day', group: 'factory', limit: 4, ...usd }).show([
      { time: '2026-12-20', factory: 'solo', value: 1 },
      { time: '2026-12-21', factory: 'solo', value: 4 },
      { time: '2026-12-22', factory: 'solo', value: 2.5 },
      { time: '2026-12-20', factory: 'feature', value: 3 },
      { time: '2026-12-22', factory: 'feature', value: 5 },
    ] as object[])
    bars(document.body, { label: 'Limits', limit: 'limit', ...usd }).show([
      { name: 'Build', value: 6, limit: 5 },
      { name: 'Review', value: null, limit: 5 },
    ] as object[])
    timeline(document.body, { label: 'Today', now: '2026-12-23T12:00' }).show([
      { title: 'Fix', start: '2026-12-23T09:00', end: '2026-12-23T09:30', state: 'done' },
      { title: 'Build', start: '2026-12-23T11:00', state: 'running' },
    ] as object[])
  })
  await expect(frame.getByRole('img')).toHaveAccessibleName(
    'Cost per day, 20 Dec 2026 to 22 Dec 2026. ' +
      'solo: lowest $1.00, highest $4.00, last $2.50. ' +
      'feature: lowest $3.00, highest $5.00, last $5.00, 1 unknown. Limit $4.00.',
  )
  await expect(frame.getByText('Dashed line: limit $4.00.')).toBeVisible()
  const slider = frame.getByRole('slider', { name: /Cost per day/ })
  await slider.focus()
  await page.keyboard.press('ArrowLeft')
  await expect(slider).toHaveAttribute('aria-valuetext', '21 Dec 2026: solo $4.00, feature unknown')
  await page.keyboard.press('Home')
  await expect(slider).toHaveAttribute('aria-valuetext', '20 Dec 2026: solo $1.00, feature $3.00')
  const words = (name: string) => frame.getByRole('list', { name }).getByRole('listitem')
  await expect(words('Limits')).toHaveText([
    /^Build\s*120%\s*\$6.00 of \$5.00, over the limit$/,
    /^Review\s*unknown\s*limit \$5.00$/,
  ])
  await expect(words('Today')).toHaveText([
    /Fix.*done.*09:00.*09:30.*30 min/,
    /Build.*running.*11:00.*1 h/,
  ])
})

test('data is never treated as HTML, whatever it holds', async ({ page }) => {
  const requests: string[] = []
  const frame = await openTry(page)
  page.on('request', (request) => requests.push(request.url()))
  const found = await frame.evaluate(() => {
    const bad = '<img src=x onerror="window.said.push(1)"><script>window.said.push(2)</script>'
    const long = 'x'.repeat(5_000)
    const right = 'שלום עולם مرحبا \u202e reversed'
    const { bars, board, diff, form, line, list, log, number } = window.blocks
    const { stages, status, table, text, timeline } = window.blocks
    const rows = [bad, long, right].map((words, n) => ({
      id: words,
      name: words,
      title: words,
      note: words,
      state: words,
      value: n,
      start: n * 1e6,
      time: n * 1e9,
      __proto__: null,
    }))
    const label = bad
    const place = document.body
    const field = { field: 'state', state: true, title: bad }
    table(place, { label, columns: ['name', field], onSelect() {} }).show(rows)
    list(place, { label, onSelect() {}, actions: [{ name: 'x', title: bad }] }).show(rows)
    const cards = { columns: 'name', order: [bad, 'x'], actions: [{ name: 'x', title: bad }] }
    board(place, { label, ...cards, onSelect() {} }).show(rows)
    number(place, { label, before: bad }).show({ value: 1, before: 2, note: bad })
    bars(place, { label, group: 'name', note: 'note' }).show(rows)
    line(place, { label, group: 'name' }).show(rows)
    timeline(place, { label }).show(rows)
    status(place, { label }).show(bad)
    text(place, { label, onLink() {} }).show(
      `${bad}\n\n${bad} inline ![${bad}](https://example.org/x.png) [y](javascript:alert(1)) \`${bad}\`\n\n${long}\n\n${right}`,
    )
    log(place, { label }).show([bad, long, right])
    diff(place, { label }).show(`diff --git a/${bad} b/${bad}\n@@ -1 +1 @@\n+${bad}\n+${long}\n`)
    form(place, { label, submit: bad, fields: [{ name: bad, hint: bad }] }).show({ [bad]: bad })
    stages(place, { label }).show({
      stages: { [bad]: { worker: bad, checks: [bad], next: { [bad]: long } }, [long]: {} },
      visits: [{ stage: bad, outcome: bad }],
    } as never)
    stages(place, { label }).show({ visits: rows.map(({ name }) => ({ stage: name })) })
    window.blocks.agents(place, { label, onSelect() {} }).show([
      { id: bad, title: bad, state: 'asking', asks: long, place: bad },
      { id: long, parent: bad, title: long, state: bad as never, doing: right },
    ])
    return {
      blocks: document.querySelectorAll('[data-state=ready]').length,
      made: document.body.querySelectorAll('.flab-block :is(img, script, iframe, style, [onerror])')
        .length,
      links: [...document.querySelectorAll('a')].map((link) => link.getAttribute('href')),
      wide: document.documentElement.scrollWidth - document.documentElement.clientWidth,
    }
  })
  expect(found.blocks).toBe(15)
  expect(found.made).toBe(0)
  expect(found.links.filter((href) => href?.startsWith('javascript'))).toEqual([])
  expect(found.wide).toBe(0)
  await page.waitForTimeout(200)
  expect(await said(frame)).toEqual([])
  expect(requests).toEqual([])
})

test('text shows where a link leads, unless its words already do', async ({ page }) => {
  const frame = await openTry(page)
  const read = (source: string, options = {}) =>
    frame.evaluate(
      ([source, options]) => {
        const block = window.blocks.text(document.body, options as object)
        block.show(source as string)
        const words = block.element.querySelector('.flab-words')?.textContent
        block.remove()
        return words
      },
      [source, options],
    )
  expect(await read('[the bank](https://bank.example)')).toBe('the bank (https://bank.example/)')
  expect(await read('<https://bank.example>')).toBe('https://bank.example')
  expect(await read('[https://bank.example](https://evil.example)')).toBe(
    'https://bank.example (https://evil.example/)',
  )
  expect(await read('![a chart](https://x.example/a.png)')).toContain('https://x.example/a.png')
  // An address that only looks like another one is shown as the browser would send it.
  expect(await read('[x](https://bаnk.example)')).not.toContain('bаnk')
  await frame.evaluate(() => {
    const onLink = (target: string) => window.said.push(target)
    window.blocks
      .text(document.body, { onLink })
      .show('[go](https://a.example/b) [no](javascript:1)')
  })
  await frame.getByRole('link', { name: 'go' }).click()
  await expect(frame.getByRole('link')).toHaveCount(1)
  expect(await said(frame)).toEqual(['https://a.example/b'])
})

test('a log reads pieces, colours and control codes as a terminal would', async ({ page }) => {
  const frame = await openTry(page)
  await frame.evaluate(() => {
    window.block = window.blocks.log(document.body, { label: 'Output' })
    const { block } = window
    block.add('running 3 te')
    block.add('sts\r\n\x1b[3')
    block.add('1mfailed\x1b[0m\x1b]0;a title\x07 \x1b[2K10%\r')
    block.add('100%\nbell\x07 null\x00 ')
    block.add('\u202eright to left\n')
  })
  const lines = frame.getByRole('log', { name: 'Output' })
  await expect(lines).toBeVisible()
  const words = async () =>
    (await lines.locator('.flab-rows').innerText()).split('\n').filter(Boolean)
  await expect.poll(async () => (await words()).length).toBe(3)
  const [first, second, third] = await words()
  expect(first).toBe('running 3 tests')
  expect(second).toContain('100%')
  expect(second).not.toMatch(/\[31m|a title/)
  // biome-ignore lint/suspicious/noControlCharactersInRegex: that is what must not be there
  expect(third).not.toMatch(/[\x00-\x08\u202e]/)
  expect(third).toContain('right to left')
})

test('a log follows its end until you scroll up, and forgets the oldest lines', async ({
  page,
}) => {
  const frame = await openTry(page)
  await frame.evaluate(() => {
    window.block = window.blocks.log(document.body, { label: 'Output', keep: 1_000 })
    window.block.add(Array.from({ length: 900 }, (_, n) => `line ${n}`))
  })
  const log = frame.getByRole('log')
  const add = (from: number, count: number) =>
    frame.evaluate(
      ([from, count]) =>
        window.block.add(
          Array.from({ length: count as number }, (_, n) => `line ${n + (from as number)}`),
        ),
      [from, count],
    )
  await expect(log.getByText('line 899', { exact: true })).toBeInViewport()
  await add(900, 50)
  await expect(log.getByText('line 949', { exact: true })).toBeInViewport()
  await log.focus()
  // A key scrolls little by little, and on a busy computer that can take long.
  for (let n = 0; n < 2; n++) {
    await log.evaluate((element) => {
      Object.assign(window, {
        scrolled: new Promise((resolve) =>
          element.addEventListener('scrollend', resolve, { once: true }),
        ),
      })
    })
    await page.keyboard.press('PageUp')
    await frame.evaluate(() => (window as unknown as { scrolled: Promise<unknown> }).scrolled)
  }
  const top = () =>
    log.evaluate((element) => {
      const { left, top } = element.getBoundingClientRect()
      return document.elementFromPoint(left + 40, top + 40)?.textContent
    })
  const before = await top()
  // 200 more, of which 150 push out the oldest.
  await add(950, 200)
  await page.waitForTimeout(100)
  expect(await top()).toBe(before)
  await expect(frame.getByText(/150 (older |earlier )?lines/)).toBeVisible()
  await frame.getByRole('button', { name: /new/ }).click()
  await expect(log.getByText('line 1149', { exact: true })).toBeInViewport()
  await expect(log).toBeFocused()
})

test('a form says what is wrong next to the field, and waits for an answer', async ({ page }) => {
  const frame = await openTry(page)
  await frame.evaluate(() => {
    window.blocks
      .form(document.body, {
        label: 'New panel',
        submit: 'Add',
        fields: [
          { name: 'title', required: true, hint: 'The words above it' },
          { name: 'limit', type: 'number', min: 1, max: 9 },
          { name: 'show', type: 'choice', options: ['bars', { value: 't', label: 'Table' }] },
          { name: 'follow', type: 'yes or no' },
        ],
        async onSubmit(values) {
          window.said.push(values)
          await new Promise((resolve) => setTimeout(resolve, 100))
          if (values.title === 'Taken') return { title: 'Another panel has this title.' }
        },
      })
      .show({ limit: 20 })
  })
  const form = frame.getByRole('form', { name: 'New panel' })
  const title = form.getByRole('textbox', { name: /Title/ })
  await title.focus()
  // Enter sends it, although a form can't submit inside a sandbox.
  await page.keyboard.press('Enter')
  await expect(title).toHaveAttribute('aria-invalid', 'true')
  await expect(title).toBeFocused()
  await expect(title).toHaveAccessibleDescription(/The words above it.+/)
  const limit = form.getByRole('textbox', { name: 'Limit' })
  await expect(limit).toHaveAttribute('aria-invalid', 'true')
  expect(await said(frame)).toEqual([])
  await title.fill('Taken')
  await limit.fill('3')
  await form.getByRole('combobox', { name: 'Show' }).selectOption('Table')
  await form.getByRole('checkbox', { name: 'Follow' }).check()
  const add = form.getByRole('button', { name: 'Add' })
  await add.click()
  await add.dispatchEvent('click')
  await expect(title).toHaveAccessibleDescription(/Another panel has this title/)
  expect(await said(frame)).toEqual([{ title: 'Taken', limit: 3, show: 't', follow: true }])
})

test('stages say in words where work goes, and which way a run took', async ({ page }) => {
  const frame = await openTry(page)
  await frame.evaluate(() => {
    window.block = window.blocks.stages(document.body, {
      label: 'feature',
      onSelect: (stage, visit) => window.said.push([stage, visit]),
    })
    window.block.show({
      start: 'build',
      stages: {
        ship: { ask: 'Accept?', next: { accept: 'done', reject: 'build' } },
        build: { worker: 'builder', next: { passed: 'review', failed: 'build' } },
        review: { worker: 'reviewer', next: { approved: 'ship', changes: 'build' } },
      },
      visits: [
        { stage: 'build', outcome: 'failed' },
        { stage: 'build', outcome: 'passed', refused: ['Bash: rm -rf \u202ebuild', 'WebFetch'] },
        { stage: 'review' },
      ],
    })
  })
  const list = frame.getByRole('list', { name: 'feature' })
  // In the order that work moves, not in the order of the file.
  await expect(list.getByRole('listitem')).toHaveText([
    /build.*builder.*passed.*2 visits.*passed: on to review.*failed: again/,
    /review.*reviewer.*approved: on to ship.*changes: back to build/,
    /ship.*Accept\?.*Not reached.*accept: on to done.*reject: back to build/,
    /done/,
  ])
  // What the engine wasn't allowed opens below, also on a phone and with the keyboard.
  await expect(list.getByText('2 refused')).toBeVisible()
  await page.setViewportSize({ width: 390, height: 844 })
  // The page changes to what a phone shows a moment later. An element of the tool that is focused
  // before doesn't get the keyboard now and then.
  await expect(page.getByRole('group', { name: 'Panels' })).toBeVisible()
  const refused = frame.getByText('2 refused in build')
  await expect(frame.getByText('WebFetch')).toBeHidden()
  await refused.focus()
  await page.keyboard.press('Enter')
  await expect(frame.getByText('Bash: rm -rf ⟨202E⟩build')).toBeVisible()
  await expect(frame.getByText('WebFetch')).toBeVisible()
  await frame.getByText('WebFetch').scrollIntoViewIfNeeded()
  await page.screenshot({ path: test.info().outputPath('refused.png') })
  // New data leaves it open.
  await frame.evaluate(() => window.block.change({ label: 'feature' }))
  await expect(frame.getByText('WebFetch')).toBeVisible()
  await list.getByRole('button', { name: /^build/ }).focus()
  await page.keyboard.press('Tab')
  await page.keyboard.press('Enter')
  expect(await said(frame)).toEqual([['review', 2]])
  await expect(list.locator('[aria-current=step]')).toContainText('review')
})

test('the buttons of a list share a column, unless it is too long to draw as one', async ({
  page,
}) => {
  const frame = await openTry(page)
  await frame.evaluate(() => {
    document.body.style.width = '1000px'
    window.block = window.blocks.list(document.body, {
      label: 'Requests',
      actions: [{ name: 'look', title: 'Look' }],
    })
  })
  const show = (count: number) =>
    frame.evaluate(
      (count) =>
        window.block.show(
          Array.from({ length: count }, (_, id) => ({ id, title: `Request ${id}` })),
        ),
      count,
    )
  const list = frame.getByRole('list', { name: 'Requests' })
  await show(100)
  await expect(list).toHaveCSS('display', 'grid')
  await show(101)
  await expect(list).toHaveCSS('display', 'block')
  await expect(list.getByRole('listitem').first()).toHaveCSS('content-visibility', 'auto')
})

test('the ring around a block that scrolls lies outside it', async ({ page }) => {
  const frame = await openTry(page)
  await frame.evaluate(() =>
    window.blocks.diff(document.body).show('diff --git a/a b/a\n@@ -0,0 +1 @@\n+x\n'),
  )
  const diff = frame.getByRole('region', { name: 'Diff' })
  await page.keyboard.press('Tab')
  await diff.focus()
  await expect(diff).toBeFocused()
  // Rows with a colour would cover it inside.
  await expect(diff).toHaveCSS('outline-offset', '0px')
  await expect(diff).toHaveCSS('outline-style', 'solid')
})

test.describe('a button stays the action that it was', () => {
  type Row = { id?: string; title: string; makes?: boolean; checks?: boolean }
  const both = { id: 'a', title: 'A request', makes: true, checks: true }
  const without = { ...both, makes: false }

  /** A list or a board with the two buttons of a ticket. */
  async function make(frame: Frame, name: 'list' | 'board', selectable = true) {
    await frame.evaluate(
      ([name, selectable, row]) => {
        const block = window.blocks[name as 'list']<Row>(document.body, {
          label: 'Requests',
          actions: [
            { name: 'work', title: 'Make a work item', when: 'makes' },
            { name: 'check', title: 'Check it here', when: 'checks' },
          ],
          ...(selectable && { onSelect: ({ title }: Row) => window.said.push(title) }),
          onAction: (action: string) => window.said.push(action),
        })
        window.block = block
        block.show([row as Row])
      },
      [name, selectable, both] as const,
    )
  }
  const show = (frame: Frame, ...rows: Row[]) =>
    frame.evaluate((rows) => window.block.show(rows), rows)
  const button = (frame: Frame, name: string) =>
    frame.getByRole('button', { name: new RegExp(`^${name}:`) })

  for (const name of ['list', 'board'] as const) {
    test(`with the keyboard, in a ${name}`, async ({ page }) => {
      const frame = await openTry(page)
      await make(frame, name)
      const check = button(frame, 'Check it here')
      await check.focus()
      // The other one goes and comes back beside it.
      for (const row of [without, both]) {
        await show(frame, row)
        await expect(check).toBeFocused()
      }
      await page.keyboard.press('Enter')
      expect(await said(frame)).toEqual(['check'])
      // The one with the keyboard goes.
      await button(frame, 'Make a work item').focus()
      await show(frame, without)
      await expect(frame.getByRole('button', { name: /^A request/ })).toBeFocused()
      await page.keyboard.press('Enter')
      expect(await said(frame)).toEqual(['check', 'A request'])
    })

    test(`with a pointer, in a ${name}`, async ({ page }) => {
      const frame = await openTry(page)
      await make(frame, name)
      await button(frame, 'Make a work item').hover()
      await page.mouse.down()
      await show(frame, without)
      await page.mouse.up()
      expect(await said(frame)).toEqual([])
    })
  }

  test('also where a row can’t be selected', async ({ page }) => {
    const frame = await openTry(page)
    await make(frame, 'list', false)
    await button(frame, 'Make a work item').focus()
    await show(frame, without)
    await page.keyboard.press('Enter')
    // And when its row goes, the next one gets the keyboard, not the button on it.
    await button(frame, 'Check it here').focus()
    await show(frame, { ...both, id: 'b', title: 'Another' })
    await page.keyboard.press('Enter')
    expect(await said(frame)).toEqual([])
    await expect(frame.getByRole('listitem').locator('.flab-item')).toBeFocused()
  })

  test('also where rows are only told apart by their places', async ({ page }) => {
    const frame = await openTry(page)
    await make(frame, 'list')
    await show(frame, { title: 'One', checks: true })
    await button(frame, 'Check it here').focus()
    await show(frame, { title: 'Two', checks: true }, { title: 'One', checks: true })
    await page.keyboard.press('Enter')
    expect(await said(frame)).toEqual(['Two'])
  })

  test('a press on a row of a table selects only the row that it began on', async ({ page }) => {
    const frame = await openTry(page)
    await frame.evaluate((makeRows) => {
      Object.assign(window, { rows: new Function(`return ${makeRows}`)() })
      window.block = window.blocks.table<{ id: number }>(document.body, {
        columns: ['name'],
        onSelect: ({ id }) => window.said.push(id),
      })
      // biome-ignore lint/suspicious/noExplicitAny: made above
      window.block.show((window as any).rows(5))
    }, makeRows)
    await frame.getByText('name 2', { exact: true }).hover()
    await page.mouse.down()
    // biome-ignore lint/suspicious/noExplicitAny: made above
    await frame.evaluate(() => window.block.show((window as any).rows(6, -1)))
    await page.mouse.up()
    expect(await said(frame)).toEqual([])
    await frame.getByText('name 2', { exact: true }).click()
    expect(await said(frame)).toEqual([2])
  })

  test('a sorting button of a table stays while a press is on it', async ({ page }) => {
    const frame = await openTry(page)
    await frame.evaluate((makeRows) => {
      Object.assign(window, { rows: new Function(`return ${makeRows}`)() })
      window.block = window.blocks.table(document.body, { columns: ['name'] })
      // biome-ignore lint/suspicious/noExplicitAny: made above
      window.block.show((window as any).rows(3))
    }, makeRows)
    await frame.getByRole('button', { name: 'Name' }).hover()
    await page.mouse.down()
    // biome-ignore lint/suspicious/noExplicitAny: made above
    await frame.evaluate(() => window.block.show((window as any).rows(4)))
    await page.mouse.up()
    await expect(frame.getByRole('columnheader')).toHaveAttribute('aria-sort', 'ascending')
  })

  test('a file of a diff keeps its button, and a gone one passes it on to no other', async ({
    page,
  }) => {
    const frame = await openTry(page)
    await frame.evaluate(() => {
      // Room for the list of files.
      document.body.style.width = '900px'
      window.block = window.blocks.diff(document.body)
    })
    const show = (...names: string[]) =>
      frame.evaluate((names) => {
        window.block.show(
          names.map((name) => `diff --git a/${name} b/${name}\n@@ -0,0 +1 @@\n+${name}\n`).join(''),
        )
      }, names)
    await show('b', 'c')
    const file = (name: string) => frame.getByRole('button', { name: new RegExp(`^${name}`) })
    await file('b').focus()
    await show('a', 'b', 'c')
    await expect(file('b')).toBeFocused()
    await show('a', 'c')
    await expect(frame.getByRole('region', { name: 'Diff' })).toBeFocused()
  })
})

test.describe('a board', () => {
  // The other tools of the workspace leave room for more than one column.
  test.use({ viewport: { width: 2400, height: 820 } })

  /** What is in each column: its name, its count, and the cards that are drawn. */
  const columns = (frame: Frame) =>
    frame.evaluate(() =>
      [...document.querySelectorAll('.flab-column')].map((column) => {
        const cards = [...column.querySelectorAll('li')].map((card) => card.textContent)
        return `${column.querySelector('h3')?.textContent}: ${cards.join(', ')}`
      }),
    )
  const focused = (frame: Frame) => frame.evaluate(() => document.activeElement?.textContent)

  /** Shows cards such as `a:open`, where a card without a state has no colon. */
  const show = (frame: Frame, cards: string) =>
    frame.evaluate((cards) => {
      const rows = cards.split(' ').map((card) => {
        const [title, state] = card.split(':')
        return { id: title, title, state }
      })
      window.block.show(rows)
    }, cards)

  const make = (frame: Frame, options: object = {}) =>
    frame.evaluate((options) => {
      window.block = window.blocks.board<{ title: string }>(document.body, {
        label: 'Work',
        order: ['open', 'busy', 'closed'],
        onSelect: ({ title }) => window.said.push(title),
        onAction: (name, { title }) => window.said.push(`${name} ${title}`),
        ...options,
      })
    }, options)

  test('has the columns in order, and loses no card', async ({ page }) => {
    const frame = await openTry(page)
    await make(frame)
    await show(frame, 'a:open b c:v10 d:closed e:v9 f:open')
    expect(await columns(frame)).toEqual([
      'open 2: a, f',
      'busy 0: ',
      'closed 1: d',
      'v9 1: e',
      'v10 1: c',
      'unknown 1: b',
    ])
    await expect(frame.getByRole('list', { name: 'open 2' }).getByRole('listitem')).toHaveCount(2)
    await expect(frame.getByText('Nothing here.')).toHaveCount(1)
    // Those that nobody named are gone with their last card.
    await show(frame, 'a:busy b:unknown')
    expect(await columns(frame)).toEqual(['open 0: ', 'busy 1: a', 'closed 0: ', 'unknown 1: b'])
    await frame.evaluate(() => window.block.change({ columns: 'title', order: undefined }))
    expect(await columns(frame)).toEqual(['a 1: abusy', 'b 1: bunknown'])
  })

  test('draws 100 cards in a column, and says how many more there are', async ({ page }) => {
    const frame = await openTry(page)
    await make(frame)
    await frame.evaluate((makeRows) => {
      window.block.show(new Function(`return ${makeRows}`)()(1_234))
    }, makeRows)
    const running = frame.getByRole('list', { name: 'running 1,234' })
    await expect(running.getByRole('listitem')).toHaveCount(100)
    await expect(frame.getByText('And 1,134 more. These are the first 100.')).toBeVisible()
  })

  test('can be used with the keyboard alone', async ({ page }) => {
    const frame = await openTry(page)
    await make(frame, { actions: [{ name: 'look', title: 'Look' }] })
    await show(frame, 'a:open b:open c:open d:closed e:v9 f:v9')
    const press = async (...keys: string[]) => {
      for (const key of keys) await page.keyboard.press(key)
      return focused(frame)
    }
    await frame.getByRole('button', { name: 'a', exact: true }).focus()
    expect(await press('ArrowDown', 'ArrowDown')).toBe('c')
    // At the end it stays, and an empty column is passed over.
    expect(await press('ArrowDown')).toBe('c')
    expect(await press('ArrowRight')).toBe('d')
    expect(await press('ArrowRight', 'End')).toBe('f')
    expect(await press('ArrowRight')).toBe('f')
    expect(await press('Home')).toBe('e')
    expect(await said(frame)).toEqual([])
    expect(await press('Enter')).toBe('e')
    // Only one card of a column is on the way of Tab, with its buttons.
    expect(await press('Tab')).toBe('Look')
    expect(await press('Enter')).toBe('Look')
    expect(await said(frame)).toEqual(['e', 'look e'])
    await expect(frame.locator('[aria-current]')).toHaveText('e')
    expect(await press('Shift+Tab', 'Shift+Tab')).toBe('Look')
    expect(await press('Shift+Tab')).toBe('d')
    expect(await press('Shift+Tab', 'Shift+Tab')).toBe('c')
  })

  test('without a selection, its cards can still be read with the keyboard', async ({ page }) => {
    const frame = await openTry(page)
    await make(frame, { onSelect: undefined })
    await show(frame, 'a:open b:open')
    await page.locator('iframe[title="Try"]').focus()
    await page.keyboard.press('Tab')
    expect(await focused(frame)).toBe('a')
    await page.keyboard.press('ArrowDown')
    expect(await focused(frame)).toBe('b')
  })

  test('an update keeps the focus, the selection and the place', async ({ page }) => {
    const frame = await openTry(page)
    await make(frame)
    const many = Array.from({ length: 60 }, (_, n) => `n${n}:open`).join(' ')
    await show(frame, `${many} x:open y:open z:closed`)
    await frame.getByRole('button', { name: 'x', exact: true }).click()
    const top = () => frame.evaluate(() => document.querySelector('.flab-scroller')?.scrollTop)
    const before = await top()
    expect(before).toBeGreaterThan(500)
    await show(frame, `${many} x:open y:open z:closed new:closed`)
    expect(await top()).toBe(before)
    expect(await focused(frame)).toBe('x')
    // The card moves to another column, and to one that is new.
    for (const state of ['busy', 'elsewhere']) {
      await show(frame, `${many} x:${state} y:open z:closed`)
      expect(await focused(frame)).toBe('x')
      await expect(frame.locator('[aria-current]')).toHaveText('x')
    }
    expect(await said(frame)).toEqual(['x'])
    // The card with the focus is gone, and then its column too.
    await show(frame, 'a:open b:elsewhere c:elsewhere')
    expect(await focused(frame)).toBe('b')
    await show(frame, 'a:open')
    expect(await focused(frame)).toBe('a')
    await frame.evaluate(() => window.block.loading())
    await show(frame, 'c:closed')
    expect(await focused(frame)).toBe('c')
  })

  for (const width of [1360, 1920, 390]) {
    test(`has its cards in sight at ${width} px, whatever is empty before them`, async ({
      page,
    }) => {
      await page.setViewportSize({ width, height: 820 })
      const frame = await openTry(page)
      const empty = ['an agent asks', 'agents at work', 'merge or close', 'to review']
      await make(frame, { order: [...empty, 'never answered', 'to answer', 'waits for them'] })
      const look = () =>
        frame.evaluate(() => {
          const scroller = document.querySelector('.flab-scroller') as HTMLElement
          const room = scroller.getBoundingClientRect()
          const sides = (element: Element) => {
            const { left, right, width } = element.getBoundingClientRect()
            return { width, inSight: left >= room.left - 1 && right <= room.right + 1 }
          }
          const columns = [...document.querySelectorAll('.flab-column')]
          return {
            beside: getComputedStyle(scroller).display === 'flex',
            columns: columns.map((column) => ({
              ...sides(column),
              needs: (column.querySelector('h3') as HTMLElement).scrollWidth,
              cards: column.querySelectorAll('li').length,
            })),
            cards: [...document.querySelectorAll('li')]
              .filter((card) => card.checkVisibility())
              .map((card) => sides(card).inSight),
          }
        })
      await frame.evaluate(() => {
        const row = (title: string, state: string) => ({ id: title, title, state })
        window.block.show([row('a', 'never answered'), row('b', 'never answered')])
      })
      const { beside, columns, cards } = await look()
      expect(cards).toEqual([true, true])
      if (!beside) return
      const filled = columns.filter((column) => column.cards > 0)
      expect(filled.map(({ inSight }) => inSight)).toEqual([true])
      for (const column of columns.filter((column) => column.cards === 0)) {
        // The room of its name, or of "Nothing here." below it, and never that of a card.
        expect(column.width).toBeLessThan(filled[0]?.width ?? 0)
        expect(Math.floor(column.width)).toBeLessThanOrEqual(Math.max(column.needs, 110))
      }

      // News don't move what somebody scrolled to.
      await frame.evaluate(() => document.querySelector('.flab-scroller')?.scrollTo(0, 0))
      await frame.evaluate(() => {
        const row = (title: string, state: string) => ({ id: title, title, state })
        window.block.show([row('a', 'never answered'), row('c', 'waits for them')])
      })
      const left = () => frame.evaluate(() => document.querySelector('.flab-scroller')?.scrollLeft)
      expect(await left()).toBe(0)
    })
  }

  test('shows one column at a time where it is narrow', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 })
    const frame = await openTry(page)
    await make(frame)
    await show(frame, 'a:busy b:busy c:closed')
    const tabs = frame.getByRole('group', { name: 'Columns' }).getByRole('button')
    await expect(tabs).toHaveText(['open 0', 'busy 2', 'closed 1'])
    const seen = () =>
      frame.evaluate(() =>
        [...document.querySelectorAll('li')]
          .filter((card) => card.checkVisibility())
          .map((card) => card.textContent)
          .join(' '),
      )
    // The first one with something in it.
    expect(await seen()).toBe('a b')
    await tabs.nth(2).click()
    expect(await seen()).toBe('c')
    await page.keyboard.press('Tab')
    expect(await focused(frame)).toBe('c')
    await page.keyboard.press('ArrowLeft')
    expect(await focused(frame)).toBe('a')
    await expect(tabs.nth(1)).toHaveAttribute('aria-pressed', 'true')
    // An update leaves the column, and follows the card with the focus.
    await show(frame, 'a:busy b:busy c:closed d:open')
    expect(await seen()).toBe('a b')
    await show(frame, 'a:closed b:busy c:closed d:open')
    expect(await seen()).toBe('a c')
    expect(await focused(frame)).toBe('a')
    await tabs.nth(0).click()
    await show(frame, 'a:closed b:busy')
    expect(await seen()).toBe('')
    await expect(frame.getByText('Nothing here.').first()).toBeVisible()
  })
})

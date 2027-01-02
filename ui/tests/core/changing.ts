/** What an engine changes in a small shop, for the tests and the pictures of a change. */
import type { Page } from '@playwright/test'
import { tool } from '../flab.ts'
import type { Bench, Options, Step } from './bench.ts'

/** The tool that shows it. */
export const change = (page: Page) => tool(page, 'Change')

const file = (name: string, text: string): Step => ({
  run: `mkdir -p "$(dirname '${name}')" && cat > '${name}' <<'END'\n${text}END`,
})

const cart = (rounds: boolean) => `import { money } from './money.js'

/** Everything that somebody wants to buy. */
export class Cart {
  constructor(currency = 'EUR') {
    this.currency = currency
    this.lines = []
  }

  add(product, count = 1) {
    const line = this.lines.find((one) => one.product.id === product.id)
    if (line) line.count += count
    else this.lines.push({ product, count })
    return this
  }

  remove(product) {
    this.lines = this.lines.filter((one) => one.product.id !== product.id)
    return this
  }

  get isEmpty() {
    return this.lines.length === 0
  }

  total(discount = 0) {
${
  rounds
    ? `    // Rounded once, at the end. The sum of rounded lines can be a cent off.
    const sum = this.lines.reduce((all, { product, count }) => all + product.price * count, 0)
    return money(Math.round(sum * (1 - discount)), this.currency)
`
    : `    const sum = this.lines.reduce((all, { product, count }) => all + Math.round(product.price * count), 0)
    return money(sum * (1 - discount), this.currency)
`
}  }
}
`

const readme = `# Shop

Run \`npm test\` before you commit.
`

const tests = `import assert from 'node:assert/strict'
import test from 'node:test'
import { Cart } from './cart.js'

test('the total is rounded once', () => {
  const cart = new Cart().add({ id: 1, price: 33.4 }, 3).add({ id: 2, price: 0.4 })
  assert.equal(cart.total(), '€1.01')
})
`

/** The shop as it was before. */
export function fill(bench: Bench) {
  bench.write('shop/src/cart.js', cart(false))
  bench.write('shop/README.md', readme)
  bench.write('shop/src/old-total.js', "export const total = () => 'nobody uses this'\n")
  return bench.commit('shop')
}

/** Two turns: the total, and then what belongs to it. */
export const talk: NonNullable<Options['talk']> = [
  [
    file('src/cart.js', cart(true)),
    file('src/cart.test.js', tests),
    { say: 'The total is rounded once now, at the end. I added a test that failed before.' },
  ],
  [
    file(
      'README.md',
      `${readme}\n## Money\n\nA total is rounded once, after everything is added up.\n`,
    ),
    { run: 'rm src/old-total.js' },
    { say: 'The README says it now, and the old total is gone.' },
  ],
]

/** So many new lines, in files of this many. */
export const large = (lines: number, each = 1_000): Step => ({
  run: `mkdir -p src/rates && for f in $(seq -w ${lines / each}); do seq ${each} | sed "s|.*|export const rate\${f}_& = { id: &, name: 'Rate &', percent: 0.0& } // from the table|" > src/rates/table-$f.js; done`,
})

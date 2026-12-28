import { tick } from 'svelte'

/**
 * The keyboard goes into the field that something is wrong with, and all of it comes into view: a
 * browser only looks at the box, so what is said below it could stay under the edge.
 */
export async function leadTo(id: string) {
  await tick()
  const field = document.getElementById(id)
  field?.focus({ preventScroll: true })
  ;(field?.closest('.field') ?? field)?.scrollIntoView({ block: 'nearest' })
}

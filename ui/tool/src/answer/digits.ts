/**
 * How many digits after the point the percentages of one block need: more than none only where two
 * different values would otherwise look the same, such as 81.5% and 81.9%.
 */
export function digits(values: readonly unknown[]) {
  const all = [...new Set(values.filter((value) => typeof value === 'number'))]
  let decimals = 0
  const looks = (value: number) => (value * 100).toFixed(decimals)
  while (decimals < 2 && new Set(all.map(looks)).size < all.length) decimals++
  return decimals
}

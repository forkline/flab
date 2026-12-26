/** Contrast between two colours, as in WCAG 2.2. Colours are [red, green, blue, opacity]. */
export type Color = [number, number, number, number]

export function parseHex(hex: string): Color {
  const [red = 0, green = 0, blue = 0, alpha = 255] = (hex.slice(1).match(/../g) ?? []).map(
    (part) => Number.parseInt(part, 16),
  )
  return [red, green, blue, alpha / 255]
}

/** What you see when `top` lies on the solid colour `below`. */
export function over(top: Color, below: Color): Color {
  const mix = (index: 0 | 1 | 2) => top[index] * top[3] + below[index] * (1 - top[3])
  return [mix(0), mix(1), mix(2), 1]
}

const linear = (value: number) => {
  const part = value / 255
  return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4
}

function luminance([red, green, blue]: Color) {
  return 0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
}

export function contrast(text: Color, background: Color) {
  const one = luminance(over(text, background))
  const other = luminance(background)
  return (Math.max(one, other) + 0.05) / (Math.min(one, other) + 0.05)
}

/** How a colour looks to people who see no red or no green, after Machado, Oliveira and Fernandes. */
const sight = {
  normal: [1, 0, 0, 0, 1, 0, 0, 0, 1],
  'no red': [
    0.152286, 1.052583, -0.204868, 0.114503, 0.786281, 0.099216, -0.003882, -0.048116, 1.051998,
  ],
  'no green': [
    0.367322, 0.860646, -0.227968, 0.280085, 0.672501, 0.047413, -0.01182, 0.04294, 0.968881,
  ],
}
export type Sight = keyof typeof sight
export const sights = Object.keys(sight) as Sight[]

/** How different two colours look, as 100 times the distance in OKLab. 2 is barely visible. */
export function difference(one: Color, other: Color, by: Sight = 'normal') {
  const [a, b] = [oklab(one, by), oklab(other, by)]
  return 100 * Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2])
}

function oklab([red, green, blue]: Color, by: Sight): [number, number, number] {
  const times = (m: number[], v: number[]) =>
    [0, 3, 6].map((row) => v.reduce((sum, part, at) => sum + part * (m[row + at] as number), 0))
  const seen = times(sight[by], [red, green, blue].map(linear)).map((part) =>
    Math.min(1, Math.max(0, part)),
  )
  const cones = times(
    [
      0.4122214708, 0.5363325363, 0.0514459929, 0.2119034982, 0.6806995451, 0.1073969566,
      0.0883024619, 0.2817188376, 0.6299787005,
    ],
    seen,
  ).map(Math.cbrt)
  return times(
    [
      0.2104542553, 0.793617785, -0.0040720468, 1.9779984951, -2.428592205, 0.4505937099,
      0.0259040371, 0.7827717662, -0.808675766,
    ],
    cones,
  ) as [number, number, number]
}

/** The parts of Settings, and which part an address of an earlier version means. */
export const PARTS = {
  look: 'Appearance',
  products: 'Products',
  engines: 'Engines',
  connections: 'Connections',
  day: 'Your day',
  repository: 'Flab repository',
  keys: 'Keys',
} as const

export type PartName = keyof typeof PARTS

export const PICTURES: Record<PartName, string> = {
  look: 'M12 4a8 8 0 100 16 8 8 0 000-16M12 4v16M12 9h7M12 14h7',
  products: 'M4 8l8-4 8 4v8l-8 4-8-4zM4 8l8 4 8-4M12 12v8',
  engines: 'M7 7h10v10H7zM10 3v4M14 3v4M10 17v4M14 17v4M3 10h4M3 14h4M17 10h4M17 14h4',
  connections: 'M10 14l4-4M8 11l-2 2a3.500 3.500 0 005 5l2-2M16 13l2-2a3.500 3.500 0 00-5-5l-2 2',
  day: 'M5 6h14v14H5zM5 10h14M9 4v4M15 4v4',
  repository: 'M4 6h6l2 3h8v10H4z',
  keys: 'M3 7h18v10H3zM7 11h.01M11 11h.01M15 11h.01M8 14h8',
}

/** What the parts were called, in Setup and in Settings, and which line or field of a part it was. */
const EARLIER: Record<string, [PartName, string?]> = {
  agents: ['engines', 'blocks'],
  conversations: ['engines', 'conversation.engine'],
  'tool-maker': ['engines', 'tool_maker.engine'],
  engine: ['engines'],
  'daily-file': ['day', 'daily_file'],
  git: ['repository', 'git'],
  flab: ['repository', 'flab'],
  product: ['products'],
  checks: ['products'],
  'add-product': ['products', 'new'],
  connection: ['connections'],
  programs: ['connections'],
  'add-connection': ['connections'],
}

export interface Place {
  part: PartName
  /** What of it, such as a product. In Connections, the rest of the address. */
  path: string[]
}

/** Where an address leads. Without a part there is none, which on a phone is the list of them. */
export function placeOf([name = '', ...path]: string[]): Place | undefined {
  if (Object.hasOwn(PARTS, name)) return { part: name as PartName, path }
  const known = Object.hasOwn(EARLIER, name) ? EARLIER[name] : undefined
  if (!known) return
  const [part, what] = known
  return { part, path: what ? [what, ...path] : path }
}

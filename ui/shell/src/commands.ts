export interface Command {
  label: string
  group: string
  /** Other words that find it, such as what it was called before. */
  words?: string
  /** The keys that do it without the list. */
  keys?: string
  /** How many things need you where it leads. */
  waiting?: number
  run(): void
}

/** Commands that contain every word of the query. The ones that begin with it come first. */
export function findCommands(commands: Command[], query: string): Command[] {
  const wanted = query.trim().toLowerCase()
  const words = wanted.split(/\s+/)
  const rank = ({ label }: Command) => {
    const name = label.toLowerCase()
    return name === wanted ? 0 : name.startsWith(wanted) ? 1 : 2
  }
  return commands
    .filter(({ label, group, words: more = '' }) => {
      const text = `${group} ${label} ${more}`.toLowerCase()
      return words.every((word) => text.includes(word))
    })
    .sort((a, b) => (wanted ? rank(a) - rank(b) : 0))
}

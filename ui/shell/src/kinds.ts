/** `flab/run` is shown as "Run". */
export function kindName(kind: string) {
  // Its short name says too little next to the others.
  if (kind === 'flab/work') return 'Work item'
  if (kind === 'flab/day') return 'Daily file'
  if (kind === 'flab/note') return 'Note'
  const name = kind.slice(kind.indexOf('/') + 1).replaceAll('-', ' ')
  return name.charAt(0).toUpperCase() + name.slice(1)
}

/** Only Flab's own kinds have a colour in a theme. */
export const kindColor = (kind: string) =>
  kind.startsWith('flab/')
    ? `var(--flab-kinds-${kind.slice(5)}, var(--flab-text-quiet))`
    : 'var(--flab-text-quiet)'

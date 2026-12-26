/**
 * The colours of groups. A group keeps its colour when others come and go. After the sixth they
 * all get the same quiet one, because more colours can't be told apart. The name of a group is
 * always next to its colour.
 */
export function groupColors() {
  const known: string[] = []
  return (group: string) => {
    if (!known.includes(group)) known.push(group)
    const letter = 'abcdef'[known.indexOf(group)]
    return letter ? `var(--flab-groups-${letter})` : 'var(--flab-text-quiet)'
  }
}

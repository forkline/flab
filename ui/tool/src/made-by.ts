/**
 * Who made a pull request, in words. A claim says whose it is, so that it isn't read as something
 * that Flab knows, and without how Flab knows it, it is a claim. No block gets the bare name.
 */
export function madeBy(data: { made_by?: unknown; made_by_from?: unknown }) {
  const who = new Map([
    ['claude', 'Claude'],
    ['forkline', 'Forkline'],
    ['flab', 'Flab'],
  ]).get(String(data.made_by))
  if (!who) return ''
  const says = new Map([
    ['report', `Made by ${who}`],
    ['run_branch', `${who} made a branch of this name`],
    ['link', `A link says ${who}`],
    ['branch', `The branch says ${who}`],
  ]).get(String(data.made_by_from))
  return says ?? `It says ${who}`
}

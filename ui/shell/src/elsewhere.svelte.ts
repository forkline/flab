/**
 * What needs you in workspaces that the bar of a phone has no room for. The commands lead there, so
 * their button says it. See `docs/decisions/0099-a-workspace-is-a-file.md`.
 */
import { visibly } from './visibly.ts'

let count = $state(0)
let words = $state<string>()

export const elsewhere = {
  get count() {
    return count
  },
  /** The name of the button of the commands, such as "Commands, 1 needs you in Runs". */
  get commands() {
    return words ? `Commands, ${words}` : 'Commands'
  },
  say(places: { title: string; count: number }[]) {
    const asking = places.filter((place) => place.count > 0)
    count = asking.reduce((sum, place) => sum + place.count, 0)
    const names = new Intl.ListFormat('en-GB').format(asking.map(({ title }) => visibly(title)))
    words = count ? `${count} ${count === 1 ? 'needs' : 'need'} you in ${names}` : undefined
  },
}

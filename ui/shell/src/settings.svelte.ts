import { MediaQuery } from 'svelte/reactivity'
import type { ThemeId } from './themes.ts'

export const themeChoices = {
  system: 'Follow the system',
  paper: 'Paper',
  night: 'Night',
  ink: 'Ink',
  blueprint: 'Blueprint',
}

/** The narrow bar leaves the most room, and is as wide in each workspace. */
export const navigationChoices = {
  narrow: 'Narrow bar',
  side: 'Side',
  top: 'Top',
  dock: 'Dock',
}

/** A choice that this browser remembers. The core will keep it later. */
function remembered<T extends string>(key: string, choices: Record<T, string>, first: T) {
  const isChoice = (value: string | null): value is T =>
    value !== null && Object.hasOwn(choices, value)
  const saved = localStorage.getItem(key)
  let value = $state<T>(isChoice(saved) ? saved : first)
  return {
    get value() {
      return value
    },
    set value(next) {
      value = next
      localStorage.setItem(key, next)
    },
  }
}

export const theme = remembered<keyof typeof themeChoices>('theme', themeChoices, 'system')
export const navigation = remembered<keyof typeof navigationChoices>(
  'navigation',
  navigationChoices,
  'narrow',
)

const dark = new MediaQuery('prefers-color-scheme: dark')

export function chosenTheme(): ThemeId {
  if (theme.value !== 'system') return theme.value
  return dark.current ? 'night' : 'paper'
}

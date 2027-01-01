import { MediaQuery } from 'svelte/reactivity'
import type { ThemeId } from './themes.ts'

export const themeChoices = {
  system: 'Follow the system',
  paper: 'Paper',
  night: 'Night',
  ink: 'Ink',
  blueprint: 'Blueprint',
}

/** “As it fits” is at the side, and a narrow bar in Work, which has three columns. */
export const navigationChoices = {
  fit: 'As it fits',
  side: 'Side',
  top: 'Top',
  narrow: 'Narrow bar',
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
  'fit',
)

const dark = new MediaQuery('prefers-color-scheme: dark')

export function chosenTheme(): ThemeId {
  if (theme.value !== 'system') return theme.value
  return dark.current ? 'night' : 'paper'
}

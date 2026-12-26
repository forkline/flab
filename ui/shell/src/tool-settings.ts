/**
 * The value of each setting of a tool in one panel: what you set, else what the file of the
 * workspace says, else the first choice. See
 * `docs/decisions/0101-shared-and-yours.md#4-settings-of-a-tool-different-behaviour-at-x`.
 */
import type { SettingDefinition, Settings } from '@forkline/flab-tool/protocol'
import { visibly } from './visibly.ts'

/** By setting. */
export type SetValues = Record<string, string>

export interface SettingRow extends SettingDefinition {
  value: string
  /** What it is without yours: the file's, or else the first choice. */
  base: string
  /** Where `value` comes from. */
  from: 'tool' | 'file' | 'yours'
  /** You have a value of your own for it, also one that doesn't count. */
  isSet: boolean
  /** Why a value doesn't count. */
  mistake?: string
}

/** A value that isn't one of the choices doesn't count, and costs no other. */
export function settingsOf(
  declared: readonly SettingDefinition[] = [],
  shared: SetValues = {},
  yours: SetValues = {},
): { rows: SettingRow[]; gone: string[] } {
  const rows = declared.map((setting): SettingRow => {
    const { name, choices = [] } = setting
    const fits = (value: string | undefined): value is string =>
      value !== undefined && (choices.length === 0 || choices.includes(value))
    const said = Object.hasOwn(shared, name) ? shared[name] : undefined
    const mine = Object.hasOwn(yours, name) ? yours[name] : undefined
    const base = fits(said) ? said : (choices[0] ?? '')
    const mistakes: string[] = []
    if (said !== undefined && !fits(said)) {
      mistakes.push(`The file says “${visibly(said)}”, which isn’t one of the choices.`)
    }
    if (mine !== undefined && !fits(mine)) {
      mistakes.push(
        `You had set “${visibly(mine)}”, which isn’t one of the choices any more. It waits, and ` +
          `the shared one counts.`,
      )
    }
    return {
      ...setting,
      value: fits(mine) ? mine : base,
      base,
      from: fits(mine) ? 'yours' : fits(said) ? 'file' : 'tool',
      isSet: mine !== undefined,
      ...(mistakes.length > 0 && { mistake: mistakes.join(' ') }),
    }
  })
  const isKnown = (name: string) => declared.some((one) => one.name === name)
  const gone = [
    ...Object.entries(shared)
      .filter(([name]) => !isKnown(name))
      .map(([name]) => `The file sets “${visibly(name)}”, which this tool doesn’t have.`),
    ...Object.entries(yours)
      .filter(([name]) => !isKnown(name))
      .map(
        ([name, value]) =>
          `You had set “${visibly(name)}” to “${visibly(value)}”, which this tool doesn’t have ` +
          `any more. It waits.`,
      ),
  ]
  return { rows, gone }
}

/** What the tool gets: all that it declares, and nothing else. */
export const valuesOf = (rows: readonly SettingRow[]): Settings =>
  Object.fromEntries(rows.map(({ name, value }) => [name, value]))

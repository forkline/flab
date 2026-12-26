/** Asking an agent for a tool: what the person points at, and the words for it. See decision 0015. */
import type { Run } from '@forkline/flab-tool'
import type { Part } from '@forkline/flab-tool/protocol'
import type { Commands, Place } from './api.ts'

/** A part of a tool that the person chose, and where the tool makes it, if Flab knows. */
export interface Chosen {
  part: Part
  place: Place | null
  /** Then there is no code, and all of it is `show` in `extension.yaml`. */
  isPanel: boolean
}

/** What the agent reads about it. The words of the tool are only quoted. */
export function describe({ part, place, isPanel }: Chosen) {
  const what = `${part.isBlock ? 'the block' : 'an element'} ${JSON.stringify(part.what)}`
  const lines = [
    `The person chose a part of the tool on the screen, and means this one: ${what}.`,
    isPanel && 'It comes from `show` in `extension.yaml`.',
    place && `It's made in ${JSON.stringify(place.file)}, line ${place.line}.`,
    part.label && `Its label: ${JSON.stringify(part.label)}`,
    part.text && `What is written there: ${JSON.stringify(part.text)}`,
  ]
  return lines.filter(Boolean).join('\n')
}

/** A short name for the person. */
export function nameOf({ part }: Chosen) {
  const name = part.label || part.text.slice(0, 60)
  return name ? `${part.what}: “${name}”` : part.what
}

export const wishWith = (text: string, chosen: Chosen | undefined) =>
  chosen ? `${text.trim()}\n\n${describe(chosen)}` : text.trim()

/** How often the agent finished its work. After each time there is something new to look at. */
export const rounds = ({ visits }: Run) =>
  visits.filter(({ stage, state }) => stage === 'write' && state === 'finished').length

/** Flab asks whether the tool is right, and nothing else, such as whether to go on. */
export const isReady = (run: Run) =>
  run.state === 'waiting' && run.question?.about === 'stage' && run.question.stage === 'look'

/** The same commands, but those of a preview. */
export const commandsOf = (commands: Commands, version: string): Commands => ({
  run: (tool, command, values, signal, more) =>
    commands.run(tool, command, values, signal, { ...more, preview: version }),
  allow: (tool, question) => commands.allow(tool, question, version),
  withdraw: commands.withdraw,
})

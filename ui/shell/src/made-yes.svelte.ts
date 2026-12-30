import type { Commands, FlabApi, LocalTool } from './api.ts'

/**
 * What the person said on this page about the commands of what an agent makes, by the version of a
 * preview. Flab said how it was when it made the preview, and doesn't say it again.
 */
const said = $state<Record<string, boolean>>({})

/** Takes back the yes of the conversation or the run that made this. Missing if there is none. */
export function takesBack(api: FlabApi, tool: LocalTool | undefined): (() => void) | undefined {
  const { version, name, allowed } = tool ?? {}
  const [command] = Object.keys(tool?.commands ?? {})
  if (!version || !name || !command) return
  if (!(said[version] ?? (allowed?.length ?? 0) > 0)) return
  return () =>
    void api.commands.withdraw(name, command, version).then(({ result }) => {
      if (result === 'done') said[version] = false
    })
}

/** The same commands, but those of a preview. */
export const commandsOf = (commands: Commands, version: string): Commands => ({
  run: (tool, command, values, signal, more) =>
    commands.run(tool, command, values, signal, { ...more, preview: version }),
  async allow(tool, question) {
    const allowed = await commands.allow(tool, question, version)
    if (allowed.result === 'done') said[version] = true
    return allowed
  },
  withdraw: (tool, command) => commands.withdraw(tool, command, version),
})

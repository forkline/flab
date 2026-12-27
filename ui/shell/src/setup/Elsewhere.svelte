<script lang="ts">
/** Connections, and the programs that connectors start. */
import type { FlabApi } from '../api.ts'
import type { ReadyConnection, ReadyConnector } from '../ready.ts'
import { visibly } from '../visibly.ts'
import type { Page } from './page.ts'
import Thing, { type Tone } from './Thing.svelte'

const { api, page }: { api: FlabApi; page: Page } = $props()

const now = $derived(page.now)
const connections = $derived(api.connections ? now.connections : [])

const connectorOf = (uses: string | null): ReadyConnector | undefined =>
  now.connectors.find((one) => one.name === uses)

const missingOf = (uses: string | null) =>
  connectorOf(uses)?.programs.filter((one) => one.path === null) ?? []

function stateOf(connection: ReadyConnection): [string, Tone] {
  if (connection.off) return ['Off', 'quiet']
  if (connection.problem) return ['Has a problem', 'bad']
  if (connection.lacks.length) return ['Needs a value', 'attention']
  if (missingOf(connection.uses).length) return ['Program missing', 'attention']
  if (connection.waits_for_yes) return ['Needs your yes', 'attention']
  return ['Ready', 'good']
}

/** Each program once, with who starts it. */
const programs = $derived.by(() => {
  const all = new Map<string, { name: string; path: string | null; install: string; by: string[]; used: boolean }>()
  for (const connector of now.connectors) {
    for (const program of connector.programs) {
      const known = all.get(program.name) ?? { ...program, by: [], used: false }
      known.by.push(connector.title)
      known.used ||= now.connections.some((one) => one.uses === connector.name && !one.off)
      all.set(program.name, known)
    }
  }
  return [...all.values()]
})

const to = (name: string, more = '') => `#tools/connect/${encodeURIComponent(name)}${more}`
</script>

{#if api.connections}
  <h3 id="setup-connections" tabindex="-1">Connections</h3>
  <p class="small quiet">Tickets from a tracker, and agents that work elsewhere. All optional.</p>
  <ul class="rows flab-aligned">
    {#if connections.length === 0}
      <Thing key="connection" name="No connection yet" state="Optional" tone="quiet">
        <p class="small quiet">GitHub and Forgejo give issues and pull requests, and Forkline gives agents.</p>
        {#snippet actions()}
          <button onclick={() => page.go('add-connection')}>Add one</button>
        {/snippet}
      </Thing>
    {/if}
    {#each connections as connection (connection.name)}
      {const state = $derived(stateOf(connection))}
      <Thing key="connection-{connection.name}" name={connection.title} state={state[0]} tone={state[1]}>
        <p class="small quiet">
          {#if connectorOf(connection.uses)}{visibly(connectorOf(connection.uses)?.title ?? '')}, in {/if}<code>{visibly(connection.file)}</code>
        </p>
        {#if connection.lacks.length}
          <p>It needs your own: {visibly(connection.lacks.join(', '))}.</p>
        {/if}
        {#each missingOf(connection.uses) as program (program.name)}
          <p><code>{visibly(program.name)}</code> isn’t on this computer. {visibly(program.install)}</p>
        {/each}
        {#if connection.problem}<p class="note">{visibly(connection.problem)}</p>{/if}
        {#if connection.off}<p class="small quiet">You don’t use it on this computer.</p>{/if}
        {#snippet actions()}
          {#if connection.off || connection.problem}
            <a class="button" href="#tools/connect" aria-label="Open {visibly(connection.title)}">Open</a>
          {:else if connection.lacks.length}
            <a class="button" href={to(connection.name, '/set-up')} aria-label="Set up {visibly(connection.title)}">Set up</a>
          {:else}
            {#if connection.waits_for_yes}
              <a class="button" href="#tools/connect" aria-label="Look at {visibly(connection.title)} and allow it">Allow</a>
            {/if}
            <a class="button" href={to(connection.name)} aria-label="Change {visibly(connection.title)}">Change</a>
          {/if}
        {/snippet}
      </Thing>
    {/each}
  </ul>
{/if}

{#if programs.length}
  <h3 id="setup-programs" tabindex="-1">Programs that connectors start</h3>
  <ul class="rows flab-aligned">
    {#each programs as program (program.name)}
      <Thing
        key="program-{program.name}"
        name={program.name}
        state={program.path ? 'Found' : program.used ? 'Not installed' : 'Optional'}
        tone={program.path ? 'good' : program.used ? 'attention' : 'quiet'}
      >
        <p class="small quiet">
          {#if program.path}<code>{visibly(program.path)}</code>, for{:else}Not on this computer. For{/if}
          {visibly(program.by.join(', '))}.
        </p>
        {#if !program.path}<p class="small quiet">{visibly(program.install)}</p>{/if}
      </Thing>
    {/each}
  </ul>
{/if}

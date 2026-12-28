<script lang="ts">
import { untrack } from 'svelte'
import type { Connector, Known, Share } from '../connections.ts'
import { visibly } from '../visibly.ts'

/** Which of the person's values go into the shared file too. */
interface Props {
  connector: Connector
  connection: Known
  /** Why nothing can be written there right now. */
  blocked: string | null
  /** Fails with why Flab refuses it. */
  onShare(share: Share): Promise<void>
}

const { connector, connection, blocked, onShare }: Props = $props()

const mine = $derived(connection.mine?.settings ?? {})
const own = $derived(connector.settings.filter(({ name }) => name in mine))
const shareable = $derived(own.filter(({ yours }) => !yours))
const kept = $derived(own.filter(({ yours }) => yours))
/** None at the beginning, but in a new one all. */
const ticks = $state<Record<string, boolean>>(
  untrack(() =>
    Object.fromEntries(
      connector.settings.map(({ name, yours }) => [name, !yours && !connection.shared]),
    ),
  ),
)
let problem = $state<string>()
let busy = $state(false)

async function share(event: Event) {
  event.preventDefault()
  if (busy || blocked !== null) return
  busy = true
  problem = undefined
  const chosen = shareable.filter(({ name }) => ticks[name]).map(({ name }) => name)
  await onShare({ ticks: chosen, base: connection.base }).catch((error) => {
    problem = String(error)
  })
  busy = false
}
</script>

<form novalidate class="card" onsubmit={share}>
  <p>For everybody who has your Flab repository, in <code>connections/{visibly(connection.name)}.yaml</code>.</p>
  {#if shareable.length > 0}
    <fieldset>
      <legend>What goes into it</legend>
      {#each shareable as { name, title } (name)}
        <label class="choice">
          <input type="checkbox" bind:checked={ticks[name]}>
          <span>{visibly(title)}: <code>{visibly(mine[name] ?? '') || '(empty)'}</code></span>
        </label>
      {/each}
    </fieldset>
  {/if}
  {#if kept.length > 0}
    <div class="group">
      <h3>Stays only here, because it is about you</h3>
      {#each kept as { name, title } (name)}
        <p>{visibly(title)}: <code>{visibly(mine[name] ?? '') || '(empty)'}</code></p>
      {/each}
    </div>
  {/if}
  {#if blocked !== null}
    <p class="note" role="status">Flab can’t write into the file right now: {visibly(blocked)}</p>
  {/if}
  {#if problem}<p class="note" role="alert">{visibly(problem)}</p>{/if}
  <div class="buttons">
    <button class="main" aria-disabled={busy || blocked !== null}>{busy ? 'Working…' : 'Review'}</button>
    <a class="button" href="#settings/connections">Cancel</a>
  </div>
</form>

<script lang="ts">
import { untrack } from 'svelte'
import type { Connector, Known, Share } from './connections.ts'
import { visibly } from './visibly.ts'

/** "Save to the file": which of the person's values go into the shared file too. */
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
/** None at the beginning, but in a new one all. Those about the person have no tick. */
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
  const chosen = own.filter(({ name, yours }) => !yours && ticks[name]).map(({ name }) => name)
  await onShare({ ticks: chosen, base: connection.base }).catch((error) => {
    problem = String(error)
  })
  busy = false
}
</script>

<form onsubmit={share}>
  <p>
    The file <code>connections/{visibly(connection.name)}.yaml</code> is in your Flab repository.
    {connection.shared
      ? 'Tick what it should say too.'
      : 'It gets the title, the connector and what you tick.'}
  </p>
  <ul>
    {#each own as { name, title, yours } (name)}
      <li>
        {#if yours}
          <p><strong>{visibly(title)}</strong>: <code>{visibly(mine[name] ?? '')}</code></p>
          <p class="quiet small">About you or your computer, so it stays only here.</p>
        {:else}
          <label>
            <input type="checkbox" bind:checked={ticks[name]} />
            <span>
              <strong>{visibly(title)}</strong>: <code>{visibly(mine[name] ?? '')}</code>
              <span class="quiet small">in the file too</span>
            </span>
          </label>
        {/if}
      </li>
    {/each}
  </ul>
  {#if blocked !== null}
    <p class="note" role="status">Flab can’t write into the file right now: {visibly(blocked)}</p>
  {/if}
  {#if problem}<p class="note" role="alert">{visibly(problem)}</p>{/if}
  <button class="main" aria-disabled={busy || blocked !== null}>
    {busy ? 'Working…' : 'Show what goes into the file'}
  </button>
</form>

<style>
  form {
    display: grid;
    gap: 16px;
    justify-items: start;
    max-width: 560px;
    min-width: 0;
  }

  ul {
    display: grid;
    gap: 8px;
    width: 100%;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  label {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
  }

  input {
    flex: none;
    width: 20px;
    height: 20px;
  }

  p {
    margin: 0;
  }

  li,
  p,
  span {
    overflow-wrap: anywhere;
    min-width: 0;
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  .note {
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  .main[aria-disabled='true'] {
    background: var(--flab-quiet);
    color: var(--flab-text-quiet);
  }
</style>

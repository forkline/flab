<script lang="ts">
import type { Ref, SharedRecord } from '@forkline/flab-tool'
import { untrack } from 'svelte'
import type { FlabApi, KindCount } from './api.ts'
import Panel from './Panel.svelte'
import { type Adds, rowOf, titleOfKind } from './shared.ts'
import { isAdded, nameIn } from './tools.ts'
import { visibly } from './visibly.ts'
import { watched } from './watched.svelte.ts'

interface Props {
  api: FlabApi
  adds: Adds
  onOpen(ref: Ref): void
}

/** What tools saved for each other. It is here with or without the tool that made it. */
const { api, adds, onOpen }: Props = $props()

const most = 20

async function readAll(reader: ReturnType<FlabApi['reader']>) {
  const kinds = (await reader.list('flab/kind', null)) as KindCount[]
  const lists = kinds.map(async ({ kind }) => ({
    kind,
    things: (await reader.list(kind, null)) as SharedRecord[],
  }))
  return Promise.all(lists)
}
const shared = untrack(() => watched(api, readAll))
$effect(() => () => shared.close())

const kinds = $derived(
  (shared.value ?? []).map(({ kind, things }) => ({
    kind,
    count: things.length,
    rows: things.slice(0, most).map((thing) => ({ ref: thing.ref, ...rowOf(thing, adds) })),
  })),
)
const describedBy = (kind: string) => adds.kinds.find(({ name }) => name === kind)?.from
const folderOf = (tool: string) => (isAdded(tool) ? tool : `tools/${nameIn(tool)}`)
</script>

<Panel title="Shared things">
  <div class="content">
    {#if shared.problem !== undefined}
      <p class="attention" role="status">{String(shared.problem)}</p>
    {/if}
    {#each kinds as { kind, count, rows } (kind)}
      <section aria-label={titleOfKind(kind, adds)}>
        <h3>{titleOfKind(kind, adds)} <span class="quiet">{count}</span></h3>
        <p class="quiet">
          {#if describedBy(kind)}
            <code>{kind}</code>, described by {folderOf(describedBy(kind) ?? '')}
          {:else}
            No tool here describes this kind.
          {/if}
        </p>
        <ul>
          {#each rows as { ref, name, rest } (ref.id)}
            <li>
              <button onclick={() => onOpen(ref)}>
                <span>{visibly(name)}</span>
                {#if rest}<span class="quiet">{visibly(rest)}</span>{/if}
              </button>
            </li>
          {/each}
        </ul>
        {#if count > most}
          <p class="quiet">And {count - most} older ones.</p>
        {/if}
      </section>
    {:else}
      {#if shared.value}
        <p class="quiet">
          Nothing yet. What a tool saves for others appears here, and stays when the tool is gone.
        </p>
      {/if}
    {/each}
  </div>
</Panel>

<style>
  .content {
    display: grid;
    gap: 18px;
    min-width: 0;
    padding: 14px var(--flab-space-panel);
  }

  section {
    min-width: 0;
  }

  h3 {
    margin: 0;
    font-size: 1em;
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
    overflow-wrap: anywhere;
  }

  ul {
    margin: 6px 0 0;
    padding: 0;
    list-style: none;
  }

  button {
    display: flex;
    gap: 10px;
    align-items: center;
    width: 100%;
    padding: 0 10px;
    background: none;
    text-align: left;
  }

  button:hover {
    background: var(--flab-quiet);
  }

  button span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  button span:first-child {
    flex: 0 1 auto;
    font-weight: 600;
  }

  button .quiet {
    flex: 1;
    min-width: 0;
  }

  .attention {
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }
</style>

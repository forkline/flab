<script lang="ts">
import type { Ref } from '@forkline/flab-tool'
import { untrack } from 'svelte'
import type { FlabApi, RecordChange } from './api.ts'
import { textOf, when, whoOf } from './shared.ts'
import { visibly } from './visibly.ts'
import { watched } from './watched.svelte.ts'

interface Props {
  api: FlabApi
  thing: Ref
}

/** Every version of one shared thing, and what was different in each. */
const { api, thing }: Props = $props()

const history = untrack(() =>
  watched(api, async (reader) => {
    // This is read again when the thing changes. One that was removed still has its history.
    await reader.read(thing).catch(() => {})
    return api.history(thing) as Promise<RecordChange[]>
  }),
)
$effect(() => () => history.close())

interface Field {
  name: string
  before: string | undefined
  now: string | undefined
}

/** Only the fields that aren't the same as in the version before. */
function fieldsOf(change: RecordChange, before: RecordChange | undefined): Field[] {
  const [old, now] = [before?.data ?? {}, change.data ?? {}]
  const names = [...new Set([...Object.keys(old), ...Object.keys(now)])]
  const text = (data: Record<string, unknown>, name: string) =>
    Object.hasOwn(data, name) ? textOf(data[name]) : undefined
  return names
    .map((name) => ({ name, before: text(old, name), now: text(now, name) }))
    .filter((field) => field.before !== field.now)
}

const versions = $derived.by(() => {
  const all = history.value ?? []
  return all
    .map((change, at) => ({
      ...change,
      what: change.data === undefined ? 'Removed' : at === 0 ? 'Made' : 'Changed',
      fields: change.data === undefined ? [] : fieldsOf(change, all[at - 1]),
    }))
    .reverse()
})
</script>

{#if history.problem !== undefined}
  <p class="note" role="status">{visibly(String(history.problem))}</p>
{/if}
{#if history.value}
  <ol>
    {#each versions as { revision, what, at, by, fields } (revision)}
      <li>
        <p>
          <strong>{what}</strong>
          <span class="quiet">{when(at)}, by {visibly(whoOf(by))}. Revision {revision}.</span>
        </p>
        {#if fields.length > 0}
          <dl>
            {#each fields as { name, before, now } (name)}
              <dt>{visibly(name)}</dt>
              <dd>
                {#if before !== undefined}
                  <del><span class="words">before: </span>{visibly(before) || 'empty'}</del>
                {/if}
                {#if now !== undefined}
                  <ins><span class="words">now: </span>{visibly(now) || 'empty'}</ins>
                {/if}
              </dd>
            {/each}
          </dl>
        {/if}
      </li>
    {/each}
  </ol>
{/if}

<style>
  ol {
    display: grid;
    border: var(--flab-shape-border) solid var(--flab-line);
    border-radius: var(--flab-shape-panel);
    background: var(--flab-panel);
  }

  li {
    display: grid;
    gap: 6px;
    padding: 10px var(--flab-space-panel) 14px;
    overflow-wrap: anywhere;
  }

  li + li {
    border-top: 1px solid var(--flab-line);
  }

  dl {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 3fr);
    gap: 4px 14px;
  }

  dt {
    color: var(--flab-text-quiet);
  }

  dd {
    display: grid;
    white-space: pre-wrap;
  }

  del {
    color: var(--flab-text-quiet);
  }

  ins {
    text-decoration: none;
  }

  .words {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  .note {
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }
</style>

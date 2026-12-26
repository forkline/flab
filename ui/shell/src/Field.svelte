<script lang="ts" module>
/** What makes a control belong to its label, its hint and its mistakes. */
export interface Attributes {
  id: string
  'aria-invalid': true | undefined
  'aria-describedby': string | undefined
}
</script>

<script lang="ts">
import type { Snippet } from 'svelte'
import { keyOf, type PanelForm, type Path } from './panel-form.svelte.ts'
import { visibly } from './visibly.ts'

interface Props {
  form: PanelForm
  /** The part of the file that this is for. */
  path: Path
  label: string
  /** The label is only for screen readers, because the place says it to everyone else. */
  quiet?: boolean
  hint?: string
  children: Snippet<[Attributes]>
}

const { form, path, label, quiet = false, hint, children }: Props = $props()

const id = $props.id()
// The path is a new list each time, and this is the same text.
const key = $derived(keyOf(path))
const mistakes = $derived(form.mistakesAt(key))
const described = $derived(
  [hint && `${id}-hint`, mistakes.length > 0 && `${id}-mistakes`].filter(Boolean).join(' '),
)
$effect(() => form.place(key))
</script>

<div class="field">
  <label for={id} class={{ quiet }}>{label}</label>
  {@render children({
    id,
    'aria-invalid': mistakes.length > 0 || undefined,
    'aria-describedby': described || undefined,
  })}
  {#if hint}<p id="{id}-hint" class="small hint">{hint}</p>{/if}
  <!-- Always there, so that a screen reader says it when it appears. -->
  <div id="{id}-mistakes" role="status">
    {#each mistakes as { message, fix, reads } (message + fix)}
      <p class="mistake">{visibly(message)} {visibly(fix)}</p>
      {#if reads}
        <button type="button" onclick={() => form.set(['reads'], [reads])}>
          Also read my work items
        </button>
      {/if}
    {/each}
  </div>
</div>

<style>
  .field {
    display: grid;
    flex: 1 1 140px;
    align-content: start;
    gap: 4px;
    min-width: 0;
  }

  label {
    font-weight: 600;
  }

  .quiet {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  .hint {
    color: var(--flab-text-quiet);
  }

  .mistake {
    margin-top: 2px;
    padding: 6px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  .field :global(:is(input, select, textarea)) {
    width: 100%;
    min-width: 0;
    min-height: 44px;
    padding: 9px 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
  }

  .field :global([aria-invalid]) {
    border: 2px solid var(--flab-attention-text);
  }
</style>

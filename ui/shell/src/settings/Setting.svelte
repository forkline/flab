<script lang="ts">
/** A setting: what it does, its control, what is usual and advised, and what became of a change. */
import type { Snippet } from 'svelte'
import { visibly } from '../visibly.ts'
import type { Saving } from './saving.svelte.ts'

interface Props {
  title: string
  /** What it does, in a sentence or two. */
  about: string
  saving: Saving
  /** The usual value in words, if this one is another. */
  usual?: string | undefined
  onUsual?: (() => void) | undefined
  /** What to choose and why, only where there is a reason to say it. */
  advice?: string | undefined
  /** Gets the ids of the name and of what it does, for its control. */
  children: Snippet<[{ name: string; about: string }]>
}

const { title, about, saving, usual, onUsual, advice, children }: Props = $props()
const id = $props.id()
</script>

<div class="setting">
  <h3 id="{id}-name">{title}</h3>
  <p id="{id}-about">{about}</p>
  {@render children({ name: `${id}-name`, about: `${id}-about` })}
  {#if advice}<p class="small"><b>Recommended:</b> {advice}</p>{/if}
  {#if usual !== undefined && onUsual}
    <p class="small quiet flab-beside">
      <span>Usual: {visibly(usual)}.</span>
      <button aria-label="Use the usual one for {title}" onclick={onUsual}>Use the usual one</button>
    </p>
  {/if}
  <p class="saved" role="status">
    {#if saving.saved}
      Saved{saving.note ? `. ${visibly(saving.note)}` : ''}
      <button aria-label="Undo the change of {title}" onclick={() => void saving.undo()}>Undo</button>
    {/if}
  </p>
  {#if saving.problem}<p class="note" role="alert">{visibly(saving.problem)}</p>{/if}
</div>

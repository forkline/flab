<script lang="ts">
/** A setting that is saved at once: its name, its control, one line of help, and what became of it. */
import type { Snippet } from 'svelte'
import FormField from '../form/FormField.svelte'
import { visibly } from '../visibly.ts'
import Saved from './Saved.svelte'
import type { Saving } from './saving.svelte.ts'

interface Props {
  /** The id of its control. A choice of several has one of its own, with `group`. */
  id: string
  title: string
  help?: string | undefined
  example?: string | undefined
  /** It has several controls, so its name is not the name of one. */
  group?: boolean
  saving: Saving
  children: Snippet<[string | undefined]>
}

const { id, title, help, example, group = false, saving, children }: Props = $props()
</script>

<div class="setting" id="setting-{id}">
  {#if group}
    <div class="group">
      <h3 id="{id}-name">{title}</h3>
      {@render children(help ? `${id}-help` : undefined)}
      {#if help}<p id="{id}-help" class="help small quiet">{help}</p>{/if}
    </div>
  {:else}
    <FormField {id} label={title} {help} {example} error={saving.problem} {children} />
  {/if}
  <Saved {saving} {title} />
  {#if group && saving.problem}<p class="note" role="alert">{visibly(saving.problem)}</p>{/if}
</div>

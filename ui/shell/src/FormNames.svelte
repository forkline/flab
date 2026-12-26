<script lang="ts">
import Choose from './Choose.svelte'
import Field from './Field.svelte'
import type { PanelForm } from './panel-form.svelte.ts'
import { nameIn } from './tools.ts'

/** The things that a panel follows, or that others can follow in it: a name and a kind for each. */
interface Props {
  form: PanelForm
  part: 'inputs' | 'selects'
  /** The words for one more. */
  add: string
  kinds: [value: string, words: string][]
  onAdded?(name: string, kind: string): void
  onRemoved?(name: string): void
}

const { form, part, add, kinds, onAdded, onRemoved }: Props = $props()

const entries = $derived(Object.entries(form.map(part)))

function addOne(kind: string) {
  if (!kind) return
  const known = Object.keys(form.map(part))
  const first = nameIn(kind).replace(/[^\w-]/g, '-') || 'thing'
  let name = first
  for (let n = 2; known.includes(name); n++) name = `${first}-${n}`
  form.set([part, name], kind)
  onAdded?.(name, kind)
}

function remove(name: string) {
  form.set([part, name], undefined)
  onRemoved?.(name)
}
</script>

{#each entries as [name, kind], at (at)}
  <div class="row">
    <Field {form} path={[part, name, 'name']} label="Name">
      {#snippet children(attributes)}
        <input
          {...attributes}
          value={name}
          autocomplete="off"
          spellcheck="false"
          onchange={(event) => {
            const to = event.currentTarget.value.trim()
            if (part === 'inputs') form.renameInput(name, to)
            else form.rename([part], name, to)
          }}
        >
      {/snippet}
    </Field>
    <Field {form} path={[part, name]} label="Kind">
      {#snippet children(attributes)}
        <Choose
          {attributes}
          value={String(kind)}
          options={kinds}
          free
          onChange={(value) => form.set([part, name], value)}
        />
      {/snippet}
    </Field>
    <button type="button" aria-label="Remove {name}" onclick={() => remove(name)}>Remove</button>
  </div>
{/each}
<Field {form} path={[part]} label={add}>
  {#snippet children(attributes)}
      <Choose {attributes} value="" options={kinds} free none="Such as flab/product" onChange={addOne} />
  {/snippet}
</Field>

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 10px 12px;
    align-items: flex-start;
  }

  button {
    margin-top: 28px;
  }

  /* There it has a line of its own. */
  @media (width < 760px) {
    button {
      margin-top: 0;
    }
  }
</style>

<script lang="ts">
import Field from './Field.svelte'
import type { PanelForm } from './panel-form.svelte.ts'

/** What the panel runs. Most have one command, and a longer entry is for an editor. */
const { form }: { form: PanelForm } = $props()

const commands = $derived(Object.entries(form.map('commands')))

function rename(from: string, to: string) {
  if (!to) return
  form.rename(['commands'], from, to)
  if (form.from === from && form.get('commands', to) !== undefined) form.set(['query', 'from'], to)
}
</script>

{#each commands as [name, command], at (at)}
  <div class="row">
    <Field {form} path={['commands', name, 'name']} label="Name of the command">
      {#snippet children(attributes)}
        <input
          {...attributes}
          value={name}
          autocomplete="off"
          spellcheck="false"
          onchange={(event) => rename(name, event.currentTarget.value.trim())}
        >
      {/snippet}
    </Field>
    <div class="wide">
      {#if typeof command === 'string'}
        <Field
          {form}
          path={['commands', name]}
          label="Command"
          hint={'It has to print JSON with a list. {product} stands for the input with that name. Flab starts it without a shell, and asks you before it runs for the first time.'}
        >
          {#snippet children(attributes)}
            <textarea
              {...attributes}
              rows="2"
              value={command}
              autocomplete="off"
              spellcheck="false"
              oninput={(event) =>
                form.set(['commands', name], event.currentTarget.value.replaceAll('\n', ' '))}
            ></textarea>
          {/snippet}
        </Field>
      {:else}
        <p class="quiet">
          This command has more than one line of text. You see it in the file below, and change it in
          your editor.
        </p>
      {/if}
    </div>
  </div>
{/each}

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
  }

  .wide {
    flex: 3 1 260px;
    min-width: 0;
  }

  .row .wide textarea {
    font: var(--flab-type-size-code) / 1.5 var(--flab-type-code);
    resize: vertical;
  }
</style>

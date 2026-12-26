<script lang="ts">
import Choose from './Choose.svelte'
import Field from './Field.svelte'
import { isMap, type PanelForm, type Path } from './panel-form.svelte.ts'
import { visibly } from './visibly.ts'

/** One condition of a `where`: what a field has to be, or how old a time has to be. */
interface Props {
  form: PanelForm
  path: Path
  field: string
  isTime: boolean
  /** Values that somebody might want. */
  examples: readonly string[]
  /** What the button that removes it is called, for those who only hear it. */
  remove: string
}

const { form, path, field, isTime, examples, remove }: Props = $props()

const part = $derived(form.get(...path))
const isAge = $derived(isTime || isMap(part))
const values = $derived(Array.isArray(part) ? part.map(String) : [String(part ?? '')])
const hasComma = $derived(values.some((value) => value.includes(',')))
const hint = $derived(
  isAge
    ? 'Such as 30d or 12h.'
    : hasComma
      ? 'One of the values has a comma. Change this in your editor.'
      : undefined,
)

function setValues(text: string) {
  const values = text
    .split(',')
    .map((value) => value.trim())
    .filter(Boolean)
  form.set(path, values.length > 1 ? values : (values[0] ?? ''))
}
</script>

<div class="row">
  <Field
    {form}
    {path}
    label="Where {visibly(field)} is{isAge ? ' older than' : ''}"
    {...hint && { hint }}
  >
    {#snippet children(attributes)}
      {#if isAge}
        <input
          {...attributes}
          value={isMap(part) ? String(part.older_than ?? '') : ''}
          autocomplete="off"
          oninput={(event) => form.set(path, { older_than: event.currentTarget.value.trim() })}
        >
      {:else if hasComma}
        <input {...attributes} value={values.join(' · ')} readonly>
      {:else}
        <Choose
          {attributes}
          value={values.join(', ')}
          options={examples}
          free
          none="One or more, with commas"
          onChange={setValues}
        />
      {/if}
    {/snippet}
  </Field>
  <button type="button" aria-label={remove} onclick={() => form.set(path, undefined)}>Remove</button>
</div>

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
</style>

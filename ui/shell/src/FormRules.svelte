<script lang="ts">
import type { Part } from './api.ts'
import Choose from './Choose.svelte'
import Condition from './Condition.svelte'
import Field from './Field.svelte'
import { type FieldOption, isMap, type PanelForm } from './panel-form.svelte.ts'

/** The lines of a board that say which card is where. The first one that fits counts. */
interface Props {
  form: PanelForm
  block: string
  lines: readonly Part[]
  fields: FieldOption[]
  free: boolean
  /** The person goes back to a column for each value of a field. */
  onInstead(): void
}

const { form, block, lines, fields, free, onInstead }: Props = $props()

const names = $derived(fields.map(({ name }) => name))
const fieldOf = (name: string) => fields.find((field) => field.name === name)

const set = (next: Part[]) => form.option('columns', next.length > 0 ? next : undefined)

/** A new line goes before the one that takes the rest, as nothing after that one is filled. */
function add() {
  const last = lines.at(-1)
  const isRest = isMap(last) && last.where === undefined && Boolean(last.title)
  const at = isRest ? lines.length - 1 : lines.length
  set([...lines.slice(0, at), { title: '' }, ...lines.slice(at)])
}

/** Changes places with the one before. */
function forward(at: number) {
  const next = [...lines]
  next.splice(at - 1, 0, ...next.splice(at, 1))
  set(next)
}
</script>

<fieldset tabindex="-1">
  <legend>Columns</legend>
  <p class="small quiet">
    A card is in the first column that it fits. A column without conditions takes the rest. Two with
    the same title are one.
  </p>
  {#each lines as line, at (at)}
    {const path = $derived(['show', block, 'columns', at])}
    {const conditions = $derived(isMap(line) && isMap(line.where) ? Object.keys(line.where) : [])}
    <fieldset tabindex="-1">
      <legend>Column {at + 1}</legend>
      <Field {form} path={[...path, 'title']} label="Title of column {at + 1}">
        {#snippet children(attributes)}
          <input
            {...attributes}
            value={form.text(...path, 'title')}
            oninput={(event) => form.set([...path, 'title'], event.currentTarget.value)}
          >
        {/snippet}
      </Field>
      {#each conditions as field (field)}
        <Condition
          {form}
          path={[...path, 'where', field]}
          {field}
          isTime={fieldOf(field)?.isTime ?? false}
          examples={fieldOf(field)?.words ?? []}
          remove="Remove {field} from column {at + 1}"
        />
      {/each}
      <Field {form} path={[...path, 'where']} label="Add a condition to column {at + 1}">
        {#snippet children(attributes)}
          <Choose
            {attributes}
            value=""
            options={names.filter((name) => !conditions.includes(name))}
            {free}
            none={free ? 'The name of a field' : 'Choose a field'}
            onChange={(field) =>
              field &&
              form.set([...path, 'where', field], fieldOf(field)?.isTime ? { older_than: '30d' } : '')}
          />
        {/snippet}
      </Field>
      <div class="buttons">
        {#if at > 0}
          <button type="button" aria-label="Move column {at + 1} forward" onclick={() => forward(at)}>Forward</button>
        {/if}
        <button type="button" aria-label="Remove column {at + 1}" onclick={() => set(lines.filter((_, other) => other !== at))}>
          Remove
        </button>
      </div>
    </fieldset>
  {/each}
  <div class="buttons">
    <button type="button" onclick={add}>Add a line</button>
    <button
      type="button"
      onclick={() => {
        onInstead()
        form.option('columns', undefined)
      }}
    >
      A column for each value of a field instead
    </button>
  </div>
</fieldset>

<style>
  fieldset {
    display: grid;
    gap: 12px;
    min-width: 0;
    margin: 0;
    padding: 12px 0 0 14px;
    border: 0;
    border-left: 2px solid var(--flab-line);
  }

  legend {
    padding: 0;
    font-weight: 600;
  }

  p {
    margin: 0;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
</style>

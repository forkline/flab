<script lang="ts">
import type { Part, Parts } from './api.ts'
import Choose from './Choose.svelte'
import Field from './Field.svelte'
import FormRules from './FormRules.svelte'
import { type FieldOption, isMap, type PanelForm, startingLines } from './panel-form.svelte.ts'

/** How the answer looks: the block and its options. */
interface Props {
  form: PanelForm
  /** What a row has. */
  fields: FieldOption[]
  /** There can be others, because nobody knows all of them. */
  free: boolean
}

const { form, fields, free }: Props = $props()

const blocks: Record<string, string> = {
  bars: 'Bars, one for each group',
  line: 'A line over time',
  table: 'A table',
  list: 'A list',
  board: 'A board, with columns',
  number: 'One number',
}
const formats: Record<string, string> = {
  number: 'Number',
  compact: 'Short number, such as 1.2K',
  money: 'Money',
  percent: 'Percent',
  duration: 'Duration',
  date: 'Date',
  time: 'Date and time',
  age: 'Age, such as “9 days”',
}
const tones: Record<string, string> = {
  good: 'Good',
  attention: 'Needs attention',
  bad: 'Bad',
  running: 'Running',
  quiet: 'Quiet',
}

const { choices } = $derived(form)
const block = $derived(form.block)
const known = $derived(choices.blocks.find(({ name }) => name === block)?.options ?? [])
const options = $derived(form.map('show', block))
const names = $derived(fields.map(({ name }) => name))
const formatPairs = $derived(choices.formats.map((name): [string, string] => [name, formats[name] ?? name]))
const tonePairs = $derived(choices.tones.map((name): [string, string] => [name, tones[name] ?? name]))

/** Rows of an answer with groups have their own two lines. */
const has = (option: string) =>
  known.includes(option) &&
  (options[option] !== undefined ||
    !form.hasResults ||
    !['title', 'note', 'state', 'tones'].includes(option))
const text = (option: string) => {
  const value = options[option]
  return typeof value === 'string' ? value : ''
}

const columns = $derived(Array.isArray(options.columns) ? options.columns : [])
const columnOf = (column: Part): Parts => (isMap(column) ? column : { field: String(column) })
/** What the panel shows in this place when nothing is chosen. */
const unchosen = (option: string) => {
  // A board with a column for each state doesn't say it on the cards again.
  const inColumns = option === 'state' && block === 'board' && (by || 'state') === 'state' && !lines
  if (['title', 'state'].includes(option) && names.includes(option) && !inColumns)
    return `Its ${option}`
  return free ? '' : 'None'
}

const looks = $derived<[string, string][]>([...formatPairs, ['state', 'State, with a colour']])
const lookOf = (column: Parts) =>
  column.state === 'true' ? 'state' : typeof column.format === 'string' ? column.format : ''

/** A column that is only a field is written as that. */
function setColumns(next: Parts[]) {
  const short = next.map((column) => {
    const entries = Object.entries(column).filter(([, value]) => value !== '')
    return entries.length === 1 && column.field !== undefined
      ? column.field
      : (Object.fromEntries(entries) as Parts)
  })
  form.option('columns', short.length > 0 ? short : undefined)
}

function changeColumn(at: number, change: Record<string, string | undefined>) {
  const next = columns.map(columnOf).map((column, index) => {
    if (index !== at) return column
    const all = Object.entries({ ...column, ...change })
    return Object.fromEntries(all.filter(([, value]) => value !== undefined)) as Parts
  })
  setColumns(next)
}

const look = (value: string) =>
  value === 'state' ? { format: undefined, state: 'true' } : { format: value, state: undefined }

function moveUp(at: number) {
  const next = columns.map(columnOf)
  next.splice(at - 1, 0, ...next.splice(at, 1))
  setColumns(next)
}

/** The columns of a board come from one field. Flab knows which there are, for its own states. */
const by = $derived(typeof options.columns === 'string' ? options.columns : '')
const order = $derived(Array.isArray(options.order) ? options.order.map(String) : [])
const setOrder = (next: string[]) => form.option('order', next.length > 0 ? next : undefined)
const others = $derived(
  (fields.find(({ name }) => name === (by || 'state'))?.words ?? []).filter((word) => !order.includes(word)),
)

/** Changes places with the one before. */
function forward(at: number) {
  const next = [...order]
  next.splice(at - 1, 0, ...next.splice(at, 1))
  setOrder(next)
}

/** The other way of a board: lines that say which card is where. */
/** Of which board the lines are written, so that the place stays when the last one is removed. */
let writing = $state<string>()
const board = $derived(`${form.from} ${block}`)
$effect(() => {
  if (known.includes('order') && Array.isArray(options.columns)) writing = board
})
const lines = $derived(
  !known.includes('order')
    ? undefined
    : Array.isArray(options.columns)
      ? options.columns
      : writing === board && !by
        ? []
        : undefined,
)

/** Begins with the lines of the kind, or with the columns that the person chose. */
function writeLines() {
  const field = by || 'state'
  const words = order.length > 0 ? order : (fields.find(({ name }) => name === field)?.words ?? [])
  const chosen = by || order.length > 0 ? undefined : startingLines[form.from]
  const next = chosen ?? [
    ...words.map((word) => ({ title: word, where: { [field]: word } })),
    { title: 'Everything else' },
  ]
  const { order: _, ...rest } = form.map('show', block)
  form.set(['show'], { [block]: { ...rest, columns: [...next] } })
}

/** The second line can be several fields, each with its own format. */
const notes = $derived(
  Array.isArray(options.note) ? options.note.map(columnOf) : text('note') ? [columnOf(text('note'))] : [],
)
function setNotes(next: Parts[]) {
  const short = next.map((part) => (part.format ? part : String(part.field)))
  form.option('note', short.length > 1 || next[0]?.format ? short : short[0])
}

const tonesNow = $derived(isMap(options.tones) ? options.tones : {})
function setTone(state: string, tone: string | undefined) {
  const next = { ...tonesNow }
  if (tone === undefined) delete next[state]
  else next[state] = tone
  form.option('tones', Object.keys(next).length > 0 ? next : undefined)
}
</script>

{#snippet field(option: string, label: string, hint?: string)}
  {#if has(option)}
    <Field {form} path={['show', block, option]} {label} {...hint && { hint }}>
      {#snippet children(attributes)}
        <Choose
          {attributes}
          value={text(option)}
          options={names}
          {free}
          none={unchosen(option)}
          onChange={(value) => form.option(option, value)}
        />
      {/snippet}
    </Field>
  {/if}
{/snippet}

{#snippet words(option: string, label: string, hint?: string)}
  {#if has(option)}
    <Field {form} path={['show', block, option]} {label} {...hint && { hint }}>
      {#snippet children(attributes)}
        <input
          {...attributes}
          value={text(option)}
          oninput={(event) => form.option(option, event.currentTarget.value)}
        >
      {/snippet}
    </Field>
  {/if}
{/snippet}

<Field {form} path={['show']} label="Show it as">
  {#snippet children(attributes)}
    <Choose
      {attributes}
      value={block}
      options={choices.blocks.map(({ name }): [string, string] => [name, blocks[name] ?? name])}
      onChange={(value) => form.chooseBlock(value)}
    />
  {/snippet}
</Field>

{#if lines}
  <FormRules {form} {block} {lines} {fields} {free} onInstead={() => (writing = undefined)} />
{:else if known.includes('order')}
  <Field {form} path={['show', block, 'columns']} label="A column for each">
    {#snippet children(attributes)}
      <Choose
        {attributes}
        value={by}
        options={names}
        {free}
        none={free ? 'The name of a field' : 'State'}
        onChange={(value) => form.option('columns', value)}
      />
    {/snippet}
  </Field>
  <fieldset tabindex="-1">
    <legend>Columns that are always there</legend>
    {#each order as word, at (word)}
      <div class="row word">
        <span>{word}</span>
        {#if at > 0}
          <button type="button" aria-label="Move {word} forward" onclick={() => forward(at)}>Forward</button>
        {/if}
        <button
          type="button"
          aria-label="Remove {word}"
          onclick={() => setOrder(order.filter((other) => other !== word))}
        >
          Remove
        </button>
      </div>
    {/each}
    <Field
      {form}
      path={['show', block, 'order']}
      label="Add a column"
      hint="Others come after these when something is in them."
    >
      {#snippet children(attributes)}
        <Choose
          {attributes}
          value=""
          options={others}
          free
          onChange={(value) => value && !order.includes(value) && setOrder([...order, value])}
        />
      {/snippet}
    </Field>
  </fieldset>
  {#if !form.hasResults}
    <button type="button" onclick={writeLines}>Write lines for the columns yourself</button>
  {/if}
{:else if known.includes('columns')}
  <fieldset tabindex="-1">
    <legend>Columns</legend>
    {#each columns as part, at (at)}
      {const column = $derived(columnOf(part))}
      <div class="row">
        <Field {form} path={['show', block, 'columns', at]} label="Column {at + 1}">
          {#snippet children(attributes)}
            <Choose
              {attributes}
              value={String(column.field ?? '')}
              options={names}
              {free}
              onChange={(value) => changeColumn(at, { field: value })}
            />
          {/snippet}
        </Field>
        <Field {form} path={['show', block, 'columns', at, 'title']} label="Its title">
          {#snippet children(attributes)}
            <input
              {...attributes}
              value={typeof column.title === 'string' ? column.title : ''}
              oninput={(event) =>
                changeColumn(at, { title: event.currentTarget.value || undefined })}
            >
          {/snippet}
        </Field>
        <Field {form} path={['show', block, 'columns', at, 'format']} label="Looks like">
          {#snippet children(attributes)}
            <Choose
              {attributes}
              value={lookOf(column)}
              options={looks}
              none="As it is"
              onChange={(value) => changeColumn(at, look(value))}
            />
          {/snippet}
        </Field>
        {#if column.format === 'money' || column.currency !== undefined}
          <Field {form} path={['show', block, 'columns', at, 'currency']} label="Currency">
            {#snippet children(attributes)}
              <input
                {...attributes}
                value={typeof column.currency === 'string' ? column.currency : ''}
                placeholder="USD"
                oninput={(event) =>
                  changeColumn(at, { currency: event.currentTarget.value || undefined })}
              >
            {/snippet}
          </Field>
        {/if}
        <div class="buttons">
          {#if at > 0}
            <button type="button" aria-label="Move column {at + 1} forward" onclick={() => moveUp(at)}>Forward</button>
          {/if}
          <button
            type="button"
            aria-label="Remove column {at + 1}"
            onclick={() => setColumns(columns.map(columnOf).filter((_, index) => index !== at))}
          >
            Remove
          </button>
        </div>
      </div>
    {/each}
    <Field {form} path={['show', block, 'columns']} label="Add a column">
      {#snippet children(attributes)}
          <Choose
            {attributes}
            value=""
            options={names}
            {free}
            none={free ? 'The name of a field' : 'Choose a field'}
            onChange={(value) => value && setColumns([...columns.map(columnOf), { field: value }])}
          />
      {/snippet}
    </Field>
  </fieldset>
{/if}

<div class="row">
  {@render field('title', 'First line')}
  {#if notes.length === 0 && has('note')}
    <Field {form} path={['show', block, 'note']} label="Second line">
      {#snippet children(attributes)}
        <Choose
          {attributes}
          value=""
          options={names}
          {free}
          none={free ? 'The name of a field' : 'Choose a field'}
          onChange={(value) => value && setNotes([{ field: value }])}
        />
      {/snippet}
    </Field>
  {/if}
  {@render field('state', 'State')}
</div>

{#if notes.length > 0}
  <fieldset tabindex="-1">
    <legend>Second line</legend>
    {#each notes as part, at (at)}
      <div class="row">
        <Field {form} path={['show', block, 'note', at]} label="Part {at + 1}">
          {#snippet children(attributes)}
            <Choose
              {attributes}
              value={String(part.field ?? '')}
              options={names}
              {free}
              onChange={(value) =>
                value && setNotes(notes.map((old, i) => (i === at ? { ...old, field: value } : old)))}
            />
          {/snippet}
        </Field>
        <Field {form} path={['show', block, 'note', at, 'format']} label="Part {at + 1} looks like">
          {#snippet children(attributes)}
            <Choose
              {attributes}
              value={typeof part.format === 'string' ? part.format : ''}
              options={formatPairs}
              none="As it fits"
              onChange={(format) =>
                setNotes(
                  notes.map((old, i) =>
                    i !== at ? old : format ? { ...old, format } : { field: String(old.field) },
                  ),
                )}
            />
          {/snippet}
        </Field>
        <button type="button" aria-label="Remove part {at + 1}" onclick={() => setNotes(notes.filter((_, i) => i !== at))}>
          Remove
        </button>
      </div>
    {/each}
    {#if !form.hasResults}
      <Field {form} path={['show', block, 'note']} label="Add to the second line">
        {#snippet children(attributes)}
          <Choose
            {attributes}
            value=""
            options={names}
            {free}
            none={free ? 'The name of a field' : 'Choose a field'}
            onChange={(value) => value && setNotes([...notes, { field: value }])}
          />
        {/snippet}
      </Field>
    {/if}
  </fieldset>
{/if}

{#if has('tones') && (block === 'board' || options.state !== undefined || options.tones !== undefined)}
  <fieldset tabindex="-1">
    <legend>Colours of the states</legend>
    {#each Object.entries(tonesNow) as [state, tone] (state)}
      <div class="row">
        <Field {form} path={['show', block, 'tones', state]} label={state}>
          {#snippet children(attributes)}
            <Choose
              {attributes}
              value={String(tone)}
              options={tonePairs}
              onChange={(value) => setTone(state, value)}
            />
          {/snippet}
        </Field>
        <button type="button" aria-label="Remove the colour of {state}" onclick={() => setTone(state, undefined)}>
          Remove
        </button>
      </div>
    {/each}
    <Field {form} path={['show', block, 'tones']} label="Add a state" hint="Such as Pending. Flab knows the usual ones.">
      {#snippet children(attributes)}
        <Choose
          {attributes}
          value=""
          options={[]}
          free
          onChange={(state) => state && setTone(state, 'attention')}
        />
      {/snippet}
    </Field>
  </fieldset>
{/if}

<div class="row">
  <!-- In a list or a board it is only for the second line, where each part says its own. -->
  {#if has('format') && (!['list', 'board'].includes(block) || options.format !== undefined)}
    <Field {form} path={['show', block, 'format']} label="Write values as">
      {#snippet children(attributes)}
        <Choose
          {attributes}
          value={text('format')}
          options={formatPairs}
          none="As it fits"
          onChange={(value) => form.option('format', value)}
        />
      {/snippet}
    </Field>
  {/if}
  {#if text('format') === 'money' || options.currency !== undefined}
    {@render words('currency', 'Currency', 'Such as EUR')}
  {/if}
  {@render words('limit', block === 'bars' ? 'Value of a full bar' : 'Limit to show')}
</div>
<div class="row">
  {@render words('empty', 'When there is nothing, say')}
  {#if form.isCommand || options.id !== undefined}
    {@render field('id', 'Id of a row', 'So that you can select one')}
  {/if}
</div>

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

  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 10px 12px;
  }

  .word {
    align-items: center;
  }

  .word > span {
    flex: 1 1 100px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .word > button {
    margin-top: 0;
  }

  .row:not(:has(*)) {
    display: none;
  }

  .row > button {
    margin-top: 28px;
  }

  .buttons {
    display: flex;
    flex: 1 0 100%;
    gap: 6px;
  }
</style>

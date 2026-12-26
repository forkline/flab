<script lang="ts" module>
import { newPanelPlace } from './panel-seed.ts'

/** What somebody wrote and didn't save. It stays until the browser tab is closed. */
interface Unsaved {
  folder: string
  draft: Parts
  base: string | null
}
const placeOf = (tool: string, into: string | undefined) =>
  into ? `panel form for ${into}` : tool ? `panel form ${tool}` : newPanelPlace
</script>

<script lang="ts">
import type { Product, SharedRecord } from '@forkline/flab-tool'
import type { Theme } from '@forkline/flab-tool/protocol'
import { tick, untrack } from 'svelte'
import type { Choices, Draft, Edit, Edits, FlabApi, LocalTool, MadePanel, Parts } from './api.ts'
import Choose from './Choose.svelte'
import Condition from './Condition.svelte'
import Conflict from './Conflict.svelte'
import type { Editor } from './editor.svelte.ts'
import Field from './Field.svelte'
import FormCommands from './FormCommands.svelte'
import FormNames from './FormNames.svelte'
import FormShow from './FormShow.svelte'
import Preview from './Preview.svelte'
import {
  type FieldOption,
  fieldsIn,
  folderFor,
  isMap,
  PanelForm,
} from './panel-form.svelte.ts'
import type { Services } from './Slot.svelte'
import { type Adds, titleOfKind } from './shared.ts'
import { visibly } from './visibly.ts'
import { type Watched, watched } from './watched.svelte.ts'

interface Props {
  api: FlabApi
  edits: Edits
  choices: Choices
  file: Draft
  /** The name of the folder. Empty for a new one. */
  tool: string
  tools: LocalTool[]
  adds: Adds
  editor: Editor
  services: Services
  theme: Theme
  product: Product | undefined
  /** It's done, and there is something to say. */
  onDone(words: string): void
  /** Reads the file again. */
  onReload(): void
  /** The workspace that this panel is made for. */
  into?:
    | {
        id: string
        title: string
        put(made: MadePanel): Promise<void>
        kept(unsaved: boolean): void
      }
    | undefined
}

const {
  api,
  edits,
  choices,
  file,
  tool,
  tools,
  adds,
  editor,
  services,
  theme,
  product,
  onDone,
  onReload,
  into,
}: Props = $props()

const form = untrack(() => new PanelForm(edits, api.commands, choices, tool, file))
const place = untrack(() => placeOf(tool, into?.id))
// One for a workspace is kept until it is saved, also when the tab is closed: the workspace says so.
const store = untrack(() => (into ? localStorage : sessionStorage))
const unsaved = readUnsaved()
if (unsaved) {
  form.draft = unsaved.draft
  form.folder = unsaved.folder
  form.base = unsaved.base
}
form.look(0)
$effect(() => () => form.close())

/** Those of the preview. The same one runs only once, however often the preview is built. */
const commands = $derived(form.tool ? form.output.for(form.tool) : api.commands)

let beside = $state<HTMLElement>()
let restored = $state(unsaved !== undefined)
let problem = $state<string>()
/** From the file on the disk to this form, and what stands for that file. */
let conflict = $state.raw<{ base: string | null; diff: string }>()
let named = $state(untrack(() => unsaved !== undefined && form.folder !== folderFor(form.text('title'))))

const first = untrack(() => JSON.stringify(form.isNew ? form.draft : file.draft))
const isChanged = $derived(JSON.stringify(form.draft) !== first)

function readUnsaved(): Unsaved | undefined {
  try {
    const kept = store.getItem(place)
    return kept === null ? undefined : JSON.parse(kept)
  } catch {
    return undefined
  }
}

$effect(() => {
  const { folder, draft, base } = form
  if (isChanged) store.setItem(place, JSON.stringify({ folder, draft, base }))
  else if (!restored) store.removeItem(place)
  untrack(() => into?.kept(isChanged || restored))
})

function startAgain() {
  store.removeItem(place)
  into?.kept(false)
  onReload()
}

// The kinds and fields to choose from

/** A panel that runs no command can be a part of the workspace itself. */
const needsTool = $derived(Object.keys(form.map('commands')).length > 0)
const inFile = $derived(into !== undefined && !needsTool)
const isTaken = $derived(
  form.isNew && !inFile && tools.some(({ name }) => name === `local/${form.folder}`),
)

const kinds = $derived<[string, string][]>([
  ...choices.kinds.map(({ name }): [string, string] => [name, titleOfKind(name, adds)]),
  ...adds.kinds.map(({ name }): [string, string] => [name, `${titleOfKind(name, adds)} (${name})`]),
])
const newCommand = '+'
const sources = $derived<[string, string][]>([
  ...kinds,
  ...Object.keys(form.map('commands')).map((name): [string, string] => [name, `The command “${name}”`]),
  ...(Object.keys(form.map('commands')).length === 0
    ? [[newCommand, 'What a command prints…'] as [string, string]]
    : []),
])

const isShared = $derived(form.from.includes('/') && !form.from.startsWith('flab/'))
/** What there is of the kind that the form asks for now. */
let things = $state.raw<Watched<SharedRecord[]>>()
$effect(() => {
  const kind = form.from
  const wanted = isShared
  const now = watched(api, async (reader) =>
    wanted ? ((await reader.list(kind, null)) as SharedRecord[]) : [],
  )
  things = now
  return () => now.close()
})

/** The fields of what it asks for: known ones of Flab's kinds, and otherwise those that are there. */
const fields = $derived.by<FieldOption[]>(() => {
  if (form.kind) {
    return form.kind.fields.map(({ name, holds, words = [] }) => ({
      name,
      isTime: holds === 'time',
      words,
    }))
  }
  if (form.isCommand) return fieldsIn((form.output.rows[form.from] ?? []).map(({ data }) => data))
  return fieldsIn((things?.value ?? []).map(({ data }) => data))
})
const isFree = $derived(form.kind === undefined)
const names = $derived(fields.map(({ name }) => name))
const numbers = $derived(
  form.kind?.fields.filter(({ holds }) => holds === 'number').map(({ name }) => name) ?? names,
)
/** What a row of the answer has. */
const shown = $derived(form.hasResults ? form.results() : fields)

function chooseFrom(from: string) {
  if (from !== newCommand) {
    const next = choices.kinds.find(({ name }) => name === from)?.fields
    const known = next?.map(({ name }) => ({ name, isTime: false, words: [] })) ?? []
    return form.chooseFrom(from, known)
  }
  form.set(['commands', 'data'], '')
  form.chooseFrom('data', [])
}

// Which ones

const where = $derived(Object.keys(form.map('query', 'where')))
const examples = (field: string) => [
  ...Object.keys(form.map('inputs')).map((name) => `{${name}}`),
  ...(fields.find(({ name }) => name === field)?.words ?? []),
]

// Groups and measures

const group = $derived(form.get('query', 'group'))
/** A list or a board shows each one, so groups and measures are only there if the file has them. */
const isEach = $derived(
  ['list', 'board'].includes(form.block) &&
    group === undefined &&
    form.get('query', 'measure') === undefined,
)
const groupField = $derived(isMap(group) ? (Object.keys(group)[0] ?? '') : form.text('query', 'group'))
const step = $derived(isMap(group) ? String(Object.values(group)[0]) : '')
const isTime = (field: string) => fields.some(({ name, isTime }) => name === field && isTime)

function setGroup(field: string, by: string) {
  const value = field && (by ? { [field]: by } : field)
  form.set(['query', 'group'], value || undefined)
}

const measure = $derived(form.get('query', 'measure'))
const how = $derived(isMap(measure) ? (Object.keys(measure)[0] ?? '') : form.text('query', 'measure'))
const measured = $derived(isMap(measure) ? String(Object.values(measure)[0]) : '')
const measureWords: Record<string, string> = {
  sum: 'The sum of a field',
  average: 'The average of a field',
  min: 'The smallest value of a field',
  max: 'The largest value of a field',
}
const measures = $derived<[string, string][]>([
  ['count', 'How many there are'],
  ...choices.measures.map((name): [string, string] => [name, measureWords[name] ?? name]),
])

function setMeasure(how: string, field: string) {
  const value = how === 'count' || how === '' ? how : { [how]: field || (numbers[0] ?? '') }
  form.set(['query', 'measure'], value || undefined)
}

const sort = $derived(form.text('query', 'sort'))
const sortField = $derived(sort.replace(/^-/, ''))
const setSort = (field: string, isDown: boolean) =>
  form.set(['query', 'sort'], field ? (isDown ? `-${field}` : field) : undefined)

/** What the form has no field for. */
const others = $derived(
  Object.keys(form.draft).filter(
    (name) =>
      !['kind', 'title', 'inputs', 'selects', 'commands', 'reads', 'query', 'show'].includes(name),
  ),
)

// Saving

/** Enter takes what is in a field. It would be a surprise if it saved the whole form. */
function onKeydown(event: KeyboardEvent) {
  if (event.key !== 'Enter' || !(event.target instanceof HTMLInputElement)) return
  event.preventDefault()
  event.target.dispatchEvent(new Event('change', { bubbles: true }))
}

async function save(event?: Event, base = form.base) {
  event?.preventDefault()
  problem = undefined
  if (!form.folder) {
    problem = 'Give it a title or a folder first.'
    return document.getElementById('panel-title')?.querySelector('input')?.focus()
  }
  if (isTaken) {
    problem = `There is already a tool in tools/${form.folder}. Choose another folder.`
    return
  }
  if (form.mistakes.length > 0) {
    problem = 'Something isn’t right yet, so nothing was saved.'
    return document.querySelector<HTMLElement>('form [aria-invalid]')?.focus()
  }
  const draft = $state.snapshot(form.draft) as Parts
  if (inFile) return putInto(undefined, draft)
  await run({ do: 'save', draft, base }, 'Save this panel?', 'Save it', `Saved the panel “${form.text('title')}”.`)
}

const mapOf = (part: unknown) => (isMap(part as Parts) ? (part as Record<string, string>) : {})

/** Puts the panel into the workspace that it was made for: as its own, or as a tool. */
async function putInto(folder: string | undefined, draft: Parts) {
  if (!into) return
  const inputs = mapOf(draft.inputs)
  const selects = mapOf(draft.selects)
  const { kind: _, title, commands: __, ...rest } = draft
  const entry = {
    ...rest,
    title,
    ...(rest.inputs !== undefined && {
      inputs: Object.fromEntries(Object.entries(inputs).map(([name, kind]) => [name, { kind }])),
    }),
  }
  const made: MadePanel = {
    name: folder ?? (form.folder || 'panel'),
    ...(!folder && { entry }),
    inputs,
    selects,
  }
  try {
    await into.put(made)
  } catch (error) {
    problem = error instanceof Error ? error.message : String(error)
    return
  }
  form.close()
  restored = false
  store.removeItem(place)
  into.kept(false)
}

const toCode = () =>
  !isChanged &&
  run(
    { do: 'to_code', base: form.base },
    'Turn this panel into code?',
    'Turn it into code',
    `“${form.text('title')}” is code now.`,
    'You get a main.ts that shows the same. From then on you change it in your editor, and not with this form.',
  )

/** When a button goes away with its part, the keyboard goes on from the parts around it. */
async function onClick({ target }: MouseEvent) {
  if (!(target instanceof HTMLButtonElement)) return
  const group = target.closest('fieldset')
  await tick()
  if (!target.isConnected) group?.focus()
}

async function run(edit: Edit, title: string, yes: string, words: string, about?: string) {
  problem = undefined
  try {
    const wish = { tool: form.folder, edit, title, yes, ...(about && { about }) }
    const how = await editor.do(wish)
    if (how === 'no') return
    if (how === 'same') return onDoneWith('Nothing was different, so there was nothing to save.')
    if (how === 'done') return onDoneWith(words)
    conflict = how
  } catch (error) {
    problem = String(error)
  }
}

function onDoneWith(words: string) {
  if (into) return void putInto(form.folder, $state.snapshot(form.draft) as Parts)
  form.close()
  restored = false
  store.removeItem(place)
  onDone(words)
}
</script>

<div class="page">
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_click_events_have_key_events (it only helps the fields and buttons in it) -->
  <form
    onsubmit={save}
    onkeydown={onKeydown}
    onclick={onClick} novalidate aria-label={form.isNew ? 'New panel' : `Change ${file.draft?.title}`}>
    {#if file.blocked && !inFile}
      <p class="note" role="status">You can try things here, but not save them now: {visibly(file.blocked)}</p>
    {/if}
    {#if restored}
      <div class="note" role="status">
        <p>This is what you wrote here before and didn’t save.</p>
        <button type="button" onclick={startAgain}>Start again</button>
      </div>
    {/if}

    <section aria-labelledby="part-what">
      <h2 id="part-what" class="panel-title">What it is</h2>
      <div id="panel-title">
        <Field {form} path={['title']} label="Title">
          {#snippet children(attributes)}
            <input
              {...attributes}
              value={form.text('title')}
              autocomplete="off"
              oninput={(event) => {
                const title = event.currentTarget.value
                form.set(['title'], title)
                if (form.isNew && !named) form.folder = folderFor(title)
              }}
            >
          {/snippet}
        </Field>
      </div>
      {#if into}
        <p class="where" role="status">
          {#if needsTool}
            This panel runs a command, so it becomes a tool in <code>tools/{form.folder || '…'}</code> and
            is put into “{into.title}”: a workspace never holds anything that runs on your computer.
          {:else}
            This panel goes into “{into.title}” itself, as it runs no command. It is a part of that
            workspace and isn’t listed in Tools.
          {/if}
        </p>
      {/if}
      {#if form.isNew && !inFile}
        <Field {form} path={['folder']} label="Folder" hint="In the folder tools of your Flab repository. You can’t change it here later.">
          {#snippet children(attributes)}
            <input
              {...attributes}
              value={form.folder}
              autocomplete="off"
              spellcheck="false"
              oninput={(event) => {
                form.folder = event.currentTarget.value.trim()
                named = form.folder !== ''
                form.look()
              }}
            >
          {/snippet}
        </Field>
        {#if isTaken}
          <p class="note" role="status">There is already a tool in tools/{form.folder}.</p>
        {/if}
      {/if}
    </section>

    <section aria-labelledby="part-asks">
      <h2 id="part-asks" class="panel-title">What it asks for</h2>
      <Field {form} path={['query', 'from']} label="Show">
        {#snippet children(attributes)}
          <Choose {attributes} value={form.from} options={sources} onChange={chooseFrom} />
        {/snippet}
      </Field>
      <FormCommands {form} />

      <fieldset tabindex="-1">
        <legend>What it follows</legend>
        <p class="small quiet">
          The panel shows what belongs to the thing that is selected, such as a product.
        </p>
        <FormNames
          {form}
          part="inputs"
          add="Follow one more kind"
          {kinds}
          onAdded={(name, kind) => form.useInput(name, kind)}
          onRemoved={(name) => form.forgetInput(name)}
        />
      </fieldset>

      <fieldset tabindex="-1">
        <legend>Only some of them</legend>
        {#each where as field (field)}
          <Condition
            {form}
            path={['query', 'where', field]}
            {field}
            isTime={isTime(field)}
            examples={examples(field)}
            remove="Remove the condition for {visibly(field)}"
          />
        {/each}
        <Field {form} path={['query', 'where']} label="Add a condition for a field">
          {#snippet children(attributes)}
              <Choose
                {attributes}
                value=""
                options={names.filter((name) => !where.includes(name))}
                free={isFree}
                none={isFree ? 'The name of a field' : 'Choose a field'}
                onChange={(field) =>
                  field && form.set(['query', 'where', field], isTime(field) ? { older_than: '30d' } : '')}
              />
          {/snippet}
        </Field>
        {#if form.from === 'flab/ticket'}
          <label class="notes">
            <input
              type="checkbox"
              checked={form.get('reads') !== undefined}
              onchange={(event) =>
                form.set(['reads'], event.currentTarget.checked ? ['flab/work'] : undefined)}
            >
            Also read my work items, for what I noted on the work of a ticket
          </label>
        {/if}
        {#if form.get('query', 'since') !== undefined || (!form.isCommand && form.kind?.since !== false)}
          <Field {form} path={['query', 'since']} label="How far back" hint="Such as 24h, 7d or 4w. Empty means all.">
            {#snippet children(attributes)}
              <input
                {...attributes}
                value={form.text('query', 'since')}
                autocomplete="off"
                oninput={(event) =>
                  form.set(['query', 'since'], event.currentTarget.value.trim() || undefined)}
              >
            {/snippet}
          </Field>
        {/if}
      </fieldset>

      {#if !isEach}
      <div class="row">
        <Field {form} path={['query', 'group']} label="Group by">
          {#snippet children(attributes)}
            <Choose
              {attributes}
              value={groupField}
              options={names}
              free={isFree}
              none={isFree ? '' : 'Don’t group them'}
              onChange={(field) => setGroup(field, isTime(field) ? 'day' : '')}
            />
          {/snippet}
        </Field>
        {#if groupField && (step || isTime(groupField) || isFree)}
          <Field {form} path={['query', 'group', groupField]} label="One row for each">
            {#snippet children(attributes)}
              <Choose
                {attributes}
                value={step}
                options={[['day', 'Day'], ['week', 'Week']]}
                none="Value"
                onChange={(by) => setGroup(groupField, by)}
              />
            {/snippet}
          </Field>
        {/if}
      </div>
      <div class="row">
        <Field {form} path={['query', 'measure']} label="Measure">
          {#snippet children(attributes)}
            <Choose
              {attributes}
              value={how}
              options={measures}
              none={groupField ? 'Not set, so it counts them' : 'Nothing, show each one'}
              onChange={(how) => setMeasure(how, measured)}
            />
          {/snippet}
        </Field>
        {#if isMap(measure)}
          <Field {form} path={['query', 'measure', how]} label="Of the field">
            {#snippet children(attributes)}
              <Choose
                {attributes}
                value={measured}
                options={numbers}
                free={isFree}
                onChange={(field) => setMeasure(how, field)}
              />
            {/snippet}
          </Field>
        {/if}
      </div>
      {/if}
      <div class="row">
        <Field {form} path={['query', 'sort']} label="Sort by">
          {#snippet children(attributes)}
            <Choose
              {attributes}
              value={sortField}
              options={shown.map(({ name }) => name)}
              free={isFree}
              none={isFree ? '' : 'The usual order'}
              onChange={(field) => setSort(field, sort.startsWith('-'))}
            />
          {/snippet}
        </Field>
        {#if sortField}
          <Field {form} path={['query', 'sort', 'order']} label="Begin with">
            {#snippet children(attributes)}
              <Choose
                {attributes}
                value={sort.startsWith('-') ? 'down' : 'up'}
                options={[
                  ['up', isTime(sortField) ? 'Oldest' : 'Smallest'],
                  ['down', isTime(sortField) ? 'Newest' : 'Largest'],
                ]}
                onChange={(order) => setSort(sortField, order === 'down')}
              />
            {/snippet}
          </Field>
        {/if}
        <Field {form} path={['query', 'limit']} label="At most">
          {#snippet children(attributes)}
            <input
              {...attributes}
              inputmode="numeric"
              value={form.text('query', 'limit')}
              placeholder="100 rows"
              autocomplete="off"
              oninput={(event) =>
                form.set(['query', 'limit'], event.currentTarget.value.trim() || undefined)}
            >
          {/snippet}
        </Field>
      </div>
    </section>

    <section aria-labelledby="part-shows">
      <h2 id="part-shows" class="panel-title">How it looks</h2>
      <FormShow {form} fields={shown} free={isFree && !form.hasResults} />
      <fieldset tabindex="-1">
        <legend>What others can follow</legend>
        <p class="small quiet">
          When you select a row, tools that follow this kind show it.
        </p>
        <FormNames {form} part="selects" add="Let others follow a kind" {kinds} />
      </fieldset>
    </section>

    {#if others.length > 0}
      <p>
        The file also has <code>{visibly(others.join(', '))}</code>. This form leaves
        {others.length === 1 ? 'it' : 'them'} as {others.length === 1 ? 'it is' : 'they are'}.
      </p>
    {/if}

    <div class="end">
      <div role="status">
        {#each form.others as { message, fix } (message + fix)}
          <p class="note">{visibly(message)} {visibly(fix)}</p>
        {/each}
        {#if form.mistakes.length > form.others.length}
          <p class="note">
            {form.mistakes.length === 1 ? 'One thing is' : `${form.mistakes.length} things are`} not
            right yet. You see it at the field.
          </p>
        {/if}
      </div>
      {#if form.preview?.lost.length}
        <div class="note" role="status">
          <p>If you save this, these comments go away:</p>
          <pre>{visibly(form.preview.lost.join('\n'))}</pre>
        </div>
      {/if}
      {#if form.problem}<p class="note" role="status">{visibly(form.problem)}</p>{/if}
      {#if conflict}
        <Conflict
          changes={conflict.diff}
          onReload={startAgain}
          onOverwrite={() => {
            const base = conflict?.base ?? null
            conflict = undefined
            void save(undefined, base)
          }}
        />
      {/if}
      {#if problem}<p class="note" role="alert">{visibly(problem)}</p>{/if}
    </div>
    <!-- The form is long, so this stays in sight. -->
    <div class="buttons">
      <button type="submit" class="main" aria-disabled={form.mistakes.length > 0}>
        {inFile ? 'Put it into the workspace' : 'Save'}
      </button>
      {#if !form.isNew}
        <button type="button" onclick={toCode} aria-disabled={isChanged}>Turn into code</button>
      {/if}
      <button type="button" class="see" onclick={() => beside?.scrollIntoView()}>See the preview</button>
    </div>
    {#if !form.isNew && isChanged}
      <p class="small quiet">Save your changes before you turn it into code.</p>
    {/if}
  </form>

  <div class="beside" bind:this={beside}>
    <Preview
      {api}
      tool={form.tool}
      said={!form.tool
        ? 'The preview appears here when nothing is missing any more.'
        : form.mistakes.length > 0 || form.problem
          ? 'This is the last preview without a mistake.'
          : 'A preview with your real data. It isn’t saved yet.'}
      {commands}
      {services}
      {theme}
      {adds}
      {product}
    />
    <details open>
      <summary>The file</summary>
      <p class="small quiet">
        {#if inFile}
          As a tool it would read like this. In the workspace it is one entry of its panels.
        {:else}
          <code>tools/{form.folder || '…'}/extension.yaml</code>
        {/if}
      </p>
      <pre>{visibly(form.preview?.text ?? '')}</pre>
    </details>
  </div>
</div>

<style>
  .where {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .notes {
    display: flex;
    gap: 8px;
    align-items: center;
    min-height: 44px;
  }

  .page {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: var(--flab-space-gap);
    align-items: start;
  }

  form,
  section,
  .end {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 14px;
  }

  form {
    gap: var(--flab-space-gap);
  }

  section {
    padding: 14px var(--flab-space-panel) 18px;
    border: var(--flab-shape-border) solid var(--flab-line);
    border-radius: var(--flab-shape-panel);
    background: var(--flab-panel);
    box-shadow: var(--flab-shape-shadow);
  }

  .beside {
    position: sticky;
    top: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--flab-space-gap);
  }

  fieldset {
    display: grid;
    gap: 10px;
    min-width: 0;
    margin: 0;
    padding: 6px 0 0 14px;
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

  .note {
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
    overflow-wrap: anywhere;
  }

  .note + .note {
    margin-top: 8px;
  }

  div.note {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 6px 12px;
  }

  .note button {
    background: var(--flab-panel);
    color: var(--flab-text);
  }

  .buttons {
    position: sticky;
    bottom: 0;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    padding: 10px 0;
    background: var(--flab-background);
  }

  .see {
    display: none;
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }

  code,
  pre {
    font: var(--flab-type-size-code) / 1.5 var(--flab-type-code);
  }

  pre {
    margin: 0;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  details {
    padding: 4px var(--flab-space-panel) 14px;
    border: var(--flab-shape-border) solid var(--flab-line);
    border-radius: var(--flab-shape-panel);
    background: var(--flab-panel);
  }

  details pre {
    margin-top: 8px;
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
  }

  summary {
    min-height: 44px;
    font-weight: 600;
    line-height: 44px;
    cursor: pointer;
  }

  @media (width < 1000px) {
    .page {
      grid-template-columns: minmax(0, 1fr);
    }

    .beside {
      position: static;
    }

    .see {
      display: block;
    }
  }
</style>

<script lang="ts">
/**
 * What a connection gets, for a new one and for one that is there. Most people choose one of the
 * things that its connector offers. All that few need is behind “More options”.
 */
import { untrack } from 'svelte'
import type { Connector, Known, NewConnection, Setting } from '../connections.ts'
import FormField from '../form/FormField.svelte'
import { leadTo } from '../form/lead.ts'
import More from '../form/More.svelte'
import { visibly } from '../visibly.ts'
import { asName, drafts, freeName, isTick } from './connection-form.ts'

interface Props {
  connector: Connector
  /** Those that are taken. */
  names: string[]
  /** The one to change. */
  connection: Known | undefined
  /** Asks only for what is missing. */
  isSetUp?: boolean
  /** The name that something asks for. */
  wantedName?: string | undefined
  /** Fails with why Flab refuses it. */
  onSave(name: string, wanted: NewConnection): Promise<void>
}

const { connector, names, connection, isSetUp = false, wantedName, onSave }: Props = $props()
const id = $props.id()

const shared = untrack(() => connection?.shared ?? undefined)
const mine = untrack(() => (connection?.other ? undefined : (connection?.mine ?? undefined)))
/** Whether some values are only here and others in the file. */
const isTwoSided = Object.keys(mine?.settings ?? {}).length > 0 && shared !== undefined

/** What was written before the person looked at something else. */
const place = untrack(
  () => `${connector.name} ${connection?.name ?? ''} ${connection?.base} ${isSetUp} ${wantedName}`,
)
const draft = drafts.get(place)

const settings = $state(
  draft?.settings ??
    untrack(() =>
      Object.fromEntries(
        connector.settings.map(({ name, choices }) => [
          name,
          connection?.settings?.[name] ?? choices[0] ?? '',
        ]),
      ),
    ),
)
const offers = untrack(() => (isSetUp ? [] : (connector.offers ?? [])))
const isOffer = (at: number) =>
  Object.entries(offers[at]?.settings ?? {}).every(([name, value]) => settings[name] === value)
const OWN = 'own'
/** One of the offers by its place, or the person's own choice. */
let wanted = $state(
  draft?.wanted ?? untrack(() => (connection ? usual(offers.findIndex((_, at) => isOffer(at))) : usual(0))),
)
function usual(at: number) {
  return offers[at] ? String(at) : OWN
}
const offer = $derived(wanted === OWN ? undefined : offers[Number(wanted)])
untrack(() => {
  if (!draft && !connection) fillIn()
})

/** What the offer says takes the place of what was there. */
function fillIn() {
  for (const [name, value] of Object.entries(offer?.settings ?? {})) settings[name] = value
}

/** The name that the person gave it. Until then it is called like what it shows. */
let chosenTitle = $state(draft?.title ?? untrack(() => connection?.title))
const title = $derived(chosenTitle ?? offer?.title ?? connector.title)
/** The name of the file, once. Tools and the approval know the connection by it. */
let chosenName = $state(draft?.name ?? untrack(() => wantedName))
const name = $derived(connection?.name ?? chosenName ?? freeName(title, connector.name, names))

const fields = $derived(
  connector.settings.filter((one) =>
    isSetUp ? connection?.lacks?.includes(one.name) : !(offer && one.name in offer.settings),
  ),
)
const isMore = (one: Setting) => !isSetUp && !!one.more
const first = $derived(fields.filter((one) => !isMore(one)))
const more = $derived(fields.filter(isMore))

/** Those that go back to what the file says. */
let reset = $state<string[]>(draft?.reset ?? [])
let wrong = $state<Record<string, string>>({})
let problem = $state<string>()
let busy = $state(false)
let isOpen = $state(false)

$effect(() => {
  const now = { settings: { ...settings }, wanted, title: chosenTitle, name: chosenName, reset }
  drafts.set(place, now)
})

const inFile = (name: string) =>
  shared?.settings[name] || connector.settings.find((one) => one.name === name)?.choices[0] || ''
const isOnlyHere = (name: string) => name in (mine?.settings ?? {}) && !reset.includes(name)

function backToFile(name: string) {
  settings[name] = inFile(name)
  reset = [...reset, name]
  // The button that was pressed is gone.
  document.getElementById(`${id}-${name}`)?.focus()
}

/** What is missing, said beside its field. A bubble of the browser would cover what is around it. */
function look(): Record<string, string> {
  const found: Record<string, string> = {}
  for (const { name, optional, choices, hint } of fields)
    if (!optional && choices.length === 0 && !settings[name]?.trim())
      found[name] = hint ? 'Fill this in, as in the example.' : 'Fill this in.'
  if (!shared && !isSetUp && !title.trim()) found.title = 'Give it a name.'
  if (!connection && !/^[a-z][a-z0-9-]*$/.test(name))
    found.name = 'Use small letters, digits and dashes, and begin with a letter.'
  return found
}

async function save(event: Event) {
  event.preventDefault()
  if (busy) return
  problem = undefined
  wrong = look()
  const [missing] = Object.keys(wrong)
  if (missing) {
    if (more.some((one) => one.name === missing) || missing === 'title' || missing === 'name')
      isOpen = true
    await leadTo(`${id}-${missing}`)
    return
  }
  busy = true
  // What was left as the file has it after "Back to the file" isn't named, and what was changed
  // after it is.
  const back = reset.filter((name) => settings[name] === inFile(name))
  const said = connector.settings
    .filter(({ name }) => !isSetUp || connection?.lacks?.includes(name))
    .filter(({ name }) => !back.includes(name) && (!isSetUp || settings[name]))
    .map(({ name }) => [name, settings[name] ?? ''])
  const saved = {
    uses: connector.name,
    ...(shared || isSetUp ? {} : { title: title.trim() }),
    settings: Object.fromEntries(said),
    reset: back,
  }
  try {
    await onSave(name, { connection: saved, base: connection?.base ?? null })
    drafts.delete(place)
  } catch (error) {
    problem = String(error)
  }
  busy = false
}
</script>

{#snippet field(one: Setting)}
  {const { name, title, hint, advice, optional, choices } = $derived(one)}
  <div class="group">
    {#if isTick(choices)}
      <div>
        <label class="choice">
          <input
            id="{id}-{name}"
            type="checkbox"
            checked={settings[name] === 'yes'}
            aria-describedby={advice ? `${id}-${name}-help` : undefined}
            onchange={(event) => (settings[name] = event.currentTarget.checked ? 'yes' : 'no')}
          >
          {visibly(title)}
        </label>
        {#if advice}<p id="{id}-{name}-help" class="help small quiet">{visibly(advice)}</p>{/if}
      </div>
    {:else}
    <FormField
      id="{id}-{name}"
      label={title}
      {optional}
      help={advice}
      example={choices.length === 0 ? (hint ?? undefined) : undefined}
      error={wrong[name]}
    >
      {#snippet children(describes)}
        {#if choices.length > 0}
          <select id="{id}-{name}" bind:value={settings[name]} aria-describedby={describes}>
            {#each choices as choice (choice)}<option value={choice}>{visibly(asName(choice))}</option>{/each}
          </select>
        {:else}
          <input
            id="{id}-{name}"
            spellcheck="false"
            autocomplete="off"
            autocapitalize="off"
            bind:value={settings[name]}
            oninput={() => delete wrong[name]}
            aria-describedby={describes}
            aria-invalid={wrong[name] ? true : undefined}
          >
        {/if}
      {/snippet}
    </FormField>
    {/if}
    {#if isTwoSided && !isSetUp && isOnlyHere(name)}
      <p class="from small quiet">
        Only here. Shared: {inFile(name) ? `“${visibly(inFile(name))}”` : 'nothing'}.
        <button type="button" aria-label="Use the shared one: {title}" onclick={() => backToFile(name)}>
          Use the shared one
        </button>
      </p>
    {/if}
  </div>
{/snippet}

<form novalidate class="card" onsubmit={save}>
  {#if connection?.other}
    <p class="note" role="status">The shared file uses another connector now. Saving replaces what you set before.</p>
  {/if}
  {#if offers.length > 0}
    <fieldset class="offers">
      <legend>What do you want to see?</legend>
      {#each offers as { title }, at (title)}
        <label class="choice">
          <input type="radio" name="{id}-offer" value={String(at)} bind:group={wanted} onchange={fillIn}>
          {visibly(title)}
        </label>
      {/each}
      <label class="choice">
        <input type="radio" name="{id}-offer" value={OWN} bind:group={wanted}>
        Something else…
      </label>
    </fieldset>
  {/if}
  {#if isSetUp && first.length === 0}<p>Nothing is missing.</p>{/if}
  {#each first as one (one.name)}{@render field(one)}{/each}
  {#if !isSetUp}
    <More label="More options" bind:open={isOpen}>
      {#each more as one (one.name)}{@render field(one)}{/each}
      {#if !shared}
        <FormField id="{id}-title" label="Name" error={wrong.title}>
          {#snippet children(describes)}
            <input
              id="{id}-title"
              value={title}
              oninput={(event) => {
                chosenTitle = event.currentTarget.value
                delete wrong.title
              }}
              aria-describedby={describes}
              aria-invalid={wrong.title ? true : undefined}
            >
          {/snippet}
        </FormField>
      {/if}
      {#if !connection}
        <FormField id="{id}-name" label="File name" help="connections/{name}.yaml" error={wrong.name}>
          {#snippet children(describes)}
            <input
              id="{id}-name"
              spellcheck="false"
              autocomplete="off"
              autocapitalize="off"
              value={name}
              oninput={(event) => {
                chosenName = event.currentTarget.value
                delete wrong.name
              }}
              aria-describedby={describes}
              aria-invalid={wrong.name ? true : undefined}
            >
          {/snippet}
        </FormField>
      {/if}
    </More>
  {/if}
  {#if problem}<p class="note" role="alert">{visibly(problem)}</p>{/if}
  <p class="small quiet">
    With “{connection ? 'Save' : 'Add'}” you allow it: Flab uses it with your sign-ins while you look at
    what it gives.
  </p>
  <div class="buttons">
    <button class="main" aria-disabled={busy}>{busy ? 'Saving…' : connection ? 'Save' : 'Add'}</button>
    <a class="button" href="#settings/connections" onclick={() => drafts.delete(place)}>Cancel</a>
  </div>
</form>

<style>
  .offers {
    gap: 0;
  }

  .from button {
    margin-left: 6px;
  }
</style>

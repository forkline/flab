<script lang="ts">
import { untrack } from 'svelte'
import type { Connector, Known, NewConnection } from './connections.ts'
import { visibly } from './visibly.ts'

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
  /** There is a shared file to speak of. */
  hasFile: boolean
  /** Fails with why Flab refuses it. */
  onSave(name: string, wanted: NewConnection): Promise<void>
}

const {
  connector,
  names,
  connection,
  isSetUp = false,
  wantedName,
  hasFile,
  onSave,
}: Props = $props()
const id = $props.id()

const shared = untrack(() => connection?.shared ?? undefined)
const mine = untrack(() => (connection?.other ? undefined : (connection?.mine ?? undefined)))
/** Whether some values are only here and others in the file. */
const isTwoSided = Object.keys(mine?.settings ?? {}).length > 0 && shared !== undefined

/** All of them, or only what is needed and nobody has said. */
const fields = untrack(() =>
  connector.settings.filter(({ name }) => !isSetUp || connection?.lacks?.includes(name)),
)

const missing = $derived(connector.programs.filter(({ path }) => path === null))

let title = $state(untrack(() => connection?.title ?? connector.title))
const settings = $state(
  untrack(() =>
    Object.fromEntries(
      connector.settings.map(({ name, choices }) => [
        name,
        connection?.settings?.[name] ?? choices[0] ?? '',
      ]),
    ),
  ),
)
/** Those that go back to what the file says. */
let reset = $state<string[]>([])
/** The name of the file, once. Tools and the approval know the connection by it. */
let chosenName = $state<string | undefined>(untrack(() => wantedName))
const name = $derived(connection?.name ?? chosenName ?? freeName(title))
let problem = $state<string>()
let busy = $state(false)

function freeName(title: string) {
  const letters = title.normalize('NFKD').replace(/\p{M}/gu, '')
  const plain = letters.toLowerCase().replace(/[^a-z0-9]+/g, '-')
  const base = plain.replace(/^[^a-z]+|-+$/g, '').slice(0, 40).replace(/-+$/, '') || connector.name
  for (let number = 1; ; number++) {
    const one = number === 1 ? base : `${base}-${number}`
    if (!names.includes(one)) return one
  }
}

const inFile = (name: string) =>
  shared?.settings[name] || connector.settings.find((one) => one.name === name)?.choices[0] || ''

const isOnlyHere = (name: string) => name in (mine?.settings ?? {}) && !reset.includes(name)

function backToFile(name: string) {
  settings[name] = inFile(name)
  reset = [...reset, name]
  // The button that was pressed is gone.
  document.getElementById(`${id}-${name}`)?.focus()
}

async function save(event: Event) {
  event.preventDefault()
  if (busy) return
  busy = true
  problem = undefined
  // What was left as the file has it after "Back to the file" isn't named, and what was changed
  // after it is.
  const back = reset.filter((name) => settings[name] === inFile(name))
  const said = fields
    .filter(({ name }) => !back.includes(name) && (!isSetUp || settings[name]))
    .map(({ name }) => [name, settings[name] ?? ''])
  const wanted = {
    uses: connector.name,
    ...(shared || isSetUp ? {} : { title: title.trim() }),
    settings: Object.fromEntries(said),
    reset: back,
  }
  await onSave(name, { connection: wanted, base: connection?.base ?? null }).catch((error) => {
    problem = String(error)
  })
  busy = false
}
</script>

<form onsubmit={save}>
  {#if connection?.other}
    <p class="note" role="status">
      The file uses another connector than what you set before, so that isn’t used. Saving replaces
      it.
    </p>
  {/if}
  <!-- What it needs before any field: without the program, nothing that is written helps. -->
  {#each missing as { name, install } (name)}
    <p class="note" role="status">
      It needs <code>{visibly(name)}</code>, which isn’t on this computer. {visibly(install)}
    </p>
  {/each}
  {#if isSetUp || shared}
    <p>
      <strong>{visibly(connection?.title ?? title)}</strong>
      {isSetUp
        ? fields.length === 0
          ? 'has nothing that is missing.'
          : 'needs this from you. Everything else is set.'
        : 'has its name and connector from the file in your Flab repository.'}
    </p>
  {:else}
    <div class="field">
      <label for="{id}-title">Title</label>
      <input id="{id}-title" required bind:value={title} aria-describedby="{id}-title-hint" />
      <p id="{id}-title-hint" class="quiet small">What you see below the tools that show what it gives.</p>
    </div>
  {/if}
  {#each fields as { name, title, hint, advice, optional, choices, yours } (name)}
    {const describes = $derived(`${id}-${name}-hint ${id}-${name}-advice ${id}-${name}-from`)}
    <div class="field">
      <label id="{id}-{name}-label" for="{id}-{name}">{visibly(title)}{optional ? ' (can be empty)' : ''}</label>
      {#if choices.length > 0}
        <select id="{id}-{name}" bind:value={settings[name]} aria-describedby={describes}>
          {#each choices as choice (choice)}<option value={choice}>{visibly(choice)}</option>{/each}
        </select>
      {:else}
        <input
          id="{id}-{name}"
          required={!optional}
          spellcheck="false"
          autocomplete="off"
          autocapitalize="off"
          bind:value={settings[name]}
          aria-describedby={describes}
        />
        {#if hint}<p id="{id}-{name}-hint" class="quiet small">Such as <code>{visibly(hint)}</code></p>{/if}
      {/if}
      {#if advice}<p id="{id}-{name}-advice" class="quiet small">{visibly(advice)}</p>{/if}
      {#if yours && hasFile}
        <p class="quiet small">About you, so it is kept only on this computer.</p>
      {/if}
      {#if isTwoSided && !isSetUp}
        <p id="{id}-{name}-from" class="quiet small from">
          {#if isOnlyHere(name)}
            Only here. In the file it’s {inFile(name) ? `“${visibly(inFile(name))}”` : 'not said'}.
            <button type="button" aria-describedby="{id}-{name}-label" onclick={() => backToFile(name)}>
              Back to the file
            </button>
          {:else if shared?.settings[name]}
            From the file.
          {/if}
        </p>
      {/if}
    </div>
  {/each}
  {#if !connection}
    <div class="field">
      <label for="{id}-name">Name of its file</label>
      <input
        id="{id}-name"
        required
        spellcheck="false"
        autocomplete="off"
        value={name}
        oninput={(event) => (chosenName = event.currentTarget.value)}
        aria-describedby="{id}-name-hint"
      />
      <p id="{id}-name-hint" class="quiet small">
        Small letters, digits and dashes: <code>connections/{visibly(name)}.yaml</code>
      </p>
    </div>
  {/if}
  {#if problem}<p class="note" role="alert">{visibly(problem)}</p>{/if}
  <button class="main" aria-disabled={busy}>{busy ? 'Working…' : 'Save'}</button>
  <p class="quiet small">
    It is saved only on this computer, and Flab asks you before it uses it. Don’t write a password or
    a token here.
  </p>
</form>

<style>
  form {
    display: grid;
    gap: 16px;
    justify-items: start;
    max-width: 560px;
  }

  .field {
    display: grid;
    gap: 4px;
    width: 100%;
  }

  label {
    font-weight: 600;
  }

  input,
  select {
    width: 100%;
    min-height: 44px;
    padding: 9px 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
  }

  .small,
  .note {
    overflow-wrap: anywhere;
  }

  .from button {
    margin-left: 6px;
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  .note {
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
    white-space: pre-wrap;
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  .main[aria-disabled='true'] {
    background: var(--flab-quiet);
    color: var(--flab-text-quiet);
  }
</style>

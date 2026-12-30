<!-- The settings of the tool in one panel, under "⋯". The words and the rules are those of the form
  of a connection. -->
<script lang="ts">
import { untrack } from 'svelte'
import type { SettingRow } from './tool-settings.ts'
import { quoted, visibly } from './visibly.ts'

interface Props {
  rows: SettingRow[]
  /** What is set and the tool doesn't have. */
  gone: string[]
  /** The panel is in a file of your Flab repository, so there is something to speak of. */
  hasFile: boolean
  /** Why nothing can be set here. */
  blocked?: string | undefined
  /** Fails with why Flab refuses it. `null` is no value of your own any more. */
  onSave(values: Record<string, string | null>): Promise<void>
  onDone(): void
  /** "Save to the file" of the workspace, if there is one to save into. */
  onToFile?: (() => void) | undefined
}

const { rows, gone, hasFile, blocked, onSave, onDone, onToFile }: Props = $props()
/** Only if something of yours could go into it. */
const isShareable = $derived(rows.some(({ from, value, base }) => from === 'yours' && value !== base))
const id = $props.id()

/** As they were when the form opened, so that nothing changes below a finger. */
const fields = $state(untrack(() => Object.fromEntries(rows.map((row) => [row.name, row.value]))))
/** Those that go back to what the file says. */
let reset = $state<string[]>([])
let problem = $state<string>()
let busy = $state(false)

const said = (value: string) => (value ? quoted(value) : 'not said')

function backToFile({ name, base }: SettingRow) {
  fields[name] = base
  reset = [...reset, name]
  // The button that was pressed is gone.
  document.getElementById(`${id}-${name}`)?.focus()
}

async function save(event: Event) {
  event.preventDefault()
  if (busy || blocked) return
  busy = true
  problem = undefined
  const values: Record<string, string | null> = {}
  for (const { name, value, base, isSet } of rows) {
    const now = fields[name] ?? ''
    // What was left as the file has it after "Back to the file" goes back to it.
    if (reset.includes(name) && now === base) {
      if (isSet) values[name] = null
      // Only what differs is kept, and what was yours already.
    } else if (now !== value || (!isSet && now !== base)) values[name] = now
  }
  try {
    if (Object.keys(values).length > 0) await onSave(values)
    onDone()
  } catch (error) {
    problem = error instanceof Error ? error.message : String(error)
  }
  busy = false
}
</script>

<form novalidate onsubmit={save}>
  {#each rows as row (row.name)}
    {const { name, title, hint, advice, optional, choices = [], mistake, base } = $derived(row)}
    {const describes = $derived(
      `${id}-${name}-hint ${id}-${name}-advice ${id}-${name}-from ${id}-${name}-wrong`,
    )}
    <div class="field">
      <label id="{id}-{name}-label" for="{id}-{name}">
        {visibly(title)}{optional ? ' (can be empty)' : ''}
      </label>
      {#if choices.length > 0}
        <select id="{id}-{name}" bind:value={fields[name]} aria-describedby={describes}>
          {#each choices as choice (choice)}<option value={choice}>{visibly(choice)}</option>{/each}
        </select>
      {:else}
        <input
          id="{id}-{name}"
          spellcheck="false"
          autocomplete="off"
          autocapitalize="off"
          bind:value={fields[name]}
          aria-describedby={describes}
        />
        {#if hint}
          <p id="{id}-{name}-hint" class="quiet small">Such as <code>{visibly(hint)}</code></p>
        {/if}
      {/if}
      {#if advice}<p id="{id}-{name}-advice" class="quiet small">{visibly(advice)}</p>{/if}
      {#if mistake}
        <p id="{id}-{name}-wrong" class="note">{mistake}</p>
      {/if}
      {#if hasFile}
        <p id="{id}-{name}-from" class="quiet small from">
          {#if row.from === 'yours' && !reset.includes(name)}
            Only here. In the file it’s {said(base)}.
            <button type="button" aria-describedby="{id}-{name}-label" onclick={() => backToFile(row)}>
              Back to the file
            </button>
          {:else if row.from === 'file' || reset.includes(name)}
            From the file.
          {/if}
        </p>
      {/if}
    </div>
  {/each}
  {#each gone as one (one)}<p class="note">{one}</p>{/each}
  {#if blocked}<p class="note" role="status">{blocked}</p>{/if}
  {#if problem}<p class="note" role="alert">{visibly(problem)}</p>{/if}
  <div class="end">
    {#if onToFile && isShareable && !blocked}
      <button type="button" class="first" onclick={onToFile}>Save to the file</button>
    {/if}
    <button type="button" onclick={onDone}>Cancel</button>
    {#if rows.length > 0 && !blocked}
      <button class="main" aria-disabled={busy}>{busy ? 'Working…' : 'Save'}</button>
    {/if}
  </div>
</form>

<style>
  form {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;
    margin-top: 14px;
  }

  .field {
    display: grid;
    gap: 4px;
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

  p {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .from {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  .note {
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .end {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 10px;
  }

  .first {
    margin-right: auto;
  }

  @media (max-width: 30rem) {
    .first {
      width: 100%;
      margin-right: 0;
    }
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }
</style>

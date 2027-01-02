<!-- Makes a workspace of your own, empty or as a copy. -->
<script lang="ts">
import { untrack } from 'svelte'
import { modal } from './hands.ts'
import { folderFor } from './panel-form.svelte.ts'
import { visibly } from './visibly.ts'
import { icons } from './workspaces.ts'

interface Props {
  /** Those that there are, to copy and not to take their names. */
  places: readonly { id: string; title: string }[]
  /** The one that the person wants a copy of, or none. */
  from?: string
  onMake(wanted: { title: string; name?: string; icon: string; from: string }): Promise<void>
  onClose(): void
}

const { places, from: start = '', onMake, onClose }: Props = $props()

/** The ones of `examples/` that Flab brings, by their names in the core. */
const examples = [
  {
    from: 'example:requests',
    words: 'What others ask of you',
    title: 'Requests',
    needs:
      'It asks your tracker through the connection “requests”, which Flab adds if you have none. Press “Set it up” on the board to say which of it you want.',
  },
  { from: 'example:one-repository', words: 'One repository', title: 'One repository', needs: '' },
]

const titleOf = (id: string) => places.find((place) => place.id === id)?.title ?? ''
let from = $state(untrack(() => start))
let title = $state(untrack(() => (start ? `${titleOf(start)} copy` : '')))
/** Empty until the person writes their own. */
let ownName = $state('')
let icon = $state('')
let problem = $state<string>()
/** What an example put into the name, which another choice may replace. */
let offered = ''
let busy = $state(false)

const taken = $derived(new Set([...places.map(({ id }) => id), 'tools', 'repository', 'setup', 'settings', 'ready']))
const example = $derived(examples.find((one) => one.from === from))

/** An example brings its name, unless the person wrote one. */
function startFrom() {
  if (title && title !== offered) return
  const wanted = example?.title ?? ''
  const taken = (one: string) => places.some((place) => place.title === one)
  title = wanted && taken(wanted) ? `${wanted} 2` : wanted
  offered = title
}

const name = $derived(ownName || folderFor(title.trim()) || 'workspace')
const isTitleTaken = $derived(places.some((place) => place.title === title.trim()))
const isNameTaken = $derived(taken.has(name))

async function make(event: SubmitEvent) {
  event.preventDefault()
  if (busy) return
  problem = isTitleTaken
    ? `There is a workspace called “${visibly(title.trim())}” already. Choose another name.`
    : ownName && isNameTaken
      ? `The file name “${visibly(ownName)}” is taken. Choose another one.`
      : !title.trim()
        ? 'Give it a name first.'
        : undefined
  if (problem) return
  busy = true
  try {
    await onMake({ title: title.trim(), icon, from, ...(ownName && { name: ownName }) })
  } catch (error) {
    problem = error instanceof Error ? error.message : String(error)
    busy = false
  }
}
</script>

<dialog
  {@attach modal}
  aria-labelledby="new-workspace-title"
  closedby="any"
  onclose={onClose}
>
  <h2 id="new-workspace-title" class="panel-title">New workspace</h2>
  <form onsubmit={make} novalidate>
    <label>
      Name
      <!-- svelte-ignore a11y_autofocus: the dialog is for typing it -->
      <input autofocus bind:value={title} autocomplete="off" maxlength="60">
    </label>
    <label>
      Start from
      <select bind:value={from} onchange={startFrom}>
        <option value="">Empty</option>
        <optgroup label="An example that Flab brings">
          {#each examples as one (one.from)}
            <option value={one.from}>{one.words}</option>
          {/each}
        </optgroup>
        {#if places.length > 0}
          <optgroup label="A copy">
            {#each places as place (place.id)}
              <option value={place.id}>A copy of {place.title}</option>
            {/each}
          </optgroup>
        {/if}
      </select>
    </label>
    {#if example?.needs}<p class="quiet small">{example.needs}</p>{/if}
    <fieldset>
      <legend>Icon</legend>
      <label class="icon">
        <input type="radio" name="icon" value="" bind:group={icon}>
        <span class="letter" aria-hidden="true">{Array.from(title.trim() || 'A')[0]}</span>
        <span class="words">First letter</span>
      </label>
      {#each Object.entries(icons) as [value, { words, path }] (value)}
        <label class="icon">
          <input type="radio" name="icon" {value} bind:group={icon}>
          <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true"><path d={path} /></svg>
          <span class="words">{words}</span>
        </label>
      {/each}
    </fieldset>
    <label>
      File name
      <input
        value={ownName || folderFor(title.trim())}
        oninput={(event) => (ownName = event.currentTarget.value.trim())}
        autocomplete="off"
        spellcheck="false"
      >
      <span class="quiet small">Its address, and its file if you save it to your Flab repository.</span>
    </label>
    {#if !ownName && isNameTaken && title.trim()}
      <p class="quiet small">“{name}” is taken, so Flab adds a number to it.</p>
    {/if}
    <p class="quiet small">
      It is yours, on this computer, until you save it to the file. Others don’t see it before that.
    </p>
    {#if problem}<p class="note" role="alert">{problem}</p>{/if}
    <div class="buttons">
      <button type="button" onclick={onClose}>Cancel</button>
      <button class="main" aria-disabled={busy}>Make it</button>
    </div>
  </form>
</dialog>

<style>
  dialog {
    width: min(440px, 100vw - 24px);
    max-height: calc(100dvh - 24px);
    padding: 20px;
    overflow: auto;
  }

  form {
    display: grid;
    gap: 14px;
    margin-top: 12px;
  }

  form > label {
    display: grid;
    gap: 4px;
    font-weight: 600;
  }

  form > label span {
    font-weight: 400;
  }

  input:not([type='radio']),
  select {
    width: 100%;
    min-width: 0;
    min-height: 44px;
    padding: 8px 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
  }

  fieldset {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 0;
    padding: 0;
    border: 0;
  }

  legend {
    padding: 0 0 4px;
    font-weight: 600;
  }

  .icon {
    position: relative;
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-item);
  }

  /* It is over the whole square, so that all of it can be pressed. */
  .icon input {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    margin: 0;
    opacity: 0;
    cursor: pointer;
  }

  .icon:has(:checked) {
    border: 2px solid var(--flab-accent-fill);
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
  }

  .icon:has(:focus-visible) {
    outline: 2px solid var(--flab-accent-fill);
    outline-offset: 2px;
  }

  svg {
    fill: none;
    stroke: currentcolor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .letter {
    font-weight: 700;
    text-transform: uppercase;
  }

  .words {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  p {
    margin: 0;
  }

  .note {
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
    overflow-wrap: anywhere;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 10px;
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }
</style>

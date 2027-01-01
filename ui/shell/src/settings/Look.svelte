<script lang="ts">
/** The theme and where the navigation is, which this browser keeps, and Flab in the menu of the desktop. */
import { MediaQuery } from 'svelte/reactivity'
import { sentence } from '../api.ts'
import Row from '../form/Row.svelte'
import { navigation, navigationChoices, theme, themeChoices } from '../settings.svelte.ts'
import type { ReadyNow } from '../setup/now.svelte.ts'
import type { YourEditor } from '../talk/your-editor.svelte.ts'
import { type ThemeId, variablesOf } from '../themes.ts'
import { visibly } from '../visibly.ts'
import Editor from './Editor.svelte'
import Setting from './Setting.svelte'
import { Saving } from './saving.svelte.ts'
import type { Values } from './values.svelte.ts'

interface Props {
  /** Missing, as the values, where nothing of the computer can be read. */
  ready: ReadyNow | undefined
  values: Values | undefined
  yours: YourEditor
}

const { ready, values, yours }: Props = $props()

/** On a phone the navigation is at the bottom, so there is nothing to choose. */
const phone = new MediaQuery('width < 760px')

const themes = Object.entries(themeChoices) as [keyof typeof themeChoices, string][]
const places = Object.entries(navigationChoices) as [keyof typeof navigationChoices, string][]

const picked = new Saving()
const placed = new Saving()

/** Saves a choice of this browser, so that Undo can put the old one back. */
function choose<T extends string>(setting: { value: T }, value: T) {
  const before = setting.value
  setting.value = value
  return () => (setting.value = before)
}

const chooseTheme = (value: keyof typeof themeChoices) => picked.save(() => choose(theme, value))
const chooseNavigation = (value: keyof typeof navigationChoices) =>
  placed.save(() => choose(navigation, value))

const shown = (value: keyof typeof themeChoices): ThemeId[] =>
  value === 'system' ? ['paper', 'night'] : [value]
const sample = (id: ThemeId) =>
  Object.entries(variablesOf(id))
    .filter(([name]) => /^--flab-(background|panel|line|text|accent-fill)$/.test(name))
    .map(([name, value]) => `${name.replace('--flab-', '--sample-')}:${value}`)
    .join(';')

const menu = $derived(ready?.now?.menu)
let busy = $state(false)
/** What the last press said, if the next look at the files doesn't say it. */
let said = $state<string>()
const problem = $derived(said || (menu?.problem && sentence(menu.problem)))

async function changeMenu(add: boolean) {
  if (busy || !ready) return
  busy = true
  said = undefined
  let words: string
  try {
    const { left } = await ready.ready.menu(add)
    words = left.map(sentence).join(' ')
  } catch (error) {
    words = sentence(error instanceof Error ? error.message : String(error))
  }
  await ready.read()
  // Otherwise it would stay after somebody has put right what it says.
  if (!ready.now?.menu?.problem) said = words
  busy = false
}
let open = $state(false)
</script>

<div class="card">
  <Setting id="theme" title="Theme" group help="Only in this browser." saving={picked}>
    {#snippet children(describes)}
      <div class="tiles" role="radiogroup" aria-labelledby="theme-name" aria-describedby={describes}>
        {#each themes as [value, label] (value)}
          <label class="tile">
            <input
              type="radio"
              name="theme"
              {value}
              checked={theme.value === value}
              onchange={() => void chooseTheme(value)}
            >
            <span class="picture" aria-hidden="true">
              {#each shown(value) as id (id)}
                <span class="sample" style={sample(id)}><span></span></span>
              {/each}
            </span>
            {label}
          </label>
        {/each}
      </div>
    {/snippet}
  </Setting>
  {#if !phone.current}
    <Setting
      id="navigation"
      title="Navigation"
      group
      help="“As it fits” is at the side, and a narrow bar in Work, which needs the room."
      saving={placed}
    >
      {#snippet children(describes)}
        <div
          class="tiles"
          role="radiogroup"
          aria-labelledby="navigation-name"
          aria-describedby={describes}
        >
          {#each places as [value, label] (value)}
            <label class="tile">
              <input
                type="radio"
                name="navigation"
                {value}
                checked={navigation.value === value}
                onchange={() => void chooseNavigation(value)}
              >
              <span class={['picture', 'place', value]} aria-hidden="true"><span></span></span>
              {label}
            </label>
          {/each}
        </div>
      {/snippet}
    </Setting>
  {/if}
</div>
{#if ready?.now && values}<Editor {ready} {values} {yours} />{/if}
{#if menu}
  <ul class="card rows">
    <Row
      key="menu"
      title="Flab in your applications menu"
      value={menu.added ? 'Added' : 'Not added'}
      state={problem ? 'Has a problem' : undefined}
      tone="attention"
      {open}
      onToggle={() => (open = !open)}
    >
      {#if problem}<p class="note" role="alert">{visibly(problem)}</p>{/if}
      <div class="buttons">
        {#if menu.added || !menu.problem}
          <button aria-disabled={busy} onclick={() => void changeMenu(!menu.added)}>
            {menu.added ? 'Remove from the menu' : 'Add to the menu'}
          </button>
        {/if}
      </div>
      {#if menu.added}
        <dl class="facts small">
          {#if menu.program}<dt>Starts</dt><dd><code>{visibly(menu.program)}</code></dd>{/if}
          <dt>Entry</dt>
          <dd><code>{visibly(menu.file)}</code></dd>
        </dl>
      {/if}
    </Row>
  </ul>
{/if}

<style>
  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(120px, 1fr));
    gap: 10px;
  }

  .tile {
    position: relative;
    display: grid;
    gap: 8px;
    padding: 8px 8px 10px;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-item);
    cursor: pointer;
    text-align: center;
  }

  .tile:hover {
    border-color: var(--flab-text-quiet);
  }

  .tile:has(:checked) {
    border-color: var(--flab-selected-text);
    outline: 1px solid var(--flab-selected-text);
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
    font-weight: 600;
  }

  .tile:has(:focus-visible) {
    outline: 2px solid var(--flab-selected-text);
    outline-offset: 2px;
  }

  /* The sign that it is chosen stays, for who doesn't see the colour. */
  .tile input {
    position: absolute;
    top: 14px;
    left: 14px;
    z-index: 1;
    outline: none;
  }

  .picture {
    position: relative;
    display: flex;
    height: 64px;
    overflow: hidden;
    border: 1px solid var(--flab-line);
    border-radius: 6px;
    background: var(--flab-panel);
  }

  /* A panel with a line of text and the main button, in that theme's colours. */
  .sample {
    position: relative;
    flex: 1;
    background: var(--sample-background);
  }

  .sample::before {
    content: '';
    position: absolute;
    inset: 12px 10px 0 34%;
    border: 1px solid var(--sample-line);
    border-radius: 4px 4px 0 0;
    background: var(--sample-panel);
  }

  .sample span {
    position: absolute;
    top: 24px;
    right: 18px;
    left: calc(34% + 8px);
    height: 5px;
    border-radius: 3px;
    background: var(--sample-text);
    box-shadow: 0 13px 0 -1px var(--sample-accent-fill);
  }

  /* Where the bar is. */
  .place span {
    position: absolute;
    background: var(--flab-text-quiet);
  }

  .side span {
    inset: 0 auto 0 0;
    width: 30%;
  }

  /* The side, with the narrow bar in it. */
  .fit span {
    inset: 0 auto 0 0;
    width: 30%;
    background: linear-gradient(
      90deg,
      var(--flab-text-quiet) 12px,
      color-mix(in srgb, var(--flab-text-quiet) 35%, transparent) 12px
    );
  }

  .top span {
    inset: 0 0 auto;
    height: 12px;
  }

  .narrow span {
    inset: 0 auto 0 0;
    width: 12px;
  }

  .dock span {
    inset: auto 25% 8px;
    height: 10px;
    border-radius: 999px;
  }
</style>

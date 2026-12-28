<script lang="ts">
/** The theme and where the navigation is, which this browser keeps. */
import { MediaQuery } from 'svelte/reactivity'
import { navigation, navigationChoices, theme, themeChoices } from '../settings.svelte.ts'
import { type ThemeId, variablesOf } from '../themes.ts'
import Setting from './Setting.svelte'
import { Saving } from './saving.svelte.ts'

/** On a phone the navigation is at the bottom, so there is nothing to choose. */
const phone = new MediaQuery('width < 760px')

const themeAbout: Record<keyof typeof themeChoices, string> = {
  system: 'Paper when your system is light, Night when it’s dark.',
  paper: 'Light, the same design as Night.',
  night: 'Dark, the same design as Paper.',
  ink: 'Light: black and white with one colour, and lines instead of boxes.',
  blueprint: 'Light: white cards on a drawing board.',
}
const navigationAbout: Record<keyof typeof navigationChoices, string> = {
  side: 'Names beside your pages. A narrower window gets the narrow bar by itself.',
  top: 'A bar above, so your pages have the whole width.',
  narrow: 'Pictures with small names at the side, for more room.',
  dock: 'A floating bar at the bottom.',
}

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
</script>

<section class="card" id="settings-look" aria-labelledby="look-title">
  <h2 id="look-title" class="panel-title">Look</h2>
  <p class="small quiet">Kept in this browser, so each one can look different.</p>
  <Setting
    title="Theme"
    about="The colours and the type of all of Flab."
    saving={picked}
    usual={theme.value === 'system' ? undefined : themeChoices.system}
    onUsual={() => void chooseTheme('system')}
  >
    {#snippet children(ids)}
      <div class="choices themes" role="radiogroup" aria-labelledby={ids.name} aria-describedby={ids.about}>
        {#each themes as [value, label] (value)}
          <label class="choice">
            <input
              type="radio"
              name="theme"
              {value}
              checked={theme.value === value}
              aria-labelledby="theme-{value}"
              aria-describedby="theme-{value}-about"
              onchange={() => void chooseTheme(value)}
            >
            <span class="samples" aria-hidden="true">
              {#each shown(value) as id (id)}
                <span class="sample" style={sample(id)}><span></span></span>
              {/each}
            </span>
            <span class="words">
              <span id="theme-{value}">{label}</span>
              <span id="theme-{value}-about" class="small quiet">{themeAbout[value]}</span>
            </span>
          </label>
        {/each}
      </div>
    {/snippet}
  </Setting>
  {#if !phone.current}
    <Setting
      title="Navigation"
      about="Where the names of your pages are. On a phone they are always at the bottom."
      saving={placed}
      usual={navigation.value === 'side' ? undefined : navigationChoices.side}
      onUsual={() => void chooseNavigation('side')}
    >
      {#snippet children(ids)}
        <div class="choices" role="radiogroup" aria-labelledby={ids.name} aria-describedby={ids.about}>
          {#each places as [value, label] (value)}
            <label class="choice">
              <input
                type="radio"
                name="navigation"
                {value}
                checked={navigation.value === value}
                aria-labelledby="navigation-{value}"
                aria-describedby="navigation-{value}-about"
                onchange={() => void chooseNavigation(value)}
              >
              <span class="words">
                <span id="navigation-{value}">{label}</span>
                <span id="navigation-{value}-about" class="small quiet">{navigationAbout[value]}</span>
              </span>
            </label>
          {/each}
        </div>
      {/snippet}
    </Setting>
  {/if}
</section>

<style>
  .choices {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    width: 100%;
  }

  .choice {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 44px;
    padding: 6px 0;
    border-bottom: 1px solid var(--flab-line);
    cursor: pointer;
  }

  .choice:last-child {
    border-bottom: 0;
  }

  .words {
    display: grid;
  }

  .samples {
    display: flex;
    flex: none;
    width: 64px;
    height: 40px;
    overflow: hidden;
    border: 1px solid var(--flab-line);
    border-radius: 6px;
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
    inset: 6px 6px 0 6px;
    border: 1px solid var(--sample-line);
    border-radius: 3px 3px 0 0;
    background: var(--sample-panel);
  }

  .sample span {
    position: absolute;
    top: 13px;
    right: 12px;
    left: 12px;
    height: 4px;
    border-radius: 2px;
    background: var(--sample-text);
    box-shadow: 0 10px 0 -1px var(--sample-accent-fill);
  }
</style>

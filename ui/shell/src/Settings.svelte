<script lang="ts">
import { MediaQuery } from 'svelte/reactivity'
import type { FlabApi } from './api.ts'
import SettingsBlocks from './SettingsBlocks.svelte'
import { navigation, navigationChoices, theme, themeChoices } from './settings.svelte.ts'

const { api, onClose }: { api: FlabApi; onClose(): void } = $props()

let dialog = $state<HTMLDialogElement>()

function show(element: HTMLDialogElement) {
  element.showModal()
  // The browser would start at the first choice, also when another one is set.
  element.querySelector<HTMLInputElement>('input:checked')?.focus()
}

/** On a phone the navigation is at the bottom, so there is nothing to choose. */
const phone = new MediaQuery('width < 760px')

const groups = [
  {
    title: 'Theme',
    name: 'theme',
    about: 'The system’s choice is Paper when it’s light, and Night when it’s dark.',
    choices: Object.entries(themeChoices),
    setting: theme,
  },
  {
    title: 'Navigation',
    name: 'navigation',
    about: 'On a phone it’s always at the bottom.',
    wide: true,
    choices: Object.entries(navigationChoices),
    setting: navigation,
  },
] as const
</script>

<dialog
  bind:this={dialog}
  {@attach show}
  aria-labelledby="settings-title"
  closedby="any"
  onclose={onClose}
>
  <h2 id="settings-title" class="panel-title">Settings</h2>
  {#each groups.filter((group) => !phone.current || !('wide' in group)) as { title, name, about, choices, setting } (name)}
    <fieldset>
      <legend>{title}</legend>
      <p class="small quiet">{about}</p>
      {#each choices as [value, label] (value)}
        <label>
          <input type="radio" {name} {value} bind:group={setting.value}>
          {label}
        </label>
      {/each}
    </fieldset>
  {/each}
  {#if api.agentBlocks}<SettingsBlocks blocks={api.agentBlocks} />{/if}
  {#if api.ready}
    <p><a href="#ready" onclick={() => dialog?.close()}>Get ready: engines, products and your Flab repository</a></p>
  {/if}
  <div class="foot">
    <button onclick={() => dialog?.close()}>Close</button>
  </div>
</dialog>

<style>
  dialog {
    width: min(420px, 100vw - 24px);
    padding: 20px;
    /* What the keyboard goes to isn't left below "Close". */
    scroll-padding-bottom: 80px;
  }

  fieldset {
    margin: 14px 0 0;
    padding: 0;
    border: 0;
  }

  legend {
    padding: 0;
    font-weight: 600;
  }

  label {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
    border-bottom: 1px solid var(--flab-line);
  }

  label:last-child {
    border-bottom: 0;
  }

  input {
    width: 18px;
    height: 18px;
    margin: 0;
    accent-color: var(--flab-selected-text);
  }

  /* It stays in sight wherever you are, so that a phone can always close this. */
  .foot {
    position: sticky;
    bottom: -20px;
    margin: 14px -20px -20px;
    padding: 10px 20px 20px;
    background: var(--flab-panel);
  }

  /* A shade above "Close" while there is more below it. */
  @supports (animation-timeline: scroll()) {
    .foot {
      animation: more 1ms linear;
      animation-timeline: scroll(nearest);
      animation-range: calc(100% - 20px) 100%;
      animation-fill-mode: both;
    }
  }

  @keyframes more {
    from {
      box-shadow: 0 -10px 12px -8px var(--flab-text-quiet);
    }

    to {
      box-shadow: 0 -10px 12px -8px transparent;
    }
  }

  .foot button {
    width: 100%;
  }
</style>

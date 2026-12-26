<!-- A panel of a workspace's file without its tool: there is none, or it waits for the person. -->
<script lang="ts">
import { getContext } from 'svelte'
import type { Adding } from './added.svelte.ts'
import { type Opened, titleOf } from './board.svelte.ts'
import Icon from './Icon.svelte'
import Panel from './Panel.svelte'
import { settingsOf } from './tool-settings.ts'
import { extensionOf, folderOf, isAdded } from './tools.ts'
import { visibly } from './visibly.ts'

interface Props {
  slot: Opened
  /** What each input is given, in words. */
  inputs: { name: string; shows: string }[]
  onOpen(): Promise<void>
  onClose(): void
}

const { slot, inputs, onOpen, onClose }: Props = $props()

const title = $derived(titleOf(slot))
const commands = $derived(Object.entries(slot.tool.commands))
/** What the file sets, which is what the tool would get from it. */
const set = $derived(
  settingsOf(slot.tool.settings, slot.panel?.settings).rows.filter(({ from }) => from === 'file'),
)
let failed = $state<string>()

const adding = getContext<Adding | undefined>('adding')
/** The extension that a missing tool would come with, if that one waits. */
const comes = $derived.by(() => {
  const tool = slot.panel?.tool
  if (!slot.missing || !tool || !isAdded(tool)) return
  return adding?.waiting.find(({ name }) => name === extensionOf(tool))
})

function open() {
  failed = undefined
  onOpen().catch((error: Error) => {
    failed = error.message
  })
}
</script>

<Panel {title} id="slot-{slot.id}" tabindex={-1}>
  {#snippet buttons()}
    <button class="close" aria-label="Close {title}" onclick={onClose}>
      <Icon path="M6 6l12 12M18 6L6 18" />
    </button>
  {/snippet}

  <div class="held">
    {#if slot.missing}
      {#if comes}
        <p>
          <code>{visibly(slot.panel?.tool ?? '')}</code> comes with <code>{visibly(comes.name)}</code>,
          which waits for your yes.
        </p>
        <button onclick={() => adding?.takeNew()}>Look at it</button>
      {:else if slot.panel?.mistake}
        <p>{visibly(slot.panel.mistake)}</p>
      {:else}
        <p>There is no tool <code>{visibly(slot.panel?.tool ?? '')}</code>.</p>
        <p class="quiet">The other panels work without it.</p>
      {/if}
    {:else}
      <p>
        The tool in <code>{folderOf(slot.tool)}</code> can run commands on your computer.
        {#if slot.panel}
          This file opens it, so it waits until you say so.
        {:else}
          The file has changed what is connected since you opened it, so it waits until you say so
          again.
        {/if}
      </p>
      <dl>
        {#each commands as [name, text] (name)}
          <dt>Command <code>{name}</code></dt>
          <dd><code>{visibly(text)}</code></dd>
        {/each}
        {#each inputs as { name, shows }}
          <dt>Input <code>{name}</code></dt>
          <dd>{visibly(shows)}</dd>
        {/each}
        {#each set as { name, value } (name)}
          <dt>Setting <code>{name}</code>, from the file</dt>
          <dd>{visibly(value)}</dd>
        {/each}
      </dl>
      {#each slot.mistakes ?? [] as mistake}
        <p>{mistake}</p>
      {/each}
      <!-- Without a key, what you just arranged hasn't come back from the core. -->
      <button disabled={slot.panel?.key === ''} onclick={open}>Open it</button>
      <p class="quiet">
        {#if slot.panel}
          Flab remembers this on this computer, until the file changes what is connected to what.
        {/if}
        {#if !isAdded(slot.tool.name)}A command still asks you before it first runs.{/if}
      </p>
      {#if failed}
        <p role="alert">{visibly(failed)}</p>
      {/if}
    {/if}
  </div>
</Panel>

<style>
  .held {
    display: grid;
    flex: 1;
    gap: 10px;
    align-content: start;
    justify-items: start;
    min-height: 0;
    padding: var(--flab-space-panel);
    overflow: auto;
    overflow-wrap: anywhere;
  }

  dl {
    display: grid;
    gap: 2px;
    margin: 0;
  }

  dt {
    margin-top: 6px;
    color: var(--flab-text-quiet);
  }

  dd {
    margin: 0;
    white-space: pre-wrap;
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  .close {
    display: grid;
    flex: none;
    place-items: center;
    width: 44px;
    margin-right: calc(-1 * min(12px, var(--flab-space-panel)));
    padding: 0;
    background: none;
    color: var(--flab-text-quiet);
  }
</style>

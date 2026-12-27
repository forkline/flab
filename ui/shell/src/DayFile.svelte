<script lang="ts">
import { untrack } from 'svelte'
import type { FlabApi } from './api.ts'
import { visibly } from './visibly.ts'
import { watched } from './watched.svelte.ts'

/** Below a tool that shows the daily file: which file that is, which only the person sees. */
interface Props {
  api: FlabApi
  whole?: boolean
  /** It is there, or it can't be read. */
  onRead?: () => void
}

const { api, whole = false, onRead }: Props = $props()

const about = untrack(() => watched(api, (reader) => reader.dayFile()))
$effect(() => () => about.close())

const file = $derived(about.value)
$effect(() => {
  if (file || about.problem !== undefined) untrack(() => onRead?.())
})
const sentence = (text: string) => `${text.charAt(0).toUpperCase()}${text.slice(1)}.`
const example = '"daily_file": "~/notes/{year}/{month}/{day}.md"'
</script>

{#if file}
  <section aria-label="Your daily file" class={{ needs: file.state === 'unreadable', whole }}>
    {#if file.state === 'unset' && api.ready}
      <p class="flab-beside">
        <span>Flab only reads the file.</span>
        <a href="#settings/daily-file">Choose your file</a>
      </p>
    {:else if file.state === 'unset'}
      <p>
        To show yours, write a line like <code>{example}</code> in
        <code>{visibly(file.settings)}</code>. Flab only reads the file.
      </p>
    {:else}
      <p>
        {#if file.state === 'missing'}There is no file for today yet:{:else if file.state === 'ready'}From{/if}
        {#if file.path}<code>{visibly(file.path)}</code>{/if}{#if file.leads_to}, which is a link to
          <code>{visibly(file.leads_to)}</code>{/if}
      </p>
      {#if file.problem}<p>{visibly(sentence(file.problem))}</p>{/if}
    {/if}
  </section>
{/if}

<style>
  section {
    flex: none;
    max-height: 40%;
    padding: 8px var(--flab-space-frame);
    overflow: auto;
    border-top: 1px solid var(--flab-line);
    color: var(--flab-text-quiet);
    font-size: var(--flab-type-size-small);
    overflow-wrap: anywhere;
  }

  /* In a panel that is as high as what it shows, the page scrolls, and nothing is cut. */
  .whole {
    max-height: none;
  }

  .needs {
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  a {
    display: inline-block;
    min-height: 44px;
    align-content: center;
    color: var(--flab-selected-text);
    font-weight: 600;
  }

  code {
    font: inherit;
    font-family: var(--flab-type-code);
    font-size: 0.93em;
  }
</style>

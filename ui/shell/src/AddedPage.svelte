<!-- Adding an extension that somebody else wrote, and what there is already. -->
<script lang="ts">
import { diff } from '@forkline/flab-tool/diff'
import { tick, untrack } from 'svelte'
import AddedQuestion from './AddedQuestion.svelte'
import { type Adding, gettingIt } from './added.svelte.ts'
import type { Updated } from './added.ts'
import ProblemList from './ProblemList.svelte'
import { visibly } from './visibly.ts'

const { adding }: { adding: Adding } = $props()

$effect(() => {
  untrack(() => void adding.read())
})

const states = {
  on: 'In use',
  off: 'Off on this computer. The recovery screen turns it on.',
  new: 'Not in use yet. It waits for your yes.',
  changed: 'A newer version waits for your yes. The old one goes on.',
  other: 'Not used, because another one has this name.',
}

function showDiff({ name, before }: Updated) {
  return (place: HTMLElement) => {
    const block = diff(place, { label: `What changed in ${visibly(name)}`, files: true, whole: true })
    block.show(visibly(before.diff))
    return () => block.remove()
  }
}

function act(what: 'update' | 'mine' | 'remove', name: string) {
  const words = what === 'update' ? gettingIt : 'Flab looks at it.'
  void adding.ask({ do: what, name }, words)
}

let news = $state<HTMLElement>()

/** What was pressed goes away with it. The keyboard goes on where Flab says what came of it. */
async function goOnAfter(work?: Promise<void>) {
  await tick()
  hold()
  await work
  await tick()
  hold()
}

/** Unless the person went somewhere else meanwhile, or a question has it. */
function hold() {
  if (document.activeElement === document.body) news?.focus({ preventScroll: true })
}

function look(event: Event) {
  event.preventDefault()
  const what = adding.typed.trim()
  if (what) void adding.ask({ do: 'add', what }, gettingIt)
}
</script>

<div class="page">
  {#if adding.list?.safe}
    <p class="attention">
      Flab runs with <code>--safe</code>, so nothing of others is loaded here, and nothing can be added
      or changed. Start it without that to see them.
    </p>
  {:else if adding.asked}
    <AddedQuestion
      {...adding.asked}
      busy={adding.busy}
      onYes={() => void goOnAfter(adding.yes())}
      onNo={() => {
        adding.no()
        void goOnAfter()
      }}
    />
  {:else}
    <form novalidate onsubmit={look}>
      <label for="added-what">An address, or a folder on this computer</label>
      <div>
        <input
          id="added-what"
          bind:value={adding.typed}
          placeholder="https://code.example/acme/tasks"
          autocomplete="off"
          autocapitalize="off"
          spellcheck="false"
        />
        <button aria-disabled={!!adding.busy}>Look at it</button>
      </div>
      <p class="quiet">
        Flab gets it, runs nothing of it, and shows you what is in it. Nothing counts before your yes.
      </p>
    </form>
  {/if}
  <!-- Always there, so that a screen reader says it when it appears. -->
  <div role="status" tabindex="-1" bind:this={news}>
    {#if adding.busy && !adding.asked}<p>{adding.busy}</p>{/if}
    {#if adding.said}<p class="said">{visibly(adding.said)}</p>{/if}
  </div>
  {#each adding.updated as one (one.name)}
    <section class="updated" aria-label="What changed in {visibly(one.name)}">
      <p>
        From <code>{visibly(one.before.tag ?? one.before.commit.slice(0, 12))}</code> to
        <code>{visibly(one.tag ?? one.commit.slice(0, 12))}</code>.
        {#if one.before.asks_again.length === 0}It can do nothing that it couldn’t before.{/if}
      </p>
      {#if one.before.runs_other.length > 0}
        <p>
          These commands start something else now, because their files changed:
          {#each one.before.runs_other as command, at (at)}<code>{visibly(command)}</code>{' '}{/each}
        </p>
      {/if}
      {#if one.before.diff}
        <details>
          <summary>What changed in its files</summary>
          {#key one}<div class="changes" {@attach showDiff(one)}></div>{/key}
        </details>
      {/if}
      {#if one.back}
        {const back = $derived(one.back)}
        <button aria-disabled={!!adding.busy} onclick={() => void goOnAfter(adding.ask(back, gettingIt))}>
          Back to the version from before
        </button>
      {/if}
    </section>
  {/each}
  {#if adding.broken}
    <div class="attention" role="alert">
      <p>It can’t be used as it is, so nothing changed.</p>
      {#each adding.broken as broken (broken.name)}
        <p><code>{visibly(broken.name)}</code> from <code>{visibly(broken.from)}</code></p>
        <ProblemList problems={broken.problems} />
      {/each}
    </div>
  {/if}
  {#if adding.refused}<p class="attention" role="alert">{visibly(adding.refused)}</p>{/if}

  {#if !adding.asked && !adding.list?.safe}
    {#if adding.problem !== undefined}<p role="status">{visibly(adding.problem)}</p>{/if}
    {#if adding.list?.problems.length}
      <div class="attention"><ProblemList problems={adding.list.problems} /></div>
    {/if}
    {#if adding.list}
      <h3>What you have</h3>
      {#if adding.list.list.length === 0}
        <p class="quiet">Nothing of somebody else yet.</p>
      {/if}
      {#if adding.waiting.length > 0}
        <button class="waiting" onclick={() => adding.takeNew()}>Look at what waits for your yes</button>
      {/if}
      <ul>
        {#each adding.list.list as one (`${one.name} ${one.from}`)}
          <li aria-label={visibly(one.name)}>
            <p><strong>{visibly(one.name)}</strong> <span class="quiet">{states[one.state]}</span></p>
            <p>
              From <code>{visibly(one.from)}</code>, {one.tag ? 'tag' : one.here ? 'content' : 'commit'}
              <code>{visibly(one.tag ?? one.commit.slice(0, 12))}</code>
            </p>
            {#if one.has.length > 0}
              <p class="quiet">{one.has.map(visibly).join(', ')}</p>
            {/if}
            {#if one.state !== 'other'}
              <div class="buttons">
                {#if one.used}
                  <button aria-disabled={!!adding.busy} onclick={() => act('update', one.name)}>Update</button>
                  <button aria-disabled={!!adding.busy} onclick={() => act('mine', one.name)}>Make it mine</button>
                {/if}
                <button aria-disabled={!!adding.busy} onclick={() => act('remove', one.name)}>Remove</button>
              </div>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</div>

<style>
  .page {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 14px;
    max-width: 760px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  form {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
  }

  form div {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  input {
    flex: 1;
    min-width: min(260px, 100%);
    min-height: 44px;
  }

  h3 {
    margin: 0;
    font-size: 1em;
    font-weight: 600;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 4px;
    padding: 12px 0;
    border-top: var(--flab-shape-border) solid var(--flab-line);
  }

  .updated {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
  }

  .updated button {
    justify-self: start;
  }

  .changes {
    min-width: 0;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .waiting {
    justify-self: start;
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  .attention {
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }
</style>

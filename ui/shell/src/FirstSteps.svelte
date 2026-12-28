<script lang="ts">
/**
 * The beginning, on Today: what Flab does, what it found, and the one step that can be done now as a
 * button. The others say what they wait for. It ends by itself, or with one press.
 */
import { untrack } from 'svelte'
import type { ReadyNow } from './setup/now.svelte.ts'
import { engineTitle, hasEngine, installed, type Part, toDos } from './setup/todos.ts'
import { visibly } from './visibly.ts'

interface Props {
  ready: ReadyNow
  onLook(): void
  /** Leads to a part of Setup. */
  onSetUp(part: string): void
}

const { ready, onLook, onSetUp }: Props = $props()

const now = $derived(ready.now)
const steps = $derived(now?.steps)

// It ends by itself, and stays ended.
$effect(() => {
  if (!steps) return
  const { product, talked, ran, closed } = steps
  if (product && talked && ran && !closed) untrack(() => void ready.ready.closeSteps().catch(() => {}))
})

interface Row {
  words: string
  done: boolean
  waits?: string | undefined
  press: string
  go: () => void
}

const rows = $derived.by((): Row[] => {
  if (!now) return []
  const todos = toDos(now)
  const todo = (part: Part) => todos.find((one) => one.part === part)
  const setup = (part: Part, words: string, done: boolean): Row => ({
    words,
    done,
    waits: todo(part)?.waits,
    press: todo(part)?.press ?? '',
    go: () => onSetUp(part),
  })
  const { product, talked, ran } = now.steps
  return [
    setup('git', 'Git’s name for you', now.git.ok),
    setup('flab', 'Your Flab repository', !!now.flab),
    setup('engine', 'An engine that answers', hasEngine(now)),
    setup('product', 'Add a product', product),
    {
      words: 'Look at it in a conversation',
      done: talked,
      waits: !product ? 'a product' : hasEngine(now) ? undefined : 'an engine that answers',
      press: 'Look at this repository',
      go: onLook,
    },
    {
      words: 'Finish a run of a factory',
      done: ran,
      waits: !product
        ? 'a product'
        : todos.length
          ? 'the steps above'
          : talked
            ? undefined
            : 'the look',
      press: 'Start a small task',
      go: () => onSetUp('first-run'),
    },
  ]
})
/** The one that can be done now. */
const next = $derived(rows.find((row) => !row.done && !row.waits && row.press))
const shown = $derived(!!steps && !steps.closed && !(steps.product && steps.talked && steps.ran))

/** What is here already, by name. */
const found = $derived.by(() => {
  if (!now) return []
  const programs = now.connectors.flatMap(({ programs }) => programs.filter((one) => one.path))
  return [
    'Git',
    ...installed(now).map(({ name }) => engineTitle(name)),
    ...new Set(programs.map(({ name }) => name)),
  ]
})

async function close() {
  await ready.ready.closeSteps()
  await ready.read()
}
</script>

{#if shown && now}
  <section aria-labelledby="first-steps">
    <h2 id="first-steps" class="panel-title">First steps</h2>
    <p>
      Flab has agents work on what you build. Your checks say whether a change passes, and you decide
      what to keep.
    </p>
    <p class="small quiet">
      Found: {visibly(found.join(', '))}.
      {#if installed(now).length === 0}No engine yet, such as OpenCode or Claude Code.{/if}
    </p>
    <ul class="flab-aligned">
      {#each rows as row (row.words)}
        <li class={[row.done && 'done']}>
          <span class="step">
            <span class="mark" aria-hidden="true">{row.done ? '✓' : '○'}</span>
            <span class="words">
              {row.words}{#if row.done}<span class="unseen">, done</span>
              {:else if row !== next && row.waits}{' '}<span class="small quiet">after {row.waits}</span>
              {/if}
            </span>
          </span>
          {#if row === next}
            <div class="flab-act"><button class="main" onclick={row.go}>{row.press}</button></div>
          {/if}
        </li>
      {/each}
    </ul>
    <div class="foot">
      <button onclick={close}>Don’t show this again</button>
      <a href="#setup">All of it is in Setup</a>
    </div>
  </section>
{/if}

<style>
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
    width: 100%;
    max-width: calc(var(--flab-reading-width) + 2 * var(--flab-space-panel));
    padding: var(--flab-space-panel);
    border: var(--flab-shape-border) solid var(--flab-line);
    border-radius: var(--flab-shape-panel);
    background: var(--flab-panel);
  }

  h2 {
    margin: 0;
  }

  ul {
    row-gap: 2px;
  }

  li {
    min-height: 32px;
    /* Where the button is below its words, as on a phone. */
    row-gap: 6px;
  }

  @media (width < 500px) {
    li:has(.flab-act) {
      padding-block: 4px 8px;
    }
  }

  .step {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }

  /* The two marks aren't equally wide. */
  .mark {
    flex: none;
    width: 1em;
    text-align: center;
  }

  .words .small {
    margin-left: 8px;
  }

  .done .words {
    color: var(--flab-text-quiet);
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  .unseen {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  .foot {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 20px;
  }

  .foot a {
    min-height: 44px;
    align-content: center;
    color: var(--flab-selected-text);
  }
</style>

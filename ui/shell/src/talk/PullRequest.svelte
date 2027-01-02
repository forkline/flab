<script lang="ts">
/** The checks and comments of a pull request, and which of them go to the agent. */
import type { PullRequestAbout, PullRequestChecks } from '../api.ts'
import { sentence } from '../api.ts'
import Words from '../form/Words.svelte'
import Icon from '../Icon.svelte'
import { inFull, visibly } from '../visibly.ts'
import { type Outward, webAddress } from './outward.svelte.ts'
import type { Steady } from './steady.svelte.ts'

interface Props {
  outward: Outward
  pull: PullRequestAbout
  isWorking: boolean
  steady: Steady
  onClose(): void
}

const { outward, pull, isWorking, steady, onClose }: Props = $props()

type Check = PullRequestChecks['checks'][number]
/** As many as the core takes. */
const most = 10

const read = $derived(outward.checks)
const of = (state: Check['state']) => read?.checks.filter((check) => check.state === state) ?? []
const failed = $derived(of('failed'))
const pending = $derived(of('pending'))
const passed = $derived(of('passed'))
const skipped = $derived(of('skipped'))
const comments = $derived(read?.comments ?? [])

/** What the person changed. Failed checks go along unless they say no, and comments if they say yes. */
let boxes = $state.raw<Record<string, boolean>>({})
const takes = (id: string) => boxes[id] ?? failed.slice(0, most).some((check) => check.id === id)
const items = $derived([...failed, ...comments].map(({ id }) => id).filter(takes))
const take = (id: string, isTaken: boolean) => {
  boxes = { ...boxes, [id]: isTaken }
}

let text = $state('')
let isSending = $state(false)
let problem = $state<string>()
/** What was pressed last. The same press again can't send it twice. */
let pressed = { what: '', key: '' }
const isOver = $derived(items.length > most)
async function send(event: MouseEvent) {
  if (isSending || items.length === 0 || isOver || !steady.allows(event)) return
  isSending = true
  problem = undefined
  const what = JSON.stringify([items, text])
  if (pressed.what !== what) pressed = { what, key: crypto.randomUUID() }
  const answer = await outward.send(items, text, pressed.key)
  isSending = false
  if (answer.result === 'done') return onClose()
  problem = answer.reason ?? 'Flab didn’t answer. Pressing again can’t send it twice'
}

const stands = $derived(pull.state === 'open' && pull.draft ? 'draft' : pull.state)
const url = $derived(webAddress(pull.url))
const at = $derived(
  read?.read_at &&
    new Date(read.read_at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }),
)
const counted = (count: number, one: string) => `${count} ${one}${count === 1 ? '' : 's'}`
const summary = $derived(
  [
    failed.length && `${counted(failed.length, 'check')} failed`,
    pending.length && `${pending.length} still ${pending.length === 1 ? 'runs' : 'run'}`,
    passed.length && `${passed.length} passed`,
  ]
    .filter(Boolean)
    .join(', '),
)
</script>

{#snippet link(href: string | undefined, words: string)}
  {const address = $derived(webAddress(href))}
  {#if address}<a href={address} target="_blank" rel="noopener noreferrer">{words}</a>{/if}
{/snippet}

<div class="body">
  <div class="about">
    <p class="title">{visibly(pull.title)}</p>
    <span class={['state', stands]}>{stands}</span>
    {#if url}
      <a class="out" href={url} target="_blank" rel="noopener noreferrer">
        Open on GitHub <Icon path="M14 5h5v5M19 5l-8 8M17 14v5H5V7h5" size={14} />
      </a>
    {/if}
  </div>

  {#if read?.problem}
    <p class="problem" role="alert"><Words text={sentence(visibly(read.problem))} /></p>
  {/if}

  <section aria-labelledby="pull-checks">
    <div class="line">
      <h3 id="pull-checks">Checks</h3>
      <span class="small quiet" role="status">
        {#if outward.isReading}Reading…{:else if summary}{summary}{:else if read?.read_at}there are none{/if}
      </span>
      <button
        class="quiet again"
        aria-disabled={outward.isReading}
        title={at ? `Read at ${at}` : undefined}
        onclick={() => outward.readChecks(true)}>Read again</button
      >
    </div>
    <ul>
      {#each failed as check (check.id)}
        <li>
          <label>
            <input
              type="checkbox"
              checked={takes(check.id)}
              onchange={(event) => take(check.id, event.currentTarget.checked)}
            />
            <span class="dot bad" aria-hidden="true"></span>
            <span><bdi>{visibly(check.name)}</bdi> <span class="small quiet">failed</span></span>
          </label>
          {@render link(check.url, 'Open')}
          {#if check.log?.trim()}
            <details open={failed.length === 1}>
              <summary class="small quiet">Its last lines</summary>
              <!-- A stranger's text: only as text. -->
              <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
              <section class="log" tabindex="0" aria-label="The last lines of {visibly(check.name)}">{visibly(check.log.trim())}</section
              >
            </details>
          {/if}
        </li>
      {/each}
      {#each [...pending, ...passed, ...skipped] as check (check.id)}
        <li class="plain">
          <span class={['dot', check.state]} aria-hidden="true"></span>
          <span>
            <bdi>{visibly(check.name)}</bdi>
            <span class="small quiet">{check.state === 'pending' ? 'waits or runs' : check.state}</span>
          </span>
          {@render link(check.url, 'Open')}
        </li>
      {/each}
    </ul>
  </section>

  {#if comments.length > 0}
    <section aria-labelledby="pull-comments">
      <h3 id="pull-comments">Comments</h3>
      {#if read?.more_comments}
        <p class="small quiet">{read.more_comments} older ones are on GitHub.</p>
      {/if}
      <ul>
        {#each comments as comment (comment.id)}
          <li>
            <label>
              <input
                type="checkbox"
                checked={takes(comment.id)}
                onchange={(event) => take(comment.id, event.currentTarget.checked)}
              />
              <span>
                <b><bdi>{visibly(comment.author)}</bdi></b>
                {#if comment.path}
                  <span class="small quiet"
                    ><bdi>{visibly(comment.path)}</bdi>{comment.line ? `:${comment.line}` : ''}</span
                  >
                {/if}
              </span>
            </label>
            {@render link(comment.url, 'Open')}
            <p class="said">{inFull(comment.body.trim())}</p>
          </li>
        {/each}
      </ul>
    </section>
  {/if}

  {#if items.length > 0}
    <label class="ask" for="pull-words">What should the agent do?</label>
    <textarea
      id="pull-words"
      rows="2"
      bind:value={text}
      readonly={isSending}
      placeholder="Look at them, and fix what needs fixing."
    ></textarea>
    <p class="small quiet">
      What others wrote goes along marked as theirs.{isWorking ? ' It waits until the agent has finished.' : ''}
    </p>
  {/if}
  {#if problem}
    <p class="problem" role="alert"><Words text={sentence(visibly(problem))} /></p>
  {/if}
</div>

<div class="foot">
  {#if isOver}<p class="small quiet over">At most {most} go in one message.</p>{/if}
  <button class={{ main: items.length === 0 }} onclick={onClose}>Close</button>
  {#if items.length > 0}
    <button
      class="main"
      aria-disabled={!steady.ready || isSending || isOver}
      onclick={send}
    >
      {isSending ? 'Sending…' : `Send ${items.length} to the agent`}
    </button>
  {/if}
</div>

<style>
  .body {
    display: grid;
    grid-auto-rows: max-content;
    flex: 1;
    align-content: start;
    gap: 12px;
    min-height: 0;
    padding: 4px 20px 16px;
    overflow-x: hidden;
    overflow-y: auto;
    overflow-wrap: anywhere;
  }

  .body > * {
    min-width: 0;
  }

  p,
  h3,
  ul {
    margin: 0;
  }

  h3 {
    font: inherit;
    font-weight: 600;
  }

  a {
    color: var(--flab-selected-text);
  }

  ul {
    display: grid;
    gap: 2px;
    padding: 0;
    list-style: none;
  }

  section {
    display: grid;
    gap: 4px;
    min-width: 0;
  }

  .about {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 10px;
  }

  .title {
    flex: 1 1 100%;
  }

  .state {
    padding: 1px 9px;
    border-radius: 999px;
    background: var(--flab-quiet);
    color: var(--flab-text-quiet);
    font-size: 12.5px;
  }

  .state.open {
    background: var(--flab-good-fill);
    color: var(--flab-good-text);
  }

  .out {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-height: 28px;
    font-size: 13.5px;
  }

  .line {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .line h3,
  .again {
    flex: none;
  }

  .again {
    min-height: 32px;
    margin-left: auto;
    padding: 0 8px;
    background: none;
    font-size: 13px;
  }

  li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: start;
    gap: 0 10px;
    min-width: 0;
    line-height: 22px;
  }

  li > label {
    display: flex;
    align-items: baseline;
    gap: 9px;
    min-height: 30px;
    padding: 4px 0;
  }

  li.plain {
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    min-height: 30px;
  }

  li > :global(a) {
    padding: 4px 0;
    font-size: 13.5px;
  }

  input[type='checkbox'] {
    flex: none;
    align-self: start;
    width: 16px;
    height: 16px;
    margin: 3px 2px;
    accent-color: var(--flab-accent-fill);
  }

  details,
  .said {
    grid-column: 1 / -1;
    min-width: 0;
    margin-left: 29px;
  }

  .said {
    padding-bottom: 8px;
    white-space: pre-wrap;
  }

  summary {
    min-height: 24px;
    cursor: pointer;
  }

  .dot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 999px;
    background: var(--flab-line);
  }

  .dot.bad {
    background: var(--flab-bad-text);
  }

  .dot.passed {
    background: var(--flab-good-text);
  }

  .dot.pending {
    background: var(--flab-attention-text);
  }

  .log {
    display: block;
    max-height: 30vh;
    margin-bottom: 6px;
    padding: 8px 10px;
    overflow: auto;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    font: var(--flab-type-size-code) / 1.5 var(--flab-type-code);
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  .ask {
    font-weight: 600;
  }

  textarea {
    width: 100%;
    min-width: 0;
    min-height: 44px;
    margin-top: -6px;
    padding: 8px 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
  }

  .problem {
    padding: 8px 14px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .foot {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    padding: 10px 20px 14px;
    border-top: 1px solid var(--flab-line);
  }

  .over {
    margin-right: auto;
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }

  @media (pointer: coarse), (width < 760px) {
    .again,
    .out,
    summary,
    li > label,
    li.plain {
      min-height: 44px;
    }

    summary {
      align-content: center;
    }

    li > label,
    li > :global(a) {
      padding-block: 11px;
    }

    .foot > .main:last-child:not(:only-child) {
      flex: 1 1 auto;
    }
  }
</style>

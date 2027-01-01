<script lang="ts" module>
export type RunViewerContract = { inputs: { run: 'flab/run' } }
</script>

<script lang="ts">
import {
    type ActionResult,
    type DiffBlock,
    diff as diffBlock,
    type EvidenceRef,
    type Flab,
    type Ref,
    type Run,
    stages,
    stateWord,
    status,
    text as textBlock,
    type View,
    visibly,
  } from '@forkline/flab-tool'
import { onMount, tick, untrack } from 'svelte'
import { block } from './block.svelte.ts'
import Evidence from './Evidence.svelte'
import { Text } from './evidence.svelte.ts'
import {
  by,
  drawn,
  duration,
  hash,
  money,
  short,
  time,
  tokens,
  visitNames,
  whatItDoes,
  word,
} from './format.ts'
import QuestionBox from './QuestionBox.svelte'
import Spending from './Spending.svelte'

const { flab }: { flab: Flab<RunViewerContract> } = $props()

let ref = $state.raw<Ref<'flab/run'> | null>(null)
let run = $state.raw<Run>()
let view = $state.raw<View>() as View
/** The visit that is on the screen. */
let selected = $state(0)
/** Whether you chose it or are reading it. Otherwise the page follows the run. */
let chosen = false
/** A stage that the run hasn't reached, if you chose one. */
let ahead = $state<string>()
let patch = $state.raw<Text>()
/** The visit that made this diff. */
let patchFrom = $state(0)
let problem = $state<string>()
/** The conversation that its work item was made from. */
let madeFrom = $state.raw<Ref<'flab/conversation'>>()
/** That one was deleted. */
let madeFromGone = $state(false)
/** What came of the last thing you asked for at the top. */
let said = $state<string>()
/** An answer that didn't count. Its question may be gone by the time you look. */
let refused = $state<{ question: number; text: string }>()
/** Whether that is still to be seen. */
let unsure = false
let asking = $state<'cancel' | 'resume'>()
let changes: DiffBlock | undefined
let heading = $state<HTMLElement>()

const visit = $derived(run?.visits[selected])
const names = $derived(visitNames(run?.visits ?? []))
const outputs = $derived(
  (visit?.evidence ?? []).filter((item) => item.type !== 'diff') as Exclude<
    EvidenceRef,
    { type: 'diff' }
  >[],
)
/** The stage that waits for an answer. */
const asker = $derived(run?.stages.find(({ name }) => name === run?.question?.stage))
/** While it runs, these are only the things that it is doing now. */
const lost = $derived(run && run.state !== 'running' ? run.unknown : [])
/** For a decision, what the last agent said about it is worth more than an empty place. */
const reported = $derived(
  visit?.said ? visit : run?.visits.slice(0, selected).findLast((one) => one.said),
)
const report = $derived(visit?.said || visit?.state === 'waiting' ? reported : undefined)
const stageAhead = $derived(run?.stages.find(({ name }) => name === ahead))

onMount(() => {
  flab.watch('run', (next, nextView) => {
    view = nextView
    ref = next
    if (!nextView.isUpdate) {
      run = undefined
      chosen = false
      madeFrom = undefined
      madeFromGone = false
      ahead = problem = said = refused = asking = undefined
    } else if (unsure) said = undefined
    unsure = false
    void load()
  })
})

async function load() {
  if (!ref) return
  try {
    const record = await view.read(ref)
    problem = undefined
    // Follow the run: the newest stage that has something to show, or else the newest.
    const latest = record.visits.findLastIndex((visit) => visit.evidence.length > 0)
    const index = chosen ? selected : Math.max(0, latest)
    await show(record, index)
    await lookWhereFrom(record)
  } catch (error) {
    problem = (error as Error).message
  }
}

/** Without its work item, the run shows all the rest. */
async function lookWhereFrom({ ref: of, work }: Run) {
  const source = work ? (await view.read(work).catch(() => undefined))?.source : undefined
  if (of.id !== ref?.id) return
  madeFromGone = source?.kind === 'flab/conversation' && source.gone === true
  madeFrom =
    source?.kind === 'flab/conversation'
      ? { connection: 'local', kind: 'flab/conversation', id: source.id }
      : undefined
}

let asked = 0

/** Switches only once the diff is there, so the page never shows half of two stages. */
async function show(record: Run, index: number) {
  const ask = ++asked
  // A stage that has no diff of its own, such as a review that still runs, is about the one before.
  const diffs = record.visits.map(({ evidence }) => evidence.find(({ type }) => type === 'diff'))
  const from = diffs.findLastIndex((diff, at) => diff !== undefined && at <= index)
  const item = diffs[from]
  let next: Text | undefined
  if (item) next = patch?.isFor(item) ? patch : await new Text(item).read(view)
  // Another stage was chosen in the meantime.
  if (ask !== asked) return
  // Keep the one that is there, with the place where you are in it.
  if (next && next !== patch && patch?.equals(next)) {
    patch.key = next.key
    next = patch
  }
  const held = document.activeElement !== document.body
  run = record
  selected = index
  patch = next
  patchFrom = from
  await tick()
  if (held) keepPlace()
}

/** The button that you pressed can be gone afterwards. Then the keyboard goes on from the title. */
function keepPlace() {
  if (document.hasFocus() && document.activeElement === document.body) {
    heading?.focus({ preventScroll: true })
  }
}

function choose(index: number) {
  if (!run) return
  // At the newest one, the page follows the run again.
  chosen = index < run.visits.length - 1
  ahead = undefined
  void show(run, index)
}

/** A page or a commit that a note can name, and nothing of Flab's own. */
function address({ of, repository, branch, commit }: Run) {
  if (of?.url?.startsWith('https://')) return of.url
  const [only, ...others] = repository ?? []
  const at = branch?.commit ?? of?.commit ?? commit
  return only && !others.length && at ? `${only}@${at}` : ''
}

/** Flab's form for a new note of the product, which only the person commits. */
async function keep(run: Run, begins: Record<string, string>) {
  const id = `+${run.product ?? ''}`
  const target = { connection: 'local', kind: 'flab/note' as const, id }
  const from = address(run)
  const result = await flab.request('flab/note.edit', target, {
    ...begins,
    ...(from && { from }),
  })
  if (result.result === 'refused') said = `That didn’t happen. ${result.reason}`
}

/** What the last worker that said something said last. */
const lastWords = (run: Run) =>
  run.visits.findLast((visit) => visit.said?.length)?.said?.at(-1) ?? ''

const keepNote = (run: Run) => keep(run, { title: run.title.slice(0, 120), text: lastWords(run) })

function keepDecision(run: Run, { question, answer, message }: Run['answers'][number]) {
  void keep(run, {
    title: (question.text.split('\n')[0] ?? '').slice(0, 120),
    question: question.text.slice(0, 1_000),
    options: question.options.join('\n'),
    answer,
    text: message ?? '',
  })
}

async function act(what: 'cancel' | 'resume') {
  if (!ref || asking) return
  asking = what
  said = undefined
  const target = ref
  const { result, reason } = (await flab.request(`flab/run.${what}`, target)) as ActionResult & {
    reason?: string
  }
  if (target.id !== ref?.id) return
  asking = undefined
  unsure = result === 'unknown'
  said = {
    done: '',
    declined: '',
    // Only a work item can be out of date.
    outdated: '',
    refused: `That didn’t happen. ${reason}`,
    unknown: `${reason ?? 'Flab didn’t answer.'} So nobody knows whether this happened. This page shows it as soon as Flab does.`,
  }[result]
  await tick()
  keepPlace()
}

/**
 * What was typed for the next worker of each run and not sent, so that it is still there after
 * another run was shown, or in a new frame.
 */
let messages = $state<Record<string, string>>({})
/** As many as are kept. The oldest ones go. */
const mostMessages = 20
const messagesRead = untrack(() => flab.store)
  .get<Record<string, string>>('messages')
  .then((kept) => {
    messages = { ...kept, ...messages }
  })
  .catch(() => {})

function keepMessage(run: string, text: string) {
  const { [run]: _, ...others } = messages
  const all = Object.entries(others).slice(1 - mostMessages)
  messages = Object.fromEntries(text ? [...all, [run, text]] : all)
  // Not before the others were read, or they would be written over.
  void messagesRead.then(() => flab.store.set('messages', $state.snapshot(messages))).catch(() => {})
}

async function answer(question: number, answer: string, message: string | undefined) {
  const target = ref as Ref<'flab/run'>
  const values = { question, answer, ...(message ? { message } : {}) }
  const result = await flab.request('flab/run.answer', target, values)
  if (target.id === ref?.id) {
    const text = `Your answer “${word(answer)}” didn’t count.`
    refused =
      result.result === 'refused' ? { question, text: `${text} ${result.reason}` } : undefined
  }
  return result
}

/** The whole factory, with the way that this run took. */
const way = (place: Element) => {
  const made = untrack(() =>
    stages(place, {
      label: 'Stages',
      empty: 'It hasn’t started yet.',
      onSelect(stage, index) {
        if (index !== undefined) return choose(index)
        ahead = stage
      },
    }),
  )
  $effect(() => {
    if (!run) return
    const byName = run.stages.length > 0
    made.change({ selected: ahead ?? (byName ? (visit?.stage ?? null) : selected) })
    made.show(drawn(run))
  })
  return () => made.remove()
}

/** The keys of the diff work everywhere in this tool, not only inside it. */
function onkeydown(event: KeyboardEvent) {
  if (event.ctrlKey || event.metaKey || event.altKey || event.defaultPrevented) return
  if (event.target instanceof HTMLTextAreaElement) return
  if (event.key !== 'Tab') stay(event)
  if (event.key !== 'n' && event.key !== 'p') return
  chosen = true
  changes?.goTo(event.key === 'n' ? 1 : -1)
}

/** What you are reading stays, also when the run goes on to its next stage. */
function stay({ target }: Event) {
  if (target instanceof Element && target.closest('.diff, .visit, .report')) chosen = true
}

/** Who opened the pull request, which isn't who wrote what is in it. */
function openedBy({ opened_by, from }: NonNullable<Run['of']>) {
  const what = {
    you: 'you',
    team: 'in your team',
    outside: 'not in your team',
    bot: 'a bot',
    unknown: 'Flab doesn’t know whether they are in your team',
  }[from]
  if (from === 'you') return 'You'
  return opened_by ? `${opened_by}, ${what}` : 'Flab doesn’t know'
}

const megabytes = (bytes: number) => `${Math.round(bytes / 1024 / 1024)} MB`
</script>

<svelte:window {onkeydown} onpointerdown={stay} onwheel={stay} />

{#if problem}
  <p class="problem" role="alert">
    {problem} {run ? 'This is what Flab said before.' : ''}
    <button onclick={load}>Try again</button>
  </p>
{/if}

{#if !ref}
  <p class="empty">Select a run to see what happened.</p>
{:else if run}
  <header>
    <h1 bind:this={heading} tabindex="-1">{run.title}</h1>
    <span class="state" {@attach block(status, () => run && stateWord(run))}></span>
    <span class="buttons">
      {#if run.state === 'unknown' || run.state === 'queued'}
        <button aria-disabled={asking !== undefined} onclick={() => act('resume')}>
          {asking === 'resume' ? 'Starting…' : 'Go on with this run'}
        </button>
      {/if}
      {#if run.product && !run.tool}
        <button onclick={() => run && keepNote(run)}>Keep as a note</button>
      {/if}
      {#if run.state !== 'finished'}
        <button aria-disabled={asking !== undefined} onclick={() => act('cancel')}>
          {asking === 'cancel' ? 'Cancelling…' : 'Cancel run'}
        </button>
      {/if}
    </span>
    <p class="said" role="status">
      {said || (refused && refused.question !== run.question?.id ? refused.text : '')}
    </p>
    <dl class="facts">
      {#if run.tool}
        <div><dt>Tool</dt><dd>{run.tool.new ? 'A new one' : run.tool.name}</dd></div>
      {:else}
        <div><dt>Product</dt><dd>{run.product ?? 'unknown'}</dd></div>
      {/if}
      <div><dt>Factory</dt><dd>{short(run.factory)}</dd></div>
      {#if run.of}
        <div><dt>Repository</dt><dd>{run.of.repository}</dd></div>
        <div>
          <dt>{run.of.url ? 'Pull request' : 'Branch'}</dt>
          <dd>
            {#if run.of.url}
              <button class="link" onclick={() => run?.of?.url && flab.open(run.of.url)}>
                {run.of.url}
              </button>
            {:else}
              {run.of.ref}
            {/if}
          </dd>
        </div>
        <div><dt>Commit that was checked</dt><dd>{hash(run.of.commit)}</dd></div>
        {#if run.of.url}
          <div><dt>Opened by</dt><dd>{openedBy(run.of)}</dd></div>
        {/if}
      {:else}
        <div><dt>From commit</dt><dd>{hash(run.commit)}</dd></div>
      {/if}
      <div><dt>Started</dt><dd>{time(run.created)}, {by(run.started_by)}</dd></div>
      {#if madeFrom}
        <div>
          <dt>Made from</dt>
          <dd>
            {#if madeFromGone}
              A conversation that isn’t there any more
            {:else}
              <button onclick={() => madeFrom && flab.show(madeFrom)}>A conversation</button>
            {/if}
          </dd>
        </div>
      {/if}
    </dl>
  </header>

  <Spending {run} />

  {#if run.question}
    {#key `${run.ref.id} ${run.question.id}`}
      <QuestionBox
        question={run.question}
        stage={asker}
        visits={run.visits}
        warning={run.warning}
        context={run.context}
        answer={(text, message) => answer(run?.question?.id as number, text, message)}
        message={messages[run.ref.id] ?? ''}
        onMessage={(text) => keepMessage(run?.ref.id as string, text)}
        onOpen={(address) => void flab.open(address)}
      />
    {/key}
  {/if}

  {#if run.state === 'unknown'}
    <p class="problem">
      This run stopped half way, for example because the computer restarted. No agent works on it now.
      You can go on with it or cancel it.
    </p>
  {/if}
  {#if run.of}
    {#if run.state !== 'finished'}
      <p class="small quiet">
        Flab runs your checks on commit {hash(run.of.commit)} on this computer. They have no result yet.
      </p>
    {:else if run.checked_here === 'passed'}
      <p class="good">
        Checks passed here, on commit {hash(run.of.commit)}. That means your commands ended without an error. The
        branch decides what they start, so it doesn’t say that the change is good.
      </p>
    {:else if run.checked_here === 'failed'}
      <p class="problem">Checks failed here, on commit {hash(run.of.commit)}. What they said is below.</p>
    {:else}
      <p class="problem">
        Not known whether commit {hash(run.of.commit)} passes: not every check that your product has
        now has a result here.
        {run.reason ?? ''}
      </p>
    {/if}
  {/if}
  {#if run.branch}
    <p class="good">
      The result is on the branch <code>{run.branch.name}</code> in your repository, at
      {hash(run.branch.commit)}. Flab didn’t merge it.
    </p>
  {:else if run.result === 'succeeded' && !run.of}
    <p class="good">It’s done, and nothing had to change, so there is no branch.</p>
  {:else if run.result === 'cancelled'}
    <p class="problem">It was cancelled {by(run.cancelled_by)}. What it did so far is below.</p>
  {:else if run.result === 'failed' && !run.of}
    <p class="problem">It ended without a result. {run.reason ?? ''} What it did is below.</p>
  {/if}
  {#if run.problems.length || lost.length}
    <ul class="problem">
      {#each run.problems as text, index (index)}
        <li>{word(text)}</li>
      {/each}
      {#each lost as action, index (index)}
        <li>Flab doesn’t know how this ended: {action}</li>
      {/each}
    </ul>
  {/if}

  <div class="way" {@attach way}></div>

  {#if stageAhead}
    <section class="visit" aria-label="Stage {stageAhead.name}">
      <h2>{stageAhead.name}</h2>
      <span class="small quiet">The run hasn’t been here. {whatItDoes(stageAhead)}</span>
    </section>
  {:else if visit}
    {#if run.visits.length > run.stages.length || new Set(names).size !== new Set(run.visits.map((one) => one.stage)).size}
      <fieldset aria-label="Every visit, in order">
        {#each names as name, index (index)}
          <button aria-pressed={index === selected} onclick={() => choose(index)}>{name}</button>
        {/each}
      </fieldset>
    {/if}
    <section class="visit" aria-label="Stage {names[selected]}">
      <h2>{names[selected]}</h2>
      <span class="small quiet">
        {#if visit.state === 'running'}
          An agent or a check works on it{visit.started ? `, since ${time(visit.started)}` : ''}.
        {:else}
          {#if visit.seconds !== undefined}
            {duration(visit.seconds)}{#if visit.usage}, {tokens(visit.usage) ?? 'tokens unknown'}, {money(visit.usage) ?? 'cost unknown'}{/if}
          {/if}
          {#if visit.state === 'finished' && !visit.outcome}The run ended before this did.{/if}
        {/if}
      </span>
      {#if visit.without_tools}
        <p class="problem">
          The agent began without Flab’s tools, because the engine didn’t take them in time. It
          couldn’t read earlier stages at first.
        </p>
      {/if}
      {#each outputs as item (item.id)}
        <Evidence
          {item}
          {view}
          growing={visit.state === 'running'}
          onOpen={(address) => void flab.open(address)}
        />
      {/each}
      {#if visit.answer}
        <p>
          <strong>{word(visit.answer.answer)}</strong>
          <span class="small quiet">Answered {by(visit.answer.by)}</span>
        </p>
        {#if visit.answer.message}
          <blockquote>{visit.answer.message}</blockquote>
        {/if}
      {/if}
      {#if visit.operations?.length}
        <details>
          <summary>What its agent asked Flab for ({visit.operations.length})</summary>
          <ul class="small">
            {#each visit.operations as { at, operation, target, refused }, index (index)}
              <li>
                {time(at)} <code>{operation}</code> {target ?? ''}
                {#if refused}<strong>Flab refused: {refused}</strong>{/if}
              </li>
            {/each}
          </ul>
        </details>
      {/if}
    </section>
    {#if report}
      <section class="report" aria-label="What the agent said">
        <h2>{word(report.stage)} said</h2>
        {#each report.said ?? [] as answer, index (index)}
          <div
            {@attach block(
              (place) =>
                textBlock(place, { answer: true, heading: 3, onLink: (address) => void flab.open(address) }),
              () => answer,
            )}
          ></div>
        {/each}
      </section>
    {/if}
  {/if}

  {#if patch?.problem}
    <p class="problem" role="alert">The diff can’t be read. {patch.problem}</p>
  {:else if patch && !ahead}
    {#if patchFrom !== selected}
      <p class="small quiet">The changes so far, from {names[patchFrom]}:</p>
    {/if}
    {#if patch.next !== undefined}
      <p class="problem">
        This is the first part of a diff of {megabytes(patch.size)}.
        <button onclick={() => patch?.read(view)}>Read more</button>
      </p>
    {/if}
    {#key patch}
      <div
        class="diff"
        {@attach block(
          (place) => (changes = diffBlock(place, { empty: 'Nothing changed.' })),
          () => patch?.pieces.join(''),
        )}
      ></div>
    {/key}
  {:else if visit && !ahead}
    <p class="empty">
      {visit.state === 'running' ? 'The changes show here once the agent is done.' : 'This stage has no diff.'}
    </p>
  {/if}

  {#if run.goal}
    <details class="history">
      <summary>What its workers got of the goal “{visibly(run.goal.title)}”</summary>
      <p class="small quiet">
        {run.goal.notes_revision
          ? `As it was when the run started, with revision ${run.goal.notes_revision} of the notes. They may have changed since.`
          : 'As it was when the run started.'}
      </p>
      <!-- It scrolls, so the keyboard has to get there. -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <section class="goal" tabindex="0" aria-label="The goal as the workers got it">
        <pre>{visibly(run.goal.text)}</pre>
      </section>
    </details>
  {/if}

  {#if run.answers.length || run.resumed.length}
    <details class="history">
      <summary>Who decided what</summary>
      <ul class="small">
        {#each run.answers as answered, index (index)}
          {const { question, answer, message, by: asker, at } = $derived(answered)}
          <li>
            {time(at)} <strong>{question.stage}: {answer}</strong> {by(asker)}
            {#if message}<blockquote>{message}</blockquote>{/if}
            {#if run.product && !run.tool}
              <button onclick={() => run && keepDecision(run, answered)}>Keep as a decision</button>
            {/if}
          </li>
        {/each}
        {#each run.resumed as { at, by: asker }, index (index)}
          <li>{time(at)} <strong>resumed</strong> {by(asker)}</li>
        {/each}
      </ul>
    </details>
  {/if}
{:else if !problem}
  <p class="empty">Loading…</p>
{/if}

<style>
  :global(body) {
    display: flex;
    flex-direction: column;
    gap: 12px;
    overflow-y: auto;
    padding: calc(2px + 10 * var(--flab-shape-title-line)) var(--flab-space-frame)
      var(--flab-space-frame);
  }

  header {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 20px;
  }

  /* As wide as its longest word about, so that the buttons after it stay where they are. */
  .state {
    min-width: 6.5em;
    margin-left: -10px;
  }

  .link {
    min-height: 44px;
    padding: 0;
    background: none;
    color: var(--flab-selected-text);
    text-align: left;
    text-decoration: underline;
    overflow-wrap: anywhere;
  }

  h1 {
    overflow-wrap: anywhere;
    font-size: 1.25em;
    font-weight: 600;
    line-height: 1.3;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }

  h2 {
    font-size: 1em;
    font-weight: 600;
  }

  .said {
    width: 100%;
    color: var(--flab-attention-text);
  }

  fieldset {
    display: flex;
    flex: none;
    gap: 6px;
    min-width: 0;
    margin: 0;
    padding: 0;
    overflow-x: auto;
    border: 0;
  }

  fieldset button {
    flex: none;
    padding: 0 14px;
  }

  fieldset button[aria-pressed='true'] {
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
  }

  .report,
  .history {
    flex: none;
  }

  .goal {
    max-height: 320px;
    margin: 4px 0 0;
    padding: 10px 14px;
    overflow: auto;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
  }

  .goal pre {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  blockquote {
    margin: 4px 0;
    padding-left: 12px;
    border-left: 3px solid var(--flab-line);
    overflow-wrap: anywhere;
    white-space: pre-line;
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
    overflow-wrap: anywhere;
  }

  dl {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 18px;
    width: 100%;
    font-size: var(--flab-type-size-small);
  }

  dl div {
    display: flex;
    gap: 5px;
  }

  dt {
    color: var(--flab-text-quiet);
  }

  .way {
    flex: none;
  }

  /* As high as there is room, and the page scrolls when that isn't enough. */
  .diff {
    display: flex;
    flex: 1 0 min(360px, 100%);
    flex-direction: column;
    min-height: 0;
  }

  .visit {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 18px;
    border-block: 1px solid var(--flab-line);
  }

  summary {
    min-height: 44px;
    line-height: 44px;
  }

  details[open] {
    width: 100%;
  }

  .empty {
    margin: auto;
    color: var(--flab-text-quiet);
  }

  @media (width < 640px) {
    h1 {
      width: 100%;
    }
  }

  .problem,
  .good {
    flex: none;
    padding: 8px 14px;
    border-radius: var(--flab-shape-item);
    overflow-wrap: anywhere;
  }

  .good {
    background: var(--flab-good-fill);
    color: var(--flab-good-text);
  }

  .problem {
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }
</style>

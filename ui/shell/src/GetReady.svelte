<script lang="ts">
import { tick, untrack } from 'svelte'
import { type FlabApi, sentence } from './api.ts'
import type { Connections } from './connections.ts'
import FolderField from './FolderField.svelte'
import Plan from './ReadyPlan.svelte'
import Row from './ReadyRow.svelte'
import type { Check, FolderLook, Ready, ReadyPlan, ReadyState, Wish } from './ready.ts'
import { visibly } from './visibly.ts'

interface Props {
  api: FlabApi
  ready: Ready
  /** What Flab knows of this changed, so it looks again. */
  onChanged(): void
  /** Opens the form that starts a run, with this factory. */
  onStartRun(product: string, factory: string): void
}

const { api, ready, onChanged, onStartRun }: Props = $props()

let now = $state.raw<ReadyState>()
let problem = $state<string>()
/** Where a refusal belongs: the key of the row. */
let refused = $state<{ at: string; words: string }>()
let asked = $state.raw<{ at: string; wish: Wish; plan: ReadyPlan; isNew: boolean }>()
let busy = $state(false)
let trying = $state<string>()
/** The connections that need something of the person's own. */
let unset = $state.raw<{ name: string; title: string }[]>([])

let flabFolder = $state('')
let gitName = $state('')
let gitEmail = $state('')
const located: Record<string, string> = $state({})
let folder = $state('')
let found = $state.raw<FolderLook>()
let name = $state('')
let checks = $state<(Check & { on: boolean; from: string })[]>([])
let runProduct = $state('')
let runEngine = $state('')
let runModel = $state('')

async function read() {
  try {
    const state = await ready.state()
    now = state
    problem = undefined
    flabFolder ||= state.flab ?? state.suggested_flab
    gitName ||= state.git.name ?? ''
    gitEmail ||= state.git.email ?? ''
    const connections = api.connections as Connections | undefined
    const set = state.flab ? await connections?.all().catch(() => undefined) : undefined
    unset = (set?.connections ?? [])
      .filter((one) => one.lacks?.length)
      .map(({ name, title }) => ({ name, title: title ?? name }))
  } catch (error) {
    problem = String(error)
  }
}

$effect(() => {
  untrack(() => void read())
})

const failed = (at: string, error: unknown) => {
  refused = { at, words: sentence(String(error instanceof Error ? error.message : error)) }
}

/** Shows what a wish would do. */
async function wish(at: string, wanted: Wish) {
  refused = undefined
  asked = undefined
  try {
    const answer = await ready.change(wanted)
    if (answer.result === 'plan') asked = { at, wish: wanted, plan: answer.plan, isNew: false }
    else await done(wanted, answer.factory)
  } catch (error) {
    failed(at, error)
  }
}

async function agree() {
  if (!asked || busy) return
  const { at, wish: wanted, plan } = asked
  busy = true
  try {
    const answer = await ready.change(wanted, plan.agree)
    if (answer.result === 'plan') asked = { at, wish: wanted, plan: answer.plan, isNew: true }
    else {
      asked = undefined
      await done(wanted, answer.factory)
    }
  } catch (error) {
    asked = undefined
    failed(at, error)
    await read()
  } finally {
    busy = false
  }
}

async function done(wanted: Wish, factory: string | undefined) {
  if (wanted.what === 'product') {
    found = undefined
    folder = ''
  }
  await read()
  onChanged()
  if (wanted.what === 'first_run' && factory) {
    await tick()
    onStartRun(wanted.product, factory)
  }
}

async function tryEngine(engine: string) {
  refused = undefined
  trying = engine
  try {
    await ready.tryEngine(engine)
  } catch (error) {
    failed('engine', error)
  }
  trying = undefined
  await read()
}

async function lookAt() {
  refused = undefined
  asked = undefined
  found = undefined
  try {
    const seen = await ready.look(folder)
    found = seen
    name = seen.name
    checks = seen.checks.map((check) => ({ ...check }))
  } catch (error) {
    failed('product', error)
  }
}

const addProduct = () =>
  found &&
  wish('product', {
    what: 'product',
    folder: found.folder,
    name,
    checks: checks.filter(({ on }) => on).map(({ name, command }) => ({ name, command })),
  })

const engines = $derived(now?.engines ?? [])
const answering = $derived(engines.find((one) => one.tried?.ok))
const usable = $derived(engines.filter((one) => !one.missing))
const placed = $derived((now?.products ?? []).filter((one) => one.folder))
const unlocated = $derived((now?.products ?? []).filter((one) => !one.folder && one.repository))
const hasEngine = $derived(!!answering || !!now?.steps.talked)
const gitAbout = $derived(now?.git.ok ? `${now.git.name} <${now.git.email}>` : undefined)

$effect(() => {
  const first = placed[0]?.name
  if (first && !placed.some((one) => one.name === runProduct)) runProduct = first
  const engine = usable.find((one) => one.default) ?? answering ?? usable[0]
  if (engine && !usable.some((one) => one.name === runEngine)) runEngine = engine.name
})
$effect(() => {
  const model = engines.find((one) => one.name === runEngine)?.tried?.model
  if (model && !untrack(() => runModel)) runModel = model
})

function engineState(engine: ReadyState['engines'][number]) {
  if (engine.missing) return 'Not on this computer'
  if (!engine.tried) return 'Found, not tried'
  return engine.tried.ok ? 'Answers' : 'Didn’t answer'
}

const install: Record<string, string> = {
  opencode: 'Install it from https://opencode.ai, then look again.',
  claude: 'Install it from https://claude.com/product/claude-code and sign in, then look again.',
}

/** Flab commits for what follows, which Git can't do without a name. */
function toGitName() {
  const field = document.getElementById('ready-git-name')
  const row = field?.closest('details')
  if (row) row.open = true
  field?.focus()
}
</script>

<svelte:window onfocus={read} />

{#snippet nameFirst()}
  <p role="status">Git needs your name first.</p>
  <button onclick={toGitName}>Go to Git’s name</button>
{/snippet}

{#snippet row(at: string)}
  {#if refused?.at === at}<p class="problem" role="alert">{visibly(refused.words)}</p>{/if}
  {#if asked?.at === at}
    <Plan plan={asked.plan} isNew={asked.isNew} {busy} onYes={agree} onNo={() => (asked = undefined)} />
  {/if}
{/snippet}

<section class="ready" aria-labelledby="ready-title">
  <header>
    <h1 id="ready-title" class="page-title">Get ready</h1>
    <p class="quiet">
      {now?.complete
        ? 'Flab has all that it needs. You can change any of it here.'
        : 'Flab needs these before it can work. Do them in any order, and leave when you like.'}
    </p>
  </header>
  {#if problem}<p class="problem" role="alert">{visibly(problem)}</p>{/if}
  {#if now}
    <Row title="Git’s name for you" done={now.git.ok} state={now.git.ok ? 'Done' : 'To do'} about={gitAbout}>
      <p>Git writes it on each commit. Flab commits to your Flab repository when you say so.</p>
      <label class="field" for="ready-git-name">Name</label>
      <input id="ready-git-name" autocomplete="name" bind:value={gitName}>
      <label class="field" for="ready-git-email">Email</label>
      <input id="ready-git-email" type="email" autocomplete="email" bind:value={gitEmail}>
      <button onclick={() => wish('git', { what: 'git_name', name: gitName, email: gitEmail })}>
        Show what it would write
      </button>
      {@render row('git')}
    </Row>

    <Row
      title="Your Flab repository"
      done={!!now.flab}
      state={now.flab ? 'Done' : 'To do'}
      about={now.flab ?? undefined}
    >
      <p>
        A Git folder of yours that says what you build and how work on it gets done. Flab makes one,
        or uses one that you or your team have.
      </p>
      {#if now.flab_problem}<p class="problem" role="status">{sentence(visibly(now.flab_problem))}</p>{/if}
      {#if now.git.ok}
        <FolderField {ready} id="ready-flab" label="Folder" bind:value={flabFolder} />
        <button onclick={() => wish('flab', { what: 'flab', folder: flabFolder })}>
          Show what it would do
        </button>
        {@render row('flab')}
      {:else}
        {@render nameFirst()}
      {/if}
    </Row>

    <Row
      title="An engine"
      done={hasEngine && now.missing_engines.length === 0}
      state={hasEngine && now.missing_engines.length === 0 ? 'Done' : 'To do'}
      about={answering ? `${answering.name} answers` : undefined}
    >
      <p>The program that talks to a model and changes your code, such as OpenCode or Claude Code.</p>
      {#if now.missing_engines.length}
        <p class="problem" role="status">
          Your factories ask for engines that aren’t here: {visibly(now.missing_engines.join(', '))}.
          Add their commands to <code>engines</code> in settings.json.
        </p>
      {/if}
      <ul class="engines">
        {#each engines as engine (engine.name)}
          <li aria-label={engine.name}>
            <p><b>{visibly(engine.name)}</b> <span class="quiet">{engineState(engine)}</span></p>
            {#if engine.missing}
              <p class="small quiet">{install[engine.name] ?? `Flab can’t find ${visibly(engine.missing)}.`}</p>
            {:else}
              <p class="small quiet">{engine.may}</p>
              {#if engine.tried?.said}<p class="problem" role="status">{visibly(engine.tried.said)}</p>{/if}
              <p class="small quiet">
                {#if engine.tried?.ok}
                  It opened a session, and {engine.tried.deleted
                    ? 'deleted it again'
                    : 'keeps it, empty: it doesn’t delete sessions'}. Nothing was asked of a model, so a
                  sign-in that has run out shows first in a conversation.
                {:else}
                  The check starts it, opens one session and ends it. The session is deleted again if
                  the engine can do that.
                {/if}
              </p>
              <div class="buttons">
                <button aria-disabled={!!trying} onclick={() => !trying && tryEngine(engine.name)}>
                  {trying === engine.name ? 'Starting it…' : 'Check that it answers'}
                </button>
                {#if engine.default}
                  <span class="small quiet">For new conversations</span>
                {:else}
                  <button onclick={() => wish('engine', { what: 'engine', engine: engine.name })}>
                    Use for new conversations
                  </button>
                {/if}
              </div>
            {/if}
          </li>
        {/each}
      </ul>
      {@render row('engine')}
    </Row>

    <Row
      title="A product"
      done={placed.length > 0 && unlocated.length === 0}
      state={placed.length > 0 && unlocated.length === 0 ? 'Done' : 'To do'}
      about={placed.length ? placed.map(({ name }) => name).join(', ') : undefined}
    >
      {#if !now.flab}
        <p>First the Flab repository, which is where a product is written down.</p>
      {:else}
        <p>A product is something you build. Choose its folder, which Git keeps.</p>
        {#each unlocated as one (`${one.name} ${one.repository}`)}
          {const id = $derived(`ready-where-${one.name}`)}
          <p>
            Your Flab repository has <b>{visibly(one.name)}</b>. Where is
            <code>{visibly(one.repository ?? '')}</code> on this computer?
          </p>
          {#if one.problem}<p class="problem" role="status">{sentence(visibly(one.problem))}</p>{/if}
          <FolderField {ready} {id} label="Folder of {one.name}" bind:value={() => located[id] ?? '', (typed) => (located[id] = typed)} />
          <button
            onclick={() =>
              wish('product', { what: 'locate', repository: one.repository ?? '', folder: located[id] ?? '' })}
          >
            Show what it would write
          </button>
        {/each}
        {#if !now.git.ok}{@render nameFirst()}{/if}
        <FolderField {ready} id="ready-folder" label="Folder of a product to add" bind:value={folder} />
        <button onclick={lookAt}>Look at the folder</button>
        {#if found}
          {#if found.product}
            <p role="status">
              Your Flab repository has the product <b>{visibly(found.product)}</b> with this repository.
              Flab only writes down where it is.
            </p>
          {:else}
            <label class="field" for="ready-name">Name of the product</label>
            <input id="ready-name" bind:value={name}>
            <fieldset>
              <legend>Checks that Flab runs on each change</legend>
              {#if checks.length === 0}
                <p class="small quiet">Flab found none here. You can add them to the product’s file later.</p>
              {/if}
              {#each checks as check (check.name)}
                <label class="check">
                  <input type="checkbox" bind:checked={check.on}>
                  <span>{check.name}</span>
                  <input class="command" aria-label="Command of {check.name}" bind:value={check.command}>
                  <span class="small quiet">from {check.from}</span>
                </label>
              {/each}
              {#each found.hints as hint (hint)}<p class="small quiet">{visibly(hint)}</p>{/each}
              <p class="small quiet">Nothing from this folder runs now.</p>
            </fieldset>
          {/if}
          {#if now.git.ok}<button onclick={addProduct}>Show what Flab would add</button>{/if}
        {/if}
      {/if}
      {@render row('product')}
    </Row>

    {#if unset.length}
      <Row title="Connections of your team" done={false} state="To do">
        <p>These need something of yours, such as an account or a token’s file.</p>
        <ul>
          {#each unset as one (one.name)}
            <li>
              <a href="#tools/connect/{one.name}/set-up">Set up {visibly(one.title)}</a>
            </li>
          {/each}
        </ul>
      </Row>
    {/if}

    {#if placed.length > 0 && usable.length > 0}
      <Row
        title="A first run"
        done={now.steps.ran}
        state={now.steps.ran ? 'Done' : 'When you like'}
      >
        <p>
          A factory that comes with Flab: an agent makes a small change in a copy of your product, its
          checks run, and you accept it or send it back.
        </p>
        <label class="field" for="ready-run-product">Product</label>
        <select id="ready-run-product" bind:value={runProduct}>
          {#each placed as one (one.name)}<option value={one.name}>{one.name}</option>{/each}
        </select>
        <label class="field" for="ready-run-engine">Engine</label>
        <select id="ready-run-engine" bind:value={runEngine}>
          {#each usable as one (one.name)}<option value={one.name}>{one.name}</option>{/each}
        </select>
        <label class="field" for="ready-run-model">Model, as the engine calls it</label>
        <input id="ready-run-model" spellcheck="false" bind:value={runModel}>
        {#if now.git.ok}
          <button
            onclick={() =>
              wish('run', { what: 'first_run', product: runProduct, engine: runEngine, model: runModel })}
          >
            Start a small task
          </button>
          {@render row('run')}
        {:else}
          {@render nameFirst()}
        {/if}
      </Row>
    {/if}
  {/if}
</section>

<style>
  .ready {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
    width: 100%;
    max-width: 820px;
    padding-bottom: var(--flab-space-panel);
  }

  header p {
    margin-top: 5px;
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  /* As the fields of Flab's other forms. */
  input:not([type='checkbox']),
  select {
    width: 100%;
    max-width: 420px;
    min-width: 0;
    min-height: 44px;
    padding: 9px 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
  }

  .field {
    font-weight: 600;
  }

  fieldset {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
    width: 100%;
    margin: 0;
    padding: 0;
    border: 0;
  }

  .check {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    min-height: 44px;
  }

  .check input[type='checkbox'] {
    width: 18px;
    height: 18px;
  }

  .check input.command {
    flex: 1;
    min-width: 180px;
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  .engines {
    display: grid;
    gap: 14px;
    width: 100%;
  }

  .engines li {
    display: grid;
    justify-items: start;
    gap: 6px;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }

  .problem {
    padding: 8px 14px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }
</style>

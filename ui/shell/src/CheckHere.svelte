<script lang="ts">
import {
  diff,
  type Factory,
  type Product,
  type Ref,
  repositoryOf,
  type Ticket,
} from '@forkline/flab-tool'
import { openedByItself } from '@forkline/flab-tool/address'
import { onDestroy, tick, untrack } from 'svelte'
import { type BranchLook, type FlabApi, type NewLook, NoReply, Refusal } from './api.ts'
import { modal } from './hands.ts'
import NotesList from './NotesGoing.svelte'
import { noneChosen, notesOf } from './notes-going.svelte.ts'
import { visibly } from './visibly.ts'
import { type Watched, watched } from './watched.svelte.ts'
import { isSameAddress, type Repository } from './where.ts'

interface Props {
  api: FlabApi
  products: Product[]
  /** Why they can't be read, while there are none. */
  productsProblem: string | undefined
  /** The name of the product to start with. */
  product: string | undefined
  /** The pull request. Without one, the person names a branch. */
  ticket: Ticket | undefined
  onStarted(run: Ref, product: string): void
  onClose(): void
}

const { api, products, productsProblem, product: first, ticket, onStarted, onClose }: Props =
  $props()

/**
 * - `naming`: the person says which branch.
 * - `fetching`: Flab gets it, and nothing runs.
 * - `looked`: what would run is on the screen.
 * - `unknown`: a start whose answer was lost.
 */
let phase = $state<'naming' | 'fetching' | 'failed' | 'looked' | 'starting' | 'unknown'>(
  untrack(() => (ticket ? 'fetching' : 'naming')),
)
let look = $state.raw<BranchLook>()
let problem = $state<string>()
/** Why the person has to decide again. */
let again = $state<{ why: string; was: string }>()
/** The factory with an engine that they chose. None is only the checks. */
let factory = $state('')
let hasRead = $state(false)
let notes = $state.raw(noneChosen())
/** The products whose repository this is. */
let fitting = $state.raw<Product[]>()
let name = $state(
  untrack(() => (products.find((one) => one.name === first) ?? products[0])?.name ?? ''),
)
let repositories = $state.raw<string[]>([])
let repository = $state('')
let branch = $state('')

const listed: Watched<{ name: string; commit?: string }[]> = untrack(() =>
  watched(api, (reader) => reader.list('flab/factory', null) as Promise<never>),
)
onDestroy(() => listed.close())
const factories = $derived(
  listed.value?.filter((one): one is { name: string; commit: string } => !!one.commit) ?? [],
)

let dialog = $state<HTMLDialogElement>()
let heading = $state<HTMLElement>()
let box = $state<HTMLInputElement>()
/** Ends what is being fetched. */
let fetching: AbortController | undefined
/** What still waits for an answer then asks for nothing more. */
let isClosed = false
let key = crypto.randomUUID()

const who = $derived(look?.of.opened_by ? visibly(look.of.opened_by) : undefined)
const isStranger = $derived(look?.is_stranger ?? false)
const isPull = $derived(ticket !== undefined)
/** The address comes from a connector, and the browser opens it by itself. */
const pullPage = $derived(openedByItself(look?.of.url)?.href)
const hasEngineFiles = $derived(isStranger && (look?.instructions.length ?? 0) > 0)
const tooMany = $derived(isStranger && (look?.more_instructions ?? 0) > 0)
const chosen = $derived(factory.replace(/@.*/, ''))

/** The chosen factory, as the page can read it. The press reads it again. */
let definition = $state.raw<Factory>()
$effect(() => {
  const name = chosen
  definition = undefined
  if (!name) return
  const read = untrack(() =>
    watched(
      api,
      (reader) =>
        reader.read({ connection: 'local', kind: 'flab/factory', id: name }) as Promise<Factory>,
    ),
  )
  $effect(() => {
    definition = read.value
  })
  return () => read.close()
})
/** What the factory runs besides your checks. */
const ownCommands = $derived(
  definition?.plan.stages.flatMap(({ does, command }) =>
    does === 'command' && command ? [command] : [],
  ) ?? [],
)

/**
 * What a press means, in words that don't claim who wrote the code. Whether it is a stranger's is
 * what Flab says, and not who opened the pull request: a member can open one from somebody else's
 * branch.
 */
function meaning({ of, is_stranger }: BranchLook) {
  const on = 'on this computer and with your rights'
  const can = 'It can read your files and use your network. There is no sandbox.'
  const by = `Runs code from a pull request by ${who}`
  if (!is_stranger) {
    if (of.from === 'you') {
      return `Runs code from your own pull request ${on}. There is no sandbox.`
    }
    return `${by}, who is in your team, ${on}. There is no sandbox.`
  }
  if (of.from === 'you' || of.from === 'team') {
    const opened =
      of.from === 'you' ? 'You opened the pull request' : `${who}, in your team, opened it`
    const where = of.branch_repository
      ? `the branch is in ${visibly(of.branch_repository)}, and whoever has that can change it`
      : 'Flab doesn’t know that the branch is in your repository'
    return `Runs code of a stranger’s branch ${on}. ${opened}, but ${where}. ${can}`
  }
  if (of.from === 'outside') return `${by}, who isn’t in your team, ${on}. ${can}`
  if (of.from === 'bot') return `${by}, a bot, ${on}. ${can}`
  if (who) return `${by} ${on}. Flab doesn’t know who that is. ${can}`
  return `Runs code from elsewhere ${on}. Flab doesn’t know who wrote it. ${can}`
}

/** The products that have the repository of the pull request. The core reads their addresses. */
async function productsOf(address: string) {
  const reader = api.reader('flab', () => {})
  try {
    const all = (await reader.list('flab/repository', null)) as Repository[]
    const names = all.find((one) => isSameAddress(one.repository, address))?.products ?? []
    return products.filter((one) => names.includes(one.name))
  } catch {
    // Flab says itself what is wrong, for whichever is chosen.
    return products
  } finally {
    reader.close()
  }
}

async function fetchTicket() {
  if (!ticket) return
  phase = 'fetching'
  if (!fitting) {
    // Stop and closing count while this is read too: no branch is asked for after them.
    fetching?.abort()
    const mine = new AbortController()
    fetching = mine
    const address = repositoryOf(ticket.url)?.toLowerCase()
    const found = address ? await productsOf(address) : []
    if (mine.signal.aborted) return
    fitting = found
    const wanted = found.find((one) => one.name === first) ?? found[0]
    if (!wanted) {
      problem = address
        ? `No product here has the repository ${address}, so Flab doesn’t have your checks for it.`
        : 'This isn’t a pull request of GitHub or Forgejo, so Flab can’t get its branch.'
      phase = 'failed'
      return keepFocus()
    }
    name = wanted.name
  }
  const { connection, id } = ticket
  await fetchLook({ product: name, ticket: { connection, id } })
}

async function fetchBranch(event?: Event) {
  event?.preventDefault()
  const typed = branch.trim()
  if (!typed) {
    problem = 'Say which branch first.'
    return document.getElementById('check-branch')?.focus()
  }
  const ref = typed.startsWith('refs/') ? typed : `refs/heads/${typed}`
  // Somebody can press Enter before Flab has said which repository the product has.
  const asked = name
  await known
  if (asked !== name || phase === 'fetching') return
  await fetchLook({ product: asked, repository, ref })
}

async function fetchLook(wanted: NewLook) {
  if (isClosed) return
  fetching?.abort()
  const mine = new AbortController()
  fetching = mine
  phase = 'fetching'
  problem = undefined
  look = undefined
  // Nothing that was chosen for one commit is chosen for the next.
  factory = ''
  hasRead = false
  notes = noneChosen()
  key = crypto.randomUUID()
  keepFocus()
  try {
    const found = await api.look(wanted, mine.signal)
    if (mine.signal.aborted) return
    look = found
    phase = 'looked'
  } catch (error) {
    if (mine.signal.aborted) return
    problem =
      error instanceof Refusal || error instanceof NoReply ? error.message : String(error)
    phase = 'failed'
  }
  keepFocus()
}

function stop() {
  fetching?.abort()
  problem = 'You stopped it. Nothing was run.'
  phase = 'failed'
  keepFocus()
}

function retry() {
  if (ticket) return void fetchTicket()
  phase = 'naming'
  problem = undefined
}

/** A button that had the keyboard can be gone. Then it goes to the title, and never to a button. */
async function keepFocus() {
  await tick()
  const { activeElement } = document
  if (activeElement === document.body || activeElement === dialog) heading?.focus()
}

async function start() {
  if (phase === 'starting' || !look) return
  const needsTick = factory !== '' && hasEngineFiles
  if (needsTick && !hasRead) {
    problem = 'Say first that you have read the files, or run only your checks.'
    return box?.focus()
  }
  phase = 'starting'
  problem = undefined
  again = undefined
  const seen = look
  const read = needsTick ? seen.instructions.map(({ path }) => path) : []
  const result = await api.start({
    product: seen.product,
    of: {
      look: seen.id,
      commit: seen.of.commit,
      read,
    },
    ...(factory && { factory, notes: notesOf(seen.notes, notes) }),
    key,
  })
  if (result.result === 'done') {
    // The connection may not have this commit yet, and then the pull request would say “older”.
    api.looking?.again()
    onStarted(result.run, seen.product)
    return dialog?.close()
  }
  if (result.result === 'outdated') {
    again = { why: result.reason, was: seen.of.commit }
    if (ticket) await fetchTicket()
    else await fetchBranch()
    return
  }
  phase = result.result === 'unknown' ? 'unknown' : 'looked'
  if (result.result === 'refused') problem = result.reason
  if (result.result === 'unknown') {
    problem = result.reason ?? 'Flab didn’t answer, so the run may have started or not.'
  }
}

/** Until the repositories of the chosen product are there. */
let known: Promise<void> | undefined
$effect.pre(() => {
  const asked = name
  if (ticket) return
  repositories = []
  repository = ''
  known = api.talks.where(asked).then(
    (where) => {
      if (asked !== name) return
      repositories = where.repositories
      repository = where.repository
    },
    (error) => {
      if (asked === name) problem = error instanceof Error ? error.message : String(error)
    },
  )
})

const showDiff = (text: string) => (place: Element) => {
  const block = diff(place, { label: 'Difference', files: false })
  block.show(text)
  return () => block.remove()
}

const words = { added: 'added', changed: 'changed', removed: 'removed' }
const short = (commit: string) => commit.slice(0, 7)
const checkCount = (count: number) => (count === 1 ? 'the check' : `${count} checks`)

function open(element: HTMLDialogElement) {
  const back = modal(element)
  untrack(() => {
    // Never on a button: Enter by accident does nothing.
    if (ticket) heading?.focus()
    else document.getElementById('check-branch')?.focus()
  })
  return back
}
onDestroy(() => {
  isClosed = true
  fetching?.abort()
})

/** The products can be read after this has opened, and a pull request waits for them. */
const hasProducts = $derived(products.length > 0)
$effect(() => {
  if (hasProducts) untrack(() => void fetchTicket())
})
</script>

<dialog
  bind:this={dialog}
  {@attach open}
  aria-labelledby="check-title"
  aria-describedby={look ? 'check-meaning' : undefined}
  onclose={onClose}
>
  <header>
    <h2 id="check-title" class="panel-title" bind:this={heading} tabindex="-1">Check it here</h2>
    {#if look}
      <p id="check-meaning" class={['meaning', isStranger && 'stranger']}>{meaning(look)}</p>
    {:else if ticket}
      <p class="quiet">{visibly(ticket.id)} {visibly(ticket.title)}</p>
    {:else}
      <p class="quiet">A branch of a repository of yours that somebody else may have written.</p>
    {/if}
  </header>

  <!-- svelte-ignore a11y_no_noninteractive_tabindex: it scrolls, also with the keyboard -->
  <section class="body" aria-label="What this would run" tabindex="0">
    {#if again}
      <p class="attention" role="alert">
        {#if look && look.of.commit !== again.was}
          Not started. There is a newer commit than the one that you saw. You saw
          {short(again.was)}, and it is {short(look.of.commit)} now. Decide again.
        {:else}
          Not started. {again.why}
        {/if}
      </p>
    {/if}

    {#if ticket && fitting && fitting.length > 1}
      <label for="check-product">Whose checks</label>
      <select
        id="check-product"
        bind:value={name}
        onchange={() => void fetchTicket()}
        disabled={phase === 'starting' || phase === 'unknown'}
      >
        {#each fitting as one (one.name)}
          <option value={one.name}>{one.name}</option>
        {/each}
      </select>
    {/if}

    {#if !hasProducts && productsProblem}
      <p class="attention" role="alert">
        Flab couldn’t load your products. {visibly(productsProblem)}
      </p>
      <button type="button" onclick={() => api.lookAgain()}>Try again</button>
    {:else if !hasProducts}
      <p role="status">Flab is still reading your products.</p>
    {:else if phase === 'naming'}
      <form onsubmit={fetchBranch} novalidate>
        <label for="check-product">Product</label>
        <select id="check-product" bind:value={name}>
          {#each products as one (one.name)}
            <option value={one.name}>{one.name}</option>
          {/each}
        </select>
        {#if repositories.length > 1}
          <label for="check-repository">Repository</label>
          <select id="check-repository" bind:value={repository}>
            {#each repositories as one (one)}
              <option value={one}>{one}</option>
            {/each}
          </select>
        {/if}
        <label for="check-branch">Branch</label>
        <input id="check-branch" bind:value={branch} autocomplete="off" spellcheck="false" />
        <p class="small quiet">
          As it is called in {repository ? visibly(repository) : 'the repository'}, such as
          feature/login. Flab gets it into a private copy. Nothing of it runs.
        </p>
        <button type="submit">Get the branch</button>
      </form>
    {:else if phase === 'fetching'}
      <p role="status">Flab is getting the branch. Nothing of it runs.</p>
      <button type="button" onclick={stop}>Stop</button>
    {:else if phase === 'failed'}
      <p class="attention" role="alert">{visibly(problem ?? '')}</p>
      <button type="button" onclick={retry}>{ticket ? 'Try again' : 'Change the branch'}</button>
    {:else if look}
      <section>
        <h3>{visibly(look.title)}</h3>
        <dl>
          <dt>Commit</dt>
          <dd><code>{short(look.of.commit)}</code> of {visibly(look.of.ref)}</dd>
          <dt>Repository</dt>
          <dd>{visibly(look.of.repository)}</dd>
          {#if look.of.branch_repository}
            <dt>Branch is in</dt>
            <dd>{visibly(look.of.branch_repository)}</dd>
          {/if}
          {#if isPull}
            <dt>Opened by</dt>
            <dd>{who ?? 'Flab doesn’t know'}</dd>
          {/if}
          {#if look.commits_say.length > 0}
            <dt>Commits name</dt>
            <dd>
              {look.commits_say.map((one) => visibly(one)).join(', ')}
              <span class="small quiet">Anybody can write any name there.</span>
            </dd>
          {/if}
        </dl>
        {#if look.unused}
          <p class="small">{visibly(look.unused)}.</p>
        {/if}
        {#if pullPage}
          <p class="small">
            <a href={pullPage} target="_blank" rel="noreferrer noopener">Open the pull request</a>
          </p>
        {/if}
      </section>

      <section aria-labelledby="check-commands">
        <h3 id="check-commands">{factory ? 'Your checks' : 'Commands that will run'}</h3>
        {#if look.checks.length === 0}
          <p class="attention">
            {visibly(look.product)} has no checks, so there is nothing to run. Add them to its
            product.yaml, such as <code>checks: {'{ test: just test }'}</code>.
          </p>
        {:else}
          <ul class="commands">
            {#each look.checks as check (check.name)}
              <li><span>{visibly(check.name)}</span><code>{visibly(check.command)}</code></li>
            {/each}
          </ul>
          {#if factory}
            <p class="small">
              These aren’t all with a factory: see what {chosen} runs below.
            </p>
          {/if}
          <p class="small quiet">
            The commands are yours, from product.yaml. What they start comes from the branch, such as
            what its build file says.
          </p>
        {/if}
      </section>

      <section aria-labelledby="check-files">
        <h3 id="check-files">Changed files</h3>
        {#if !look.compared_with}
          <p class="small quiet">
            Flab found nothing to compare this with, so every file of the branch counts as added.
          </p>
        {:else}
          <p class="small quiet">Compared with {visibly(look.compared_with.branch)}.</p>
        {/if}
        <ul class="files">
          {#each look.files as file, index (index)}
            <li><code>{file.path}</code> <span class="quiet">{words[file.change]}</span></li>
          {:else}
            <li class="quiet">No file is different.</li>
          {/each}
        </ul>
        {#if look.more_files > 0}
          <p class="small">And {look.more_files} more, which aren’t listed here.</p>
        {/if}
      </section>

      <section aria-labelledby="check-difference">
        <h3 id="check-difference">Difference</h3>
        {#if look.diff}
          {#if look.diff.shortened}
            <p class="attention">
              The difference is too long, so only its beginning is here.
              {isPull ? 'Read the rest at the pull request.' : ''}
            </p>
          {/if}
          <div class="diff" {@attach showDiff(look.diff.text)}></div>
        {:else}
          <p class="small quiet">There is no difference to show.</p>
        {/if}
      </section>

      {#if factories.length > 0 && look.checks.length > 0}
        <section aria-labelledby="check-engine">
          <h3 id="check-engine">An engine too?</h3>
          <label for="check-factory">What runs</label>
          <select
            id="check-factory"
            bind:value={factory}
            onchange={() => {
              key = crypto.randomUUID()
              hasRead = false
              problem = undefined
            }}
            disabled={phase !== 'looked' || tooMany}
          >
            <option value="">Only your checks, without an engine</option>
            {#each factories as one (one.name)}
              <option value={`${one.name}@${one.commit}`}>
                The factory {one.name} ({one.commit.slice(0, 7)})
              </option>
            {/each}
          </select>
          {#if factory && definition?.plan.stages.some(({ does }) => does === 'work' || does === 'foreman')}
            <NotesList
              {api}
              product={look.product}
              shown={look.notes}
              chosen={notes}
              isAboutBranch
              disabled={phase !== 'looked'}
              onChange={(chosen) => {
                notes = chosen
                key = crypto.randomUUID()
              }}
            />
          {/if}
          {#if tooMany}
            <p class="small">
              This branch changes too many of the files that an engine reads or runs by itself to
              show them all here. So only your checks can run.
            </p>
          {:else if factory}
            <p class="small">
              The stages of {chosen} decide which of your checks run. An engine reads files of the
              branch, and can run some of them without asking.
            </p>
            {#if ownCommands.length > 0}
              <p class="small">It also runs commands of its own:</p>
              <ul class="commands">
                {#each ownCommands as command, index (index)}
                  <li><code>{visibly(command)}</code></li>
                {/each}
              </ul>
            {:else}
              <p class="small">
                The factory is read when you press, and it can run commands of its own that aren’t
                listed here.
              </p>
            {/if}
            {#if isStranger}
              <p class="small">
                If it changes something, the result is a branch in your repository with these
                commits, and a later run on it shows no warning.
              </p>
            {/if}
            {#if hasEngineFiles}
              <p>This branch adds, changes or removes these files that an engine reads or runs by itself:</p>
              <ul class="files">
                {#each look.instructions as file, index (index)}
                  <li><code>{file.path}</code> <span class="quiet">{words[file.change]}</span></li>
                {/each}
              </ul>
              <p class="small quiet">
                Those files can name others, and files that your default branch already has aren’t
                listed here.
              </p>
              <label class="tick">
                <input
                  type="checkbox"
                  bind:checked={hasRead}
                  bind:this={box}
                  onchange={() => (problem = undefined)}
                />
                I have read these files
              </label>
            {:else if isStranger}
              <p class="small quiet">
                It adds, changes or removes none of the files that Flab knows an engine reads by
                itself. Engines can read more than those.
              </p>
            {/if}
          {/if}
        </section>
      {/if}

      {#if look.work}
        <p class="small quiet">The run is added to the work item that you made from this pull request.</p>
      {/if}
    {/if}
  </section>

  <footer>
    {#if problem && (phase === 'looked' || phase === 'unknown' || phase === 'naming')}
      <p class="attention" role="alert">
        {visibly(problem)}
        {#if phase === 'unknown'}You can ask again. That can’t start two runs.{/if}
      </p>
    {/if}
    <div class="buttons">
      <button type="button" onclick={() => dialog?.close()}>Close</button>
      {#if look && look.checks.length > 0}
        <button
          type="button"
          class="main"
          aria-disabled={phase === 'starting'}
          onclick={start}
          onkeydown={(event) => event.repeat && event.preventDefault()}
        >
          {#if phase === 'starting'}
            Starting…
          {:else if phase === 'unknown'}
            Ask again
          {:else if factory}
            Run this code here with {chosen}
          {:else if isStranger}
            Run this code on my computer
          {:else}
            Run {checkCount(look.checks.length)} on my computer
          {/if}
        </button>
      {/if}
    </div>
  </footer>
</dialog>

<style>
  dialog {
    width: min(760px, 100vw - 24px);
    max-height: calc(100dvh - 24px);
    padding: 0;
    overflow: hidden;
  }

  dialog[open] {
    display: flex;
    flex-direction: column;
  }

  header {
    flex: none;
    padding: 18px 20px 12px;
    border-bottom: 1px solid var(--flab-line);
  }

  header p {
    margin-top: 8px;
    overflow-wrap: anywhere;
  }

  .meaning {
    font-weight: 600;
  }

  .stranger {
    padding: 10px 14px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .body {
    flex: 1 1 auto;
    min-height: 0;
    padding: 14px 20px;
    overflow: auto;
  }

  footer {
    flex: none;
    padding: 12px 20px 16px;
    border-top: 1px solid var(--flab-line);
  }

  .body section {
    margin-bottom: 22px;
  }

  h3 {
    margin-bottom: 6px;
    font: inherit;
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  dl {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 2px 14px;
    overflow-wrap: anywhere;
  }

  dt {
    color: var(--flab-text-quiet);
  }

  dd {
    margin: 0;
  }

  ul {
    margin: 6px 0;
    padding: 0;
    list-style: none;
  }

  a {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    color: var(--flab-selected-text);
  }

  .body section p {
    margin-block: 6px;
  }

  .commands li {
    display: grid;
    gap: 2px;
    margin-bottom: 8px;
  }

  .commands code {
    padding: 8px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  .files {
    max-height: 200px;
    overflow: auto;
    overflow-wrap: anywhere;
  }

  .diff {
    display: flex;
    flex-direction: column;
    height: min(360px, 45dvh);
    margin-top: 8px;
  }

  label {
    display: block;
    margin: 8px 0 6px;
    font-weight: 600;
  }

  .tick {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
  }

  .tick input {
    width: 20px;
    height: 20px;
    accent-color: var(--flab-accent-fill);
  }

  input:not([type='checkbox']),
  select {
    width: 100%;
    min-height: 44px;
    padding: 9px 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
  }

  form {
    display: grid;
  }

  form button {
    justify-self: start;
  }


  .body form p {
    margin: 6px 0 14px;
  }

  .attention {
    margin-bottom: 14px;
    padding: 8px 14px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
    overflow-wrap: anywhere;
    white-space: pre-line;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 10px;
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }
</style>

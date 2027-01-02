<script lang="ts">
/**
 * “Next step”: a work item, a run or a branch out of a conversation. It is Flab's own form, over the
 * page, so no tool reaches it, and nothing is made until the person presses its button. See
 * `docs/decisions/0057-the-field-is-flabs.md#next-step-makes-work`.
 */
import type { Conversation, Product } from '@forkline/flab-tool'
import { diff } from '@forkline/flab-tool/diff'
import { onDestroy, untrack } from 'svelte'
import type { FlabApi } from '../api.ts'
import NotesList from '../NotesGoing.svelte'
import { writeNote as onNote } from '../notes.svelte.ts'
import { NotesGoing, noneChosen, notesOf } from '../notes-going.svelte.ts'
import { exactly, visibly } from '../visibly.ts'
import { type Watched, watched } from '../watched.svelte.ts'
import { type Form, keep, load } from './next.ts'
import Starts from './Starts.svelte'
import type { TalkServices } from './services.ts'
import type { EngineAbout, Made, NewNext, NextLook, Where } from './source.ts'
import { canLook, startsOfAny } from './starts.ts'
import { Steady } from './steady.svelte.ts'
import { sizeOf } from './words.ts'

interface Props {
  api: FlabApi
  services: TalkServices
  /** As it is now. */
  talk: Conversation
  onMade(made: Made): void
  onClose(): void
}

const { api, services, talk, onMade, onClose }: Props = $props()
const id = untrack(() => talk.ref.id)
const { talks, forms } = untrack(() => services)

const me = Symbol('next step')
forms.add(me)
onDestroy(() => forms.delete(me))

let dialog = $state<HTMLDialogElement>()
let form = $state.raw<Form>(load(id))
let lost = $state(false)
function set(change: Partial<Form>) {
  form = { ...form, ...change }
  lost = !keep(id, form)
}
/** A change of what gets made is another wish. */
const wish = (change: Partial<Form>) => set({ ...change, key: crypto.randomUUID() })

// What there is to make something from

/** The first look. Its title and text stay as they were shown, whatever happens meanwhile. */
let first = $state.raw<NextLook>()
let look = $state.raw<NextLook>()
let failed = $state<string>()
let looks = 0
async function lookAt() {
  const mine = ++looks
  try {
    const now = await talks.next(id)
    if (mine !== looks) return
    first ??= now
    look = now
    failed = undefined
  } catch (error) {
    if (mine === looks) failed = String(error)
  }
}
/** The copy changes with a turn. */
const moved = $derived(
  JSON.stringify([talk.state, talk.turn, talk.branches?.length, talk.waiting?.length]),
)
$effect(() => {
  void moved
  untrack(() => void lookAt())
})

const products: Product[] = $derived(services.products)
const productName = $derived(
  form.product ?? talk.product ?? (products.length === 1 ? (products[0]?.name ?? '') : ''),
)
const product = $derived(products.find((one) => one.name === productName))

const listed: Watched<{ name: string; commit?: string }[]> = untrack(() =>
  watched(api, (reader) => reader.list('flab/factory', null) as Promise<never>),
)
onDestroy(() => listed.close())
const factories = $derived(
  (listed.value ?? []).filter((one): one is { name: string; commit: string } => !!one.commit),
)
const full = (one: { name: string; commit: string } | undefined) =>
  one && `${one.name}@${one.commit}`
const factory = $derived(
  form.factory ?? (product && !product.factory ? (factories.length === 1 ? full(factories[0]) : '') : ''),
)
/** The version that the product’s own factory stands for, which is shown and sent. */
const standard = $derived(
  product?.factory?.includes('@')
    ? product.factory
    : full(factories.find((one) => one.name === product?.factory)),
)

/** The checkout of the product, which a run "from your commit" starts from. */
let where = $state.raw<Where>()
let whereProblem = $state<string>()
let wheres = 0
async function lookAtCheckout(name: string) {
  const mine = ++wheres
  whereProblem = undefined
  try {
    const now = await talks.where(name)
    if (mine === wheres) where = now
  } catch (error) {
    if (mine !== wheres) return
    where = undefined
    whereProblem = visibly(String(error))
  }
}
/** Apart, so that typing doesn’t look again. */
const lookedFor = $derived(form.make === 'run' ? productName : '')
$effect(() => {
  const name = lookedFor
  where = undefined
  if (name) untrack(() => void lookAtCheckout(name))
})
function lookAgain() {
  if (form.make === 'run' && productName && document.visibilityState === 'visible')
    void lookAtCheckout(productName)
}

/** What a worker can be, because some start things of the repository by themselves. */
let canBe = $state.raw<Record<string, EngineAbout> | 'failed'>()
/** Why the list of engines didn’t come. */
let noEngines = $state<string>()
function lookForEngines() {
  canBe = undefined
  void talks.engines().then(
    ({ about = {} }) => {
      canBe = about
    },
    (error) => {
      noEngines = visibly(String(error))
      canBe = 'failed'
    },
  )
}
untrack(lookForEngines)

// The text

/** As long as a title can be, also when signs made it longer. */
const title = $derived(form.title ?? [...exactly(first?.title ?? '')].slice(0, 200).join(''))
const text = $derived(
  // A note starts from what the engine said, and not from what was asked.
  form.text ?? exactly((form.make === 'note' ? first?.answer : first?.text) ?? ''),
)

// The kinds of thing

const hasCopy = $derived(talk.place?.type === 'copy')
const copy = $derived(look?.copy ?? undefined)
const changed = $derived((copy?.files.length ?? 0) > 0)
/** Without the lines that only Git needs. They would be in the way of the code. */
const patch = $derived(visibly(copy?.diff.replace(/^index [0-9a-f.]+( \d+)?\n/gm, '') ?? ''))
function showChange(place: HTMLElement) {
  const block = diff(place, { label: 'What changed' })
  $effect(() => block.show(patch))
  return () => block.remove()
}
/** A run can start from the copy if the copy is one of its product's repository. */
const fromCopy = $derived(changed && talk.product === productName)
const from = $derived(fromCopy ? form.from : 'commit')
const make = $derived(form.make === 'branch' && !hasCopy ? 'work' : form.make)
const usesCopy = $derived(make === 'branch' || (make === 'run' && from === 'copy'))
const short = (commit: string | undefined) => commit?.slice(0, 7) ?? ''
/** A name of a file on one line, so that it can't look like two, or say something about itself. */
const named = (path: string) =>
  exactly(path).replace(/[\n\t]/g, (sign) => (sign === '\n' ? '⟨000A⟩' : '⟨0009⟩'))
const version = (name: string) => name.replace(/@(.{7}).*/, ' ($1)')

/** What isn't committed in the checkout and doesn't go into a run. */
const left = $derived(where?.changed.filter(({ path }) => !takes(path)) ?? [])
function takes(path: string) {
  return from === 'copy' && (copy?.taken.includes(path) ?? false)
}

// Letting the engine write it

let asking = $state(false)
let summaryProblem = $state<string>()
let answerState = $state<'waiting' | 'working'>()
const asked = $derived(form.asked)

async function askEngine(event: MouseEvent) {
  if (asking || asked || phase !== 'writing' || !writes.allows(event)) return
  asking = true
  summaryProblem = undefined
  const result = await talks.summarize(id, crypto.randomUUID(), make === 'note')
  asking = false
  if (result.result === 'done') set({ asked: result.value.message, offered: undefined })
  else summaryProblem = visibly(result.reason ?? 'Flab didn’t answer, so look at the conversation.')
}

let checking = false
async function check() {
  const message = form.asked
  // What arrives waits while it isn't known what a press did: it would make another wish of it.
  if (!message || checking || phase !== 'writing') return
  checking = true
  try {
    const summary = await talks.summary(id, message)
    if (form.asked !== message || phase !== 'writing') return
    if (summary.state === 'done') arrived(summary.text)
    else if (summary.state === 'failed') {
      set({ asked: undefined })
      summaryProblem = visibly(summary.reason)
    } else answerState = summary.state
  } catch (error) {
    summaryProblem = visibly(String(error))
  } finally {
    checking = false
  }
}
$effect(() => {
  if (!asked) return
  untrack(() => void check())
  const timer = setInterval(check, 1_000)
  return () => clearInterval(timer)
})

/** What the person wrote is never replaced without asking. */
function arrived(written: string) {
  const proposal = exactly(written)
  if (form.wrote === 'person') set({ asked: undefined, offered: proposal })
  else wish({ asked: undefined, text: proposal, wrote: 'engine' })
  announce = form.offered ? 'The engine wrote a text. Choose which to keep.' : 'The engine wrote it.'
}
let announce = $state('')

// Pressing the button

const isAsking = $derived((talk.open?.length ?? 0) > 0)
let phase = $state<'writing' | 'sending' | 'unknown'>('writing')
let problem = $state<string>()

const loadingProducts = $derived(
  services.productsProblem ? visibly(services.productsProblem) : 'Flab is still loading your products.',
)

/** Why the button can't work, in words. */
const blocked = $derived.by(() => {
  if (!first) return 'Flab is still looking.'
  // The product goes along with a work item too.
  if (make === 'work' && !services.productsRead) return loadingProducts
  if (usesCopy || make === 'branch') {
    if (look?.busy) return look.busy
    if (look?.copy_problem) return `Nothing can be taken from the copy: ${visibly(look.copy_problem)}`
    if (make === 'branch' && !changed) return 'The copy has no changes, so there is nothing to make a branch of.'
    if (!copy) return 'There is no private copy to take from.'
  }
  if (make === 'run') {
    if (!services.productsRead) return loadingProducts
    if (!products.length) return 'There is no product yet. Add one in Setup.'
    if (!product) return 'Choose a product first.'
    if (product.problems.length) return `${product.name} can’t start a run yet. ${product.problems.join(' ')}`
    if (!product.factory && !factory) return 'Choose a factory first. This product doesn’t name one.'
    if (factory ? !listed.value : !standard) return 'Flab is still looking for the factory of this product.'
    if (whereProblem) return whereProblem
    if (from === 'commit' && !where?.commit)
      return where ? 'There is no commit to start from.' : 'Flab is still looking at the folder.'
    // What the repository starts by itself has to be there to see.
    if (canBe === 'failed') return `Flab couldn’t load the list of engines. ${noEngines}`
    if (canBe === undefined || (canLook(canBe) && !where))
      return 'Flab is still looking at what this repository starts by itself.'
  }
  return ''
})

/** What a press would send now. */
const wanted = $derived.by((): NewNext => {
  const start: NewNext['from'] =
    usesCopy && copy
      ? { type: 'copy', tree: copy.tree }
      : make === 'run' && where?.commit
        ? { type: 'commit', commit: where.commit }
        : undefined
  const version = factory || standard
  return {
    make: make === 'note' ? 'work' : make,
    title: title.trim(),
    text: make === 'branch' ? '' : text,
    wrote: form.wrote,
    key: form.key,
    ...(make !== 'branch' && productName && { product: productName }),
    ...(make === 'run' && version && { factory: version }),
    ...(start && { from: start }),
  }
})
/** The notes of the product that the run would get. */
const going = new NotesGoing(untrack(() => api), () =>
  wanted.make === 'run' && productName && wanted.from
    ? {
        product: productName,
        text: `${wanted.title}\n${wanted.text}`,
        from: wanted.from,
        conversation: id,
        ...(wanted.factory && { factory: wanted.factory }),
      }
    : undefined,
)
const chosen = $derived(form.notes ?? noneChosen())
/** What was sent and not answered. */
let sent = $state.raw<NewNext>()
// Another wish than the one that was sent, so what is said about that one doesn't hold for it.
$effect(() => {
  // While it isn't known where it starts, nothing says that this changed.
  if (phase !== 'unknown' || !sent || (sent.from && !wanted.from)) return
  if (JSON.stringify(wanted) !== JSON.stringify(sent)) phase = 'writing'
})

async function press(event: MouseEvent) {
  if (phase === 'sending' || !buttons.allows(event) || blocked) return
  if (make === 'note') {
    void onNote({ product: productName, title: title.trim(), text })
    return dialog?.close()
  }
  if (!title.trim()) {
    problem = 'Give it a title first.'
    return document.getElementById('next-title')?.focus()
  }
  const now = wanted
  const before = form
  // Kept before it is sent: if the answer gets lost and the page goes, the same press is still the
  // same wish.
  set({
    make,
    title,
    ...(make !== 'branch' && { text }),
    product: productName,
    factory: factory || undefined,
    from,
  })
  sent = now
  phase = 'sending'
  problem = undefined
  const notes = make === 'run' && { notes: notesOf(going.shown, chosen) }
  const result = await talks.make(id, { ...now, ...notes })
  if (result.result === 'done') {
    keep(id, undefined)
    onMade(result.value)
    return dialog?.close()
  }
  phase = result.result === 'unknown' ? 'unknown' : 'writing'
  problem = visibly(result.reason ?? 'Flab didn’t answer, so it may have been made or not.')
  // It was refused, so what Flab puts together may go on changing.
  if (phase === 'writing') {
    const { title, text, product, factory, from } = before
    set({ title, text, product, factory, from })
  }
  // What it was refused for may have changed.
  void lookAt()
  going.again()
  if (form.make === 'run' && productName) void lookAtCheckout(productName)
}

/** A text field as high as its text, up to what the style allows. */
function grow(field: HTMLTextAreaElement) {
  void text
  field.style.height = 'auto'
  // With its border, which `scrollHeight` doesn't count.
  field.style.height = `${field.scrollHeight + field.offsetHeight - field.clientHeight}px`
}

// No button does something else than it said when the person decided to press it

const placeOf = (element: HTMLElement | undefined) => {
  const { left, top, right, bottom } = element?.getBoundingClientRect() ?? new DOMRect()
  return [left, top, right, bottom].map(Math.round).join(' ')
}
let bar = $state<HTMLElement>()
let engine = $state<HTMLElement>()
const buttons = new Steady(
  () => placeOf(bar),
  () => false,
)
const writes = new Steady(
  () => '',
  () => false,
)
let offer = $state<HTMLElement>()
const engines = new Steady(
  () => '',
  () => false,
)
$effect(() => {
  void [offer, form.offered]
  engines.touch()
})
const sign = $derived(
  JSON.stringify([
    make,
    productName,
    factory,
    from,
    // Only the commit or the tree that a press would send. A work item takes neither.
    wanted.from,
    // Not what is typed: only what arrives.
    form.wrote === 'engine' && form.text,
    form.offered,
    going.sign,
    chosen.added,
    blocked,
    isAsking,
  ]),
)
$effect(() => {
  void sign
  buttons.touch()
})
$effect(() => {
  void engine
  writes.touch()
})

const labels = {
  work: 'Make the work item',
  run: 'Start the run',
  branch: 'Make the branch',
  note: 'Go on to the note',
}
const wrote = {
  flab: 'Flab put this together from the conversation.',
  engine: 'The engine wrote this. It is a proposal, so read all of it.',
  person: 'You wrote or changed this.',
}
</script>

<svelte:window onfocus={lookAgain} />

{#snippet files(list: readonly string[], more = 0)}
  <ul class="files">
    {#each list as path, at (at)}
      <li><bdi>{named(path)}</bdi></li>
    {/each}
    {#if more > 0}<li class="quiet">and {more} more</li>{/if}
  </ul>
{/snippet}

<dialog
  bind:this={dialog}
  {@attach (element) => {
    element.showModal()
    element.querySelector<HTMLElement>('h2')?.focus()
  }}
  aria-labelledby="next-heading"
  onclose={onClose}
>
  <div class="body">
    <h2 id="next-heading" class="panel-title" tabindex="-1">Next step</h2>
    <p class="words" role="status">{announce}</p>

    {#if isAsking}
      <div class="attention">
        <p>The engine asks you something in this conversation.</p>
        <button onclick={() => dialog?.close()}>Go to the question</button>
      </div>
    {/if}

    <!-- First what there is, and then what should become of it. -->
    {#if copy && changed}
      <section aria-labelledby="next-change">
        <h3 id="next-change">
          {copy.files.length + copy.more_files === 1
            ? '1 file changed'
            : `${copy.files.length + copy.more_files} files changed`}
        </h3>
        <div class="change" {@attach showChange}></div>
        {#if copy.cut}<p class="small quiet">It goes on. Flab shows the beginning.</p>{/if}
      </section>
    {/if}

    <fieldset disabled={phase === 'sending'}>
      <legend>What should this become?</legend>
      <label>
        <input type="radio" name="next-make" checked={make === 'work'} onchange={() => wish({ make: 'work' })} />
        A work item
      </label>
      <label>
        <input type="radio" name="next-make" checked={make === 'run'} onchange={() => wish({ make: 'run' })} />
        A run of a factory
      </label>
      <label>
        <input type="radio" name="next-make" checked={make === 'note'} onchange={() => wish({ make: 'note' })} />
        A note of a product
      </label>
      {#if hasCopy}
        <label>
          <input type="radio" name="next-make" checked={make === 'branch'} onchange={() => wish({ make: 'branch' })} />
          Only a branch
        </label>
      {/if}
    </fieldset>

    {#if !first}
      <p class="quiet">{failed ? visibly(failed) : 'Loading…'}</p>
    {:else}
      <label for="next-title">{make === 'branch' ? 'Name' : 'Title'}</label>
      <input
        id="next-title"
        value={title}
        autocomplete="off"
        readonly={phase === 'sending'}
        oninput={(event) => wish({ title: event.currentTarget.value })}
      />
      {#if make === 'branch'}
        <p class="small quiet">The branch is named after it, under <code>flab/</code>.</p>
      {:else}
        <label for="next-text">Text</label>
        <p id="next-wrote" class={['small', form.wrote === 'engine' ? 'attention' : 'quiet']}>
          {make === 'note' && form.wrote === 'flab' ? 'This is the engine’s last answer.' : wrote[form.wrote]}
        </p>
        <textarea
          id="next-text"
          {@attach grow}
          rows="3"
          value={text}
          readonly={phase === 'sending'}
          aria-describedby="next-wrote"
          oninput={(event) => wish({ text: event.currentTarget.value, wrote: 'person' })}
        ></textarea>
        {#if form.offered !== undefined}
          <section class="offer" aria-labelledby="next-offer" bind:this={offer}>
            <p id="next-offer"><strong>The engine wrote a text too.</strong> Which one stays?</p>
            <pre>{form.offered}</pre>
            <div class="row">
              <button disabled={phase === 'sending'} onclick={() => set({ offered: undefined })}>
                Keep mine
              </button>
              <button
                aria-disabled={!engines.ready || phase !== 'writing'}
                onclick={(event) =>
                  phase === 'writing' &&
                  engines.allows(event) &&
                  wish({ text: form.offered, wrote: 'engine', offered: undefined })}
              >
                Use the engine’s
              </button>
            </div>
          </section>
        {/if}
        <div class="row" bind:this={engine}>
          <button
            aria-disabled={!writes.ready || asking || !!asked || phase !== 'writing'}
            onclick={askEngine}
          >
            Let the engine write it
          </button>
          <span class="small quiet">
            {#if asked}
              {answerState === 'waiting'
                ? 'Your request waits for the end of the engine’s turn.'
                : 'The engine writes. You can go on here meanwhile.'}
            {:else}
              Sends a message in this conversation.
            {/if}
          </span>
        </div>
        {#if summaryProblem}<p class="problem" role="alert">{summaryProblem}</p>{/if}
      {/if}

      {#if make !== 'branch'}
        <label for="next-product">Product</label>
        <select
          id="next-product"
          disabled={phase === 'sending'}
          value={productName}
          onchange={(event) => wish({ product: event.currentTarget.value, factory: undefined, notes: undefined })}
        >
          <option value="">{make === 'run' ? 'Choose one' : 'None'}</option>
          {#each products as one (one.name)}
            <option value={one.name}>{visibly(one.name)}</option>
          {/each}
        </select>
      {/if}

      {#if make === 'note'}
        <p class="small quiet">
          Nothing is saved yet. You see the note in Flab’s form, and then what a commit would change.
        </p>
      {:else if make === 'work'}
        <p class="small quiet">
          The work item gets the title, the text and a link to this conversation. No files and no
          cards go with it.
        </p>
      {:else if make === 'run' && product}
        <label for="next-factory">Factory</label>
        <select
          id="next-factory"
          disabled={phase === 'sending'}
          value={factory}
          onchange={(event) => wish({ factory: event.currentTarget.value || undefined })}
        >
          <option value="">{product.factory ? `This product’s: ${version(standard ?? product.factory)}` : 'Choose one'}</option>
          {#each factories as one (one.name)}
            <option value={`${one.name}@${one.commit}`}>{one.name}, its latest version ({short(one.commit)})</option>
          {/each}
        </select>
        {#if fromCopy}
          <fieldset disabled={phase === 'sending'}>
            <legend>Where it starts</legend>
            <label>
              <input type="radio" name="next-from" checked={from === 'commit'} onchange={() => wish({ from: 'commit' })} />
              {where?.commit
                ? `From your commit ${short(where.commit)}. The factory does the work again.`
                : 'From your commit'}
            </label>
            <label>
              <input type="radio" name="next-from" checked={from === 'copy'} onchange={() => wish({ from: 'copy' })} />
              From what is in the private copy, as a new branch
            </label>
          </fieldset>
        {:else if where?.commit}
          <p>It starts from your commit <code>{short(where.commit)}</code>.</p>
        {/if}
      {/if}

      {#if make === 'run' && going.shown}
        <NotesList
          {api}
          product={productName}
          shown={going.shown}
          {chosen}
          disabled={phase === 'sending'}
          onChange={(notes) => wish({ notes })}
        />
      {/if}

      {#if make === 'run' && canBe && canBe !== 'failed'}
        {#each startsOfAny(where, canBe) as found (found.kind)}
          <Starts {found} worker />
        {/each}
      {/if}

      {#if make === 'run' && look?.copy_problem && talk.product === productName && from !== 'copy'}
        <p class="problem">Nothing can be taken from the copy: {visibly(look.copy_problem)}</p>
      {/if}

      {#if make === 'run' && from === 'commit' && where}
        <p class="small quiet">
          Only what is committed goes into the run.{left.length
            ? ' These files aren’t, and stay in your folder:'
            : ' Ignored files stay in your folder.'}
        </p>
        {#if left.length}{@render files(left.map(({ path }) => path))}{/if}
      {/if}

      {#if usesCopy}
        {#if look?.busy}
          <p class="problem">{look.busy}</p>
        {:else if look?.copy_problem}
          <p class="problem">Nothing can be taken from the copy: {visibly(look.copy_problem)}</p>
        {:else if copy}
          <section class="copy" aria-label="What the branch gets">
            <p>
              {make === 'run' ? 'Flab first makes a branch' : 'A branch'} under <code>flab/</code> in
              your repository, on top of <code>{short(copy.start)}</code>, the commit that the copy was
              made from. It is one commit with these files. Your files and your checkout stay as they are.
            </p>
            {#if copy.taken.length}
              <p>
                Your changes that weren’t committed, which you took along, are part of that commit.
              </p>
            {/if}
            {#if copy.files.length}
              <p><strong>Goes along</strong></p>
              <ul class="files">
                {#each copy.files as file, at (at)}
                  <li>
                    <bdi>{named(file.path)}</bdi>
                    <span class="small quiet">{file.change}{file.yours ? ', taken along from your folder' : ''}</span>
                  </li>
                {/each}
                {#if copy.more_files > 0}<li class="quiet">and {copy.more_files} more</li>{/if}
              </ul>
            {:else}
              <p>The copy has no changes.</p>
            {/if}
            {#if copy.ignored.length}
              <p><strong>Stays behind</strong> <span class="small quiet">Git ignores these in the copy</span></p>
              {@render files(copy.ignored, copy.more_ignored)}
            {/if}
            {#each look?.elsewhere ?? [] as other (other.folder)}
              <p class="attention">
                The engine also works in <code>{visibly(other.folder)}</code>. The branch doesn’t
                have what is there.
                {#if other.get}To get its commits: <code>{visibly(other.get)}</code>.{/if} Commit
                the rest there first.
              </p>
            {/each}
            {#if copy.uncommitted}
              <p class="problem">No branch can be made yet: {visibly(copy.uncommitted)}</p>
            {/if}
            {#if make === 'run' && left.length}
              <p><strong>Also stays behind</strong> <span class="small quiet">not committed in your folder, and not in the copy</span></p>
              <ul class="files">
                {#each left as file, at (at)}
                  <li><bdi>{named(file.path)}</bdi> <span class="small quiet">{sizeOf(file.size)}</span></li>
                {/each}
              </ul>
            {/if}
          </section>
        {/if}
      {/if}
    {/if}
  </div>

  <div class="foot">
    {#if blocked && first}
      <p class="small quiet" role="status">
        {blocked}
        {#if make === 'run' && canBe === 'failed'}
          <button onclick={lookForEngines}>Try again</button>
        {/if}
      </p>
    {/if}
    {#if problem}
      <p class="problem" role="alert">
        {problem}{phase === 'unknown' ? ' Pressing again can’t make it twice.' : ''}
      </p>
    {/if}
    {#if lost}
      <p class="small attention" role="alert">This browser doesn’t keep what you write here.</p>
    {/if}
    <div class="row end" bind:this={bar}>
      <button onclick={() => dialog?.close()}>Close</button>
      <button
        class="main"
        aria-disabled={!buttons.ready || phase === 'sending' || blocked !== ''}
        onclick={press}
      >
        {phase === 'sending' ? 'Making it…' : labels[make]}
      </button>
    </div>
  </div>
</dialog>

<style>
  dialog {
    width: min(640px, 100vw - 16px);
    max-height: calc(100dvh - 16px);
    padding: 0;
    overflow: hidden;
  }

  /* The buttons stay where they are, however long the rest is. */
  dialog[open] {
    display: flex;
    flex-direction: column;
    height: calc(100dvh - 16px);
  }

  .body {
    display: grid;
    /* Otherwise a text field gets one line when there is more than fits. */
    grid-auto-rows: max-content;
    flex: 1;
    align-content: start;
    gap: 8px;
    min-height: 0;
    padding: 16px 20px;
    overflow-x: hidden;
    overflow-y: auto;
    overflow-wrap: anywhere;
  }

  .foot {
    display: grid;
    flex: none;
    gap: 8px;
    max-height: 40%;
    padding: 10px 20px 14px;
    overflow-y: auto;
    border-top: 1px solid var(--flab-line);
    overflow-wrap: anywhere;
  }

  h2 {
    outline: none;
  }

  section[aria-labelledby='next-change'] {
    display: grid;
    gap: 6px;
    min-width: 0;
  }

  h3 {
    margin: 0;
    font: inherit;
    font-weight: 600;
  }

  /* The question below it stays in view. */
  .change {
    display: flex;
    min-width: 0;
    max-height: 38vh;
  }

  .change > :global(.flab-block) {
    flex: 1;
    min-width: 0;
    min-height: 0;
  }

  fieldset {
    display: flex;
    flex-wrap: wrap;
    gap: 0 18px;
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }

  legend {
    padding: 0;
    font-weight: 600;
  }

  fieldset label {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 44px;
  }

  label[for] {
    margin-top: 6px;
    font-weight: 600;
  }

  input:not([type='radio']),
  select,
  textarea {
    width: 100%;
    min-width: 0;
    min-height: 44px;
    padding: 9px 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
  }

  textarea {
    max-height: calc(12lh + 20px);
    overflow-y: auto;
    resize: none;
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }

  .row span {
    flex: 1 1 180px;
  }

  .end {
    justify-content: flex-end;
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }

  .attention,
  .problem {
    padding: 8px 14px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .offer,
  .copy {
    display: grid;
    gap: 6px;
    min-width: 0;
    padding: 10px 12px;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-item);
  }

  .files {
    display: grid;
    gap: 2px;
    margin: 0;
    padding-left: 18px;
  }

  pre {
    max-height: 30vh;
    margin: 0;
    padding: 8px 10px;
    overflow: auto;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  .words {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }
</style>

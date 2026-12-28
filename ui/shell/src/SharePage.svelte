<!--
  Giving away what is yours: choose it, look at everything that would be public, and get a folder.
  Flab sends nothing anywhere. The words in the files are only ever text.
-->
<script lang="ts">
import { tick, untrack } from 'svelte'
import { SvelteSet } from 'svelte/reactivity'
import { type Problem, sentence } from './api.ts'
import ProblemList from './ProblemList.svelte'
import SharePlace from './SharePlace.svelte'
import type { Author, ShareAnswer, SharedFile, ShareList, ShareQuestion, ShareWish, Sharing } from './share.ts'
import { byLine, type Found } from './shared-places.ts'
import { visibly } from './visibly.ts'

interface Props {
  share: Sharing
  /** What the person pressed “Share” next to, such as `tools/board`. */
  wanted: string
}

const { share, wanted }: Props = $props()

const LICENCES = ['Apache-2.0', 'GPL-3.0-or-later', 'MIT']

let list = $state.raw<ShareList>()
let problem = $state<string>()
/** Those that belong with what was chosen, ticked or not. */
let offered = $state.raw<string[]>([])
const chosen = new SvelteSet<string>()
let name = $state('')
let email = $state('')
/** None at the beginning. */
let licence = $state('')
let otherName = $state('')
let licenceText = $state('')
/** Only what the person typed. Without it, Flab says where. */
let to = $state('')

let question = $state.raw<ShareQuestion>()
let broken = $state.raw<Problem[]>()
let done = $state.raw<Extract<ShareAnswer, { result: 'done' }>>()
let refused = $state<string>()
let busy = $state<string>()
let changed = $state.raw<string[]>([])
const looked = new SvelteSet<string>()
let copied = $state<string>()
let turn = 0

untrack(() => {
  share.list().then(
    (found) => {
      list = found
      name = found.author?.name ?? ''
      email = found.author?.email ?? ''
      take(wanted)
    },
    (error) => {
      problem = why(error)
    },
  )
})

const why = (error: unknown) => sentence(error instanceof Error ? error.message : String(error))
const known = (what: string) => list?.can.find((one) => one.what === what)
const rest = $derived(list?.can.filter(({ what }) => !offered.includes(what)) ?? [])

/** It and what belongs with it, all ticked, for the person to leave out. */
function take(first: string) {
  const all = [first]
  for (let at = 0; at < all.length; at++) {
    for (const { what } of known(all[at] as string)?.goes_with ?? [])
      if (!all.includes(what)) all.push(what)
  }
  const found = all.filter((what) => known(what))
  offered = [...new Set([...offered, ...found])]
  for (const what of found) chosen.add(what)
}

const missing = (what: string) =>
  [...chosen].flatMap((one) => known(one)?.goes_with.filter((other) => other.what === what) ?? [])

function toggle(what: string, on: boolean) {
  if (on) take(what)
  else chosen.delete(what)
  again()
}

const fileOf = (path: string) => question?.files.find((file) => file.path === path)
// With what was found, so that a tick is gone when a line has something more.
const keyOf = ({ file, line, whys }: Found) => JSON.stringify([file, line, whys])
const places = $derived(byLine(question?.places ?? []))
const left = $derived(places.filter((place) => !looked.has(keyOf(place))).length)

function wish(): ShareWish {
  const called = licence === 'other' ? otherName.trim() : licence
  const author: Author | undefined = name.trim() && email.trim() ? { name, email } : undefined
  return {
    what: [...chosen],
    ...(to.trim() && { to: to.trim() }),
    ...(called && { licence: { name: called, ...(licenceText.trim() && { text: licenceText }) } }),
    ...(author && { author }),
  }
}

/** Once something was shown, it follows what the person changes. */
function again() {
  if (question || broken) void ask(wish())
}

const same = (a: SharedFile | undefined, b: SharedFile) =>
  a !== undefined && a.text === b.text && a.size === b.size

/** A tick only stays for a place in a file that is as it was. */
function keepTicks(before: ShareQuestion, after: ShareQuestion, saidYes: boolean) {
  const old = new Map(before.files.map((file) => [file.path, file]))
  const stay = new Set(
    after.files
      .filter((file) => same(old.get(file.path), file) && (file.text !== undefined || !saidYes))
      .map(({ path }) => path),
  )
  const still = new Set(byLine(after.places).filter(({ file }) => stay.has(file)).map(keyOf))
  for (const key of looked) if (!still.has(key)) looked.delete(key)
}

function difference(before: ShareQuestion, after: ShareQuestion) {
  const said: string[] = []
  const old = new Map(before.files.map((file) => [file.path, file]))
  for (const file of after.files) {
    if (!old.has(file.path)) said.push(`${visibly(file.path)} is new.`)
    else if (!same(old.get(file.path), file)) said.push(`${visibly(file.path)} changed.`)
    old.delete(file.path)
  }
  for (const path of old.keys()) said.push(`${visibly(path)} is gone.`)
  const known = new Set(byLine(before.places).map(keyOf))
  const more = byLine(after.places).filter((place) => !known.has(keyOf(place))).length
  if (more > 0) said.push(`${more} ${more === 1 ? 'place is' : 'places are'} new to look at.`)
  if (said.length === 0) said.push('A file that isn’t shown here changed, such as a picture.')
  return said
}

async function ask(next: ShareWish, saidYes = false) {
  const mine = ++turn
  busy = saidYes ? 'Flab is making the folder.' : 'Flab is looking at it.'
  refused = undefined
  const before = question
  try {
    const answer = await share.give(next)
    if (mine !== turn) return
    broken = answer.result === 'broken' ? answer.problems : undefined
    done = answer.result === 'done' ? answer : undefined
    if (answer.result === 'asks') {
      if (before) keepTicks(before, answer.question, saidYes)
      changed = saidYes && before ? difference(before, answer.question) : []
      question = answer.question
      if (!before || saidYes) void tick().then(() => document.getElementById('share-result')?.focus())
    } else question = undefined
    if (done) void tick().then(() => document.getElementById('share-done')?.focus())
  } catch (error) {
    if (mine !== turn) return
    question = undefined
    broken = undefined
    refused = why(error)
  } finally {
    if (mine === turn) busy = undefined
  }
}

function look(event: Event) {
  event.preventDefault()
  if (chosen.size === 0) refused = 'Choose at least one thing to share.'
  else void ask(wish())
}

function make() {
  if (!question || busy || left > 0) return
  void ask(question.again, true)
}

async function copy(words: string) {
  try {
    await navigator.clipboard.writeText(words)
    copied = 'Copied.'
  } catch {
    copied = 'The browser didn’t let Flab copy. Select the text and copy it.'
  }
}

const size = (bytes: number) =>
  bytes < 1000 ? `${bytes} bytes` : `${Math.round(bytes / 1000)} kB`
</script>

{#snippet command(words: string, label: string)}
  <div class="command">
    <code>{visibly(words)}</code>
    <button aria-label="Copy {label}" onclick={() => copy(words)}>Copy</button>
  </div>
{/snippet}

{#snippet pick(what: string)}
  {#if known(what)}
    {const one = $derived(known(what))}
    <label>
      <input type="checkbox" checked={chosen.has(what)} onchange={(event) => toggle(what, event.currentTarget.checked)} />
      <span>{visibly(one?.title ?? '')} <span class="quiet">{one?.kind} <code>{visibly(what)}</code></span></span>
    </label>
    {#if !chosen.has(what)}
      {#each missing(what) as { without }}<p class="note">{visibly(without)}</p>{/each}
    {/if}
  {/if}
{/snippet}

<div class="page">
  {#if problem}
    <p class="note" role="alert">{visibly(problem)}</p>
  {:else if done}
    <section aria-labelledby="share-done">
      <h3 id="share-done" tabindex="-1">The folder is made. Nothing was sent anywhere.</h3>
      <p>It has one commit, and none of the history of your Flab repository.</p>
      {@render command(done.folder, 'the folder')}
      <h4>If you want to make it public</h4>
      <p>Make a new, empty repository, and type these in a terminal. Flab runs none of them.</p>
      {#each done.push as line, at (at)}{@render command(line, `command ${at + 1}`)}{/each}
      <h4>What somebody else does then</h4>
      <p>They add it with this, or in Tools, “From others”. Flab shows them what it can do before it adds it.</p>
      {@render command('flab add <address of your repository>', 'the command to add it')}
      <p>To try that yourself before you push:</p>
      {@render command(`flab add '${done.folder.replaceAll("'", "'\\''")}'`, 'the command to try it')}
      <p role="status">{copied ?? ''}</p>
    </section>
  {:else if list}
    <form novalidate onsubmit={look}>
      <fieldset>
        <legend>What goes in</legend>
        {#each offered as what (what)}{@render pick(what)}{/each}
        {#if offered.length === 0}
          <p>There is no <code>{visibly(wanted)}</code> in your Flab repository.</p>
        {/if}
        {#if rest.length > 0}
          <details>
            <summary>Something else of yours, too</summary>
            {#each rest as { what } (what)}{@render pick(what)}{/each}
          </details>
        {/if}
        <p class="quiet">{list.not_yet}</p>
      </fieldset>

      <fieldset>
        <legend>Who the commit is by</legend>
        <p>Your name and e-mail address become public. Change them here for this one commit.</p>
        <label class="field">Name <input bind:value={name} onchange={again} autocomplete="off" /></label>
        <label class="field">E-mail <input type="email" bind:value={email} onchange={again} autocomplete="off" /></label>
      </fieldset>

      <fieldset>
        <legend>Licence</legend>
        <p>Without a licence, others may look, but in general may not copy or change it.</p>
        {#each LICENCES as one (one)}
          <label><input type="radio" name="licence" value={one} bind:group={licence} onchange={again} /> {one}</label>
        {/each}
        <label><input type="radio" name="licence" value="other" bind:group={licence} onchange={again} /> Another one</label>
        {#if licence === 'other'}
          <label class="field">Its name <input bind:value={otherName} onchange={again} autocomplete="off" /></label>
        {/if}
        {#if licence}
          <label class="field">
            Its whole text, saved as the file LICENSE (you can leave it empty)
            <textarea rows="4" bind:value={licenceText} onchange={again}></textarea>
          </label>
          <button
            type="button"
            onclick={() => {
              licence = ''
              again()
            }}>No licence after all</button
          >
        {/if}
      </fieldset>

      <label class="field">
        The folder to make (the full path of a new or empty one)
        <input class="path" bind:value={to} onchange={again} placeholder={question?.to ?? 'Next to your Flab repository'} autocomplete="off" spellcheck="false" />
      </label>

      {#if !question}
        <button class="main" aria-disabled={!!busy}>Show what would be public</button>
      {/if}
    </form>

    <div role="status">{#if busy}<p>{busy}</p>{/if}</div>
    {#if refused}<p class="note" role="alert">{visibly(refused)}</p>{/if}
    {#if broken}
      <div class="note" role="alert">
        <p>It wouldn’t work for others, so nothing was written.</p>
        <ProblemList problems={broken} />
        <button type="button" onclick={() => void ask(wish())}>Look again</button>
      </div>
    {/if}

    {#if question}
      <section aria-labelledby="share-result">
        <h3 id="share-result" tabindex="-1">What would be public</h3>
        {#if changed.length > 0}
          <div class="note" role="alert">
            <p>Something changed meanwhile, so no folder was made. Look again:</p>
            <ul>
              {#each changed as words}<li>{words}</li>{/each}
            </ul>
          </div>
        {/if}

        <h4>Places to look at</h4>
        <p class="note">{question.search}</p>
        {#if places.length === 0}
          <p>Flab found no place that looks private.</p>
        {:else}
          <ul class="places">
            {#each places as place (keyOf(place))}
              <SharePlace
                {place}
                file={fileOf(place.file)}
                all={question.places}
                looked={looked.has(keyOf(place))}
                onLooked={(on) => (on ? looked.add(keyOf(place)) : looked.delete(keyOf(place)))}
              />
            {/each}
          </ul>
        {/if}

        <h4>Every file that will be public ({question.files.length})</h4>
        <ul class="files">
          {#each question.files as file (file.path)}
            <li>
              <details>
                <summary><code>{visibly(file.path)}</code> <span class="quiet">{size(file.size)}</span></summary>
                {#if file.text !== undefined}
                  <pre>{visibly(file.text)}</pre>
                {:else}
                  <p>It isn’t text, or it is too long to show. Open it in your Flab repository.</p>
                {/if}
              </details>
            </li>
          {/each}
        </ul>
        {#if question.left_out.length > 0}
          <h4>What stays out</h4>
          <ul>
            {#each question.left_out as [path, what] (path)}
              <li><code>{visibly(path)}</code>, because it {visibly(what)}</li>
            {/each}
          </ul>
        {/if}

        <h4>Before you make it</h4>
        <ul>
          {#each question.says as words}<li>{visibly(words)}</li>{/each}
        </ul>
        <p>One commit, “{visibly(question.message)}”, in <code>{visibly(question.to)}</code></p>
        {#if left > 0}
          <p id="share-left">{left} {left === 1 ? 'place is' : 'places are'} still to look at.</p>
        {/if}
        <button
          class="main"
          aria-disabled={!!busy || left > 0}
          aria-describedby={left > 0 ? 'share-left' : undefined}
          onclick={make}>Make the folder</button
        >
      </section>
    {/if}
  {/if}
</div>

<style>
  .page,
  form,
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .page {
    max-width: 760px;
  }

  fieldset {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
    min-width: 0;
    margin: 0;
    padding: 12px;
    border: var(--flab-shape-border) solid var(--flab-line);
    border-radius: var(--flab-shape-item);
  }

  legend,
  h3,
  h4 {
    font-weight: 600;
  }

  h3,
  h4 {
    margin: 0;
    font-size: 1em;
  }

  h3 {
    font-size: 1.25em;
    outline: none;
  }

  h4 {
    margin-top: 10px;
  }

  p {
    margin: 0;
  }

  label,
  summary {
    min-height: 44px;
    align-content: center;
    cursor: pointer;
  }

  label:has([type='checkbox'], [type='radio']) {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  [type='checkbox'],
  [type='radio'] {
    flex: none;
    width: 20px;
    height: 20px;
  }

  .field {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 4px;
    cursor: auto;
    font-weight: 600;
  }

  /* As the fields of Flab's other forms. */
  input:not([type='checkbox'], [type='radio']),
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
    /* Not the weight of the label around it. */
    font-weight: 400;
  }

  textarea {
    resize: vertical;
  }

  input.path:not([type]) {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  button {
    justify-self: start;
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }

  .note {
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  ul {
    margin: 0;
    padding-left: 20px;
  }

  .places,
  .files {
    padding: 0;
    list-style: none;
  }

  code,
  pre {
    font: var(--flab-type-size-code) / 1.5 var(--flab-type-code);
  }

  pre {
    margin: 0;
    padding: 8px 10px;
    overflow: auto;
    max-height: 420px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    white-space: pre-wrap;
  }

  .command {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .command code {
    flex: 1;
    min-width: 0;
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
  }
</style>

<script lang="ts">
/**
 * Commit, push and open a pull request with one press. Before it, this says what goes where. It is
 * Flab's own, over the page, so no tool reaches it. See
 * `docs/decisions/0055-where-a-conversation-works.md#out-of-your-computer`.
 */
import { onDestroy, tick, untrack } from 'svelte'
import { type GitFile, type GitStep, sentence } from '../api.ts'
import Told from '../form/Told.svelte'
import Words from '../form/Words.svelte'
import { modal } from '../hands.ts'
import Icon from '../Icon.svelte'
import { exactly, visibly } from '../visibly.ts'
import { howItEnded, type Kind, type Outward } from './outward.svelte.ts'
import PullRequest from './PullRequest.svelte'
import type { TalkServices } from './services.ts'
import { steadyIn } from './steady.svelte.ts'

interface Props {
  services: TalkServices
  outward: Outward
  /** The agent works, so a message to it waits. */
  isWorking: boolean
  /** Shows the change beside the conversation. */
  onChange?: (() => void) | undefined
  /** Opens the form that makes a work item, a run or a note of it. */
  onNext?: (() => void) | undefined
  onClose(): void
}

const { services, outward, isWorking, onChange, onNext, onClose }: Props = $props()
const { forms } = untrack(() => services)
const me = Symbol('commit and push')
forms.add(me)
onDestroy(() => {
  forms.delete(me)
  outward.close()
})
untrack(() => void outward.open())

let dialog = $state<HTMLDialogElement>()
let heading = $state<HTMLElement>()
const steady = steadyIn(() => dialog)

const look = $derived(outward.look)
const { plan, running, pull } = $derived(outward)
const isBusy = $derived(running !== undefined)
/** The commit part of the plan has files to choose, or a reason why not. */
const hasFiles = $derived((look?.files.length ?? 0) > 0)
const asksFor = $derived(plan.includes('pull_request') || (running === 'pull_request' && !pull))

/** What the person looks at. Flab begins with what comes next. */
let chosen = $state<'changes' | 'pull'>()
const view = $derived(pull ? (chosen ?? (outward.next === 'view' ? 'pull' : 'changes')) : 'changes')
$effect(() => {
  // Looking at it is the press that lets Flab ask GitHub.
  if (view === 'pull') untrack(() => void outward.readChecks(true))
})
async function show(next: 'changes' | 'pull') {
  chosen = next
  await tick()
  heading?.focus()
}

// The branch

let typed = $state<string>()
const branch = $derived(typed ?? look?.branch ?? '')
async function useBranch() {
  if (typed === undefined) return
  const name = typed.trim()
  if (name === look?.branch) {
    typed = undefined
    return
  }
  outward.change({ branch: name || undefined })
  await outward.lookAgain()
  // What Flab couldn't take stays there to be changed.
  if (!outward.problem) typed = undefined
}

// The press

/** What is still asked. Without the remote, nobody knows how far the press goes. */
const isAsking = $derived(outward.isLooking && !outward.isFull && outward.far !== 'commit' && !!look?.remote)
const sign = $derived(
  JSON.stringify([view, plan, look?.seen, outward.files.length, isBusy, isAsking, typed]),
)
$effect(() => {
  void sign
  untrack(() => steady.touch())
})
const hasWords = $derived(
  (!plan.includes('commit') || outward.message.trim() !== '') &&
    (!plan.includes('pull_request') || outward.title.trim() !== ''),
)
const canPress = $derived(
  steady.ready && !isBusy && !isAsking && plan.length > 0 && hasWords && typed === undefined,
)
async function press(event: MouseEvent) {
  if (!steady.allows(event) || !canPress) return
  chosen = 'changes'
  await outward.go()
  const last = outward.done.at(-1)?.kind
  if (!outward.stop && pull && last && last !== 'commit') return show('pull')
  await tick()
  if (isOver()) dialog?.close()
}
/** The press did all of it, and the dialog has nothing more to give. */
const isOver = () =>
  outward.done.length > 0 &&
  !outward.stop &&
  !outward.failed &&
  !outward.problem &&
  !outward.offered &&
  !kept &&
  !pull &&
  !merge &&
  plan.length === 0

const keepKey = crypto.randomUUID()
let kept = $state<string>()
async function keep(event: MouseEvent) {
  if (steady.allows(event)) kept = await outward.keepAsBranch(keepKey)
}

// Words

const verbs: Record<Kind, string> = { commit: 'commit', push: 'push', pull_request: 'open a pull request' }
const capital = (words: string) => words.charAt(0).toUpperCase() + words.slice(1)
const does = $derived.by(() => {
  const all = plan.map((kind) => verbs[kind])
  const last = all.pop()
  return last ? capital(all.length ? `${all.join(', ')} and ${last}` : last) : ''
})
const doing: Record<Kind, string> = {
  commit: 'Committing…',
  push: 'Pushing…',
  pull_request: 'Opening the pull request…',
}
const names: Record<Kind, string> = { commit: 'Commit', push: 'Push', pull_request: 'Pull request' }

const short = (commit: string | undefined) => commit?.slice(0, 7) ?? ''
/** What brings the branch of a private copy into the person's folder. Flab never merges. */
const merge = $derived.by(() => {
  const name = look?.bring ? look.branch : ''
  // A name that the shell reads as more than a name is quoted.
  if (!name || name.includes('`')) return
  return `git merge ${/^[\w./-]+$/.test(name) ? name : `'${name.replaceAll("'", `'\\''`)}'`}`
})
const address = $derived(visibly(look?.remote?.address ?? '').replace(/^https?:\/\//, '').replace(/\.git$/, ''))
/** Where a step goes. */
const goes = $derived<Record<Kind, string>>({
  commit: `to ${look?.new_branch ? 'the new branch ' : ''}${visibly(look?.branch ?? '')}`,
  push: `to ${visibly(look?.remote?.name ?? '')}, ${address}`,
  pull_request: `into ${visibly(look?.base ?? '')}`,
})
/** What is there already, so that nobody does it again. */
const isThere = $derived.by((): Record<Kind, string | undefined> => {
  if (!look) return { commit: undefined, push: undefined, pull_request: undefined }
  const { outgoing, files, new_branch: isNew } = look
  const last = outward.steps.findLast(({ kind, state }) => kind === 'commit' && state === 'done')
  const isPushed =
    outward.isFull && outward.files.length === 0 && !isNew && outgoing.count === 0 && look.remote !== undefined
  return {
    commit:
      !isWorking && files.length === 0 && !isNew && (outgoing.count > 0 || last)
        ? `all of it is on ${visibly(look.branch)}`
        : undefined,
    push: isPushed && !outward.ways[1]?.can ? `${visibly(look.remote?.name ?? '')} has all of it` : undefined,
    pull_request: look.pull_request?.state === 'open' ? `#${look.pull_request.number} is open` : undefined,
  }
})
const took = (kind: Kind) => {
  const step = outward.done.find((one) => one.kind === kind)
  if (!step) return
  return kind === 'commit' ? `${short(step.commit)} on ${visibly(step.branch)}` : goes[kind]
}

const first = $derived(plan[0])
const isIn = (kind: Kind) => plan.includes(kind)

const counted = (count: number, one: string, more = `${one}s`) => `${count} ${count === 1 ? one : more}`
const named = (path: string) =>
  exactly(path).replace(/[\n\t]/g, (found) => (found === '\n' ? '⟨000A⟩' : '⟨0009⟩'))
const marks: Record<GitFile['change'], string> = { added: 'new', changed: '', removed: 'removed' }
const along = $derived(
  new Set(look?.place === 'copy' ? (outward.from?.copy?.files ?? []).filter(({ yours }) => yours).map(({ path }) => path) : []),
)
/** What a file is, where it isn't simply one that the agent changed. */
const about = (file: GitFile) =>
  [
    marks[file.change],
    file.private && 'usually holds a secret',
    along.has(file.path) && 'taken along from your folder',
  ]
    .filter(Boolean)
    .join(', ')
/** The box for all files stands for those that don't usually hold a secret. Those are ticked one by one. */
const usual = $derived(look?.files.filter((file) => !file.private) ?? [])
const isAll = $derived(usual.length > 0 && usual.every((file) => outward.takes(file)))
const takeAll = (isTaken: boolean) => outward.take(isTaken ? usual : (look?.files ?? []), isTaken)
const copy = $derived(look?.place === 'copy' ? outward.from?.copy : undefined)

const trouble = $derived.by((): { words: string; said?: string | undefined } | undefined => {
  const { stop, failed } = outward
  if (stop) return stop
  return failed && !isBusy ? { words: howItEnded(failed), said: failed.said } : undefined
})
/** Git can't make a commit here, and the copy can still be kept. */
const canKeep = $derived(
  !isBusy &&
    copy !== undefined &&
    hasFiles &&
    (look?.identity === undefined || (outward.stop ?? outward.failed)?.kind === 'commit'),
)

/** What else the person may want to know of the press, each only when it's so. */
const notes = $derived.by(() => {
  if (!look) return []
  const { hooks, programs, remote, identity, signs } = look
  const lines: string[] = []
  const list = (all: string[]) => all.map((one) => `\`${visibly(one)}\``).join(', ')
  const name = (hook: GitStepHook) => hook.setting ?? hook.name
  if (isIn('commit') && identity)
    lines.push(`From ${visibly(identity)}${signs ? ', signed' : ''}.`)
  if (isIn('commit') && look.place === 'folder' && look.current !== look.branch)
    lines.push(`Your folder goes from \`${visibly(look.current ?? 'no branch')}\` to this branch.`)
  if (hooks.length > 0) {
    const own = hooks.filter((hook) => hook.of_the_work)
    lines.push(
      `Git runs ${list(hooks.map(name))}.${own.length ? ` The agent can have changed ${own.length === hooks.length ? 'it' : list(own.map(name))}.` : ''}`,
    )
  }
  if (programs?.length)
    lines.push(`Git follows what this repository sets in ${list(programs)}.`)
  if (remote?.pushes_elsewhere && isIn('push'))
    lines.push(
      `The settings of Git send the push to \`${visibly(remote.address)}\`. The pull request is for \`${visibly(remote.github ?? '')}\`.`,
    )
  if (remote?.is_empty && isIn('push'))
    lines.push(`${visibly(remote.name)} is empty, so this branch becomes its default.`)
  return lines
})
type GitStepHook = { name: string; setting?: string; of_the_work: boolean }

/** As high as its text, up to what the style allows. */
const grows = (text: () => string) => (field: HTMLTextAreaElement) => {
  void text()
  field.style.height = 'auto'
  field.style.height = `${field.scrollHeight + field.offsetHeight - field.clientHeight}px`
}
const result = $derived(
  outward.done
    .map((step: GitStep) =>
      step.kind === 'commit'
        ? `Committed ${short(step.commit)}.`
        : step.kind === 'push'
          ? 'Pushed.'
          : 'Opened the pull request.',
    )
    .join(' '),
)
const isReady = $derived(look !== undefined)
</script>

<dialog
  bind:this={dialog}
  {@attach (element) => {
    const back = modal(element)
    untrack(() => heading)?.focus()
    return back
  }}
  aria-labelledby="outward-heading"
  onclose={onClose}
>
  <header>
    <h2 id="outward-heading" class="panel-title" tabindex="-1" bind:this={heading}>
      {view === 'pull' ? `Pull request #${pull?.number}` : 'Commit and push'}
    </h2>
    {#if pull}
      <div class="views">
        <button aria-pressed={view === 'changes'} onclick={() => show('changes')}>Changes</button>
        <button
          aria-pressed={view === 'pull'}
          aria-label="Pull request #{pull.number}"
          onclick={() => show('pull')}>#{pull.number}</button
        >
      </div>
    {/if}
  </header>

  {#if view === 'pull' && pull}
    <PullRequest {outward} {pull} {isWorking} {steady} onClose={() => dialog?.close()} />
  {:else}
    <div class="body">
      <p class="words" role="status">{isBusy && running ? doing[running] : result}</p>
      {#if outward.problem}
        <div class="problem" role="alert">
          <p><Words text={sentence(visibly(outward.problem))} /></p>
          <button onclick={() => outward.lookAgain()}>Look again</button>
        </div>
      {/if}
      {#if trouble}
        <section class="problem" role="alert" aria-label="What went wrong">
          <p><Words text={sentence(visibly(trouble.words))} /></p>
          {#if trouble.said?.trim()}
            <!-- Others wrote it: only as text. -->
            <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
            <section class="said" tabindex="0" aria-label="The answer">{visibly(trouble.said.trim())}</section
            >
          {/if}
          {#if !outward.stop}<button onclick={() => outward.readFailed()}>Hide</button>{/if}
        </section>
      {/if}
      {#if canKeep}
        <div class="aside">
          <p class="small quiet">
            Nothing of the copy is lost: Flab can keep all of its files on a branch, without your
            name and without hooks.
          </p>
          <button aria-disabled={!steady.ready} onclick={keep}>Keep it as a branch</button>
        </div>
      {/if}
      {#if kept}<p role="status">It is on the branch <code>{visibly(kept)}</code> now.</p>{/if}
      {#if merge && !isBusy}<Told text={`To have it in your folder, run there \`${merge}\``} />{/if}

      {#if !isReady}
        {#if !outward.problem}<p class="quiet">Looking…</p>{/if}
      {:else if look}
        <fieldset class="steps" disabled={isBusy}>
          <legend class="words">How far</legend>
          {#each outward.ways as { kind, can, why } (kind)}
            {const was = $derived(took(kind) ?? (can ? undefined : isThere[kind]))}
            {#if kind !== 'pull_request' || look.remote}
              <label class={{ in: isIn(kind) && !isBusy, was, no: !can && !was, now: running === kind }}>
                <input
                  type="radio"
                  name="outward-far"
                  value={kind}
                  checked={outward.reach === kind}
                  disabled={!can}
                  onchange={() => {
                    outward.far = kind
                  }}
                />
                <span class="sign" aria-hidden="true">
                  {#if was}<Icon path="M5 12.5l4.5 4.5L19 7.5" size={13} />{/if}
                </span>
                <span class="what">
                  <b>{names[kind]}</b>
                  <span class="where">
                    {#if running === kind}
                      {doing[kind]}
                    {:else if was}
                      {was}
                    {:else if can}
                      {goes[kind]}
                    {:else if why}
                      <Words text={visibly(why)} />
                    {/if}
                  </span>
                </span>
              </label>
            {/if}
          {/each}
        </fieldset>

        {#if outward.offered && !look.remote?.github}
          <p>
            <a class="out" href={outward.offered} target="_blank" rel="noopener noreferrer">
              Open a pull request at {visibly(new URL(outward.offered).host)}
              <Icon path="M14 5h5v5M19 5l-8 8M17 14v5H5V7h5" size={14} />
            </a>
          </p>
        {/if}

        {#if hasFiles}
          <section class="files" aria-label="Files">
            <div class="line">
              <label class="all">
                <input
                  type="checkbox"
                  disabled={isBusy}
                  checked={isAll}
                  indeterminate={!isAll && outward.files.length > 0}
                  onchange={(event) => takeAll(event.currentTarget.checked)}
                />
                <b>
                  {outward.files.length === look.files.length
                    ? counted(look.files.length, 'file')
                    : `${outward.files.length} of ${counted(look.files.length, 'file')}`}
                </b>
              </label>
              {#if onChange}
                <button
                  class="quiet"
                  onclick={() => {
                    dialog?.close()
                    onChange()
                  }}>See the change</button
                >
              {/if}
            </div>
            <ul>
              {#each look.files as file (file.path)}
                <li>
                  <label>
                    <input
                      type="checkbox"
                      disabled={isBusy}
                      checked={outward.takes(file)}
                      onchange={(event) => outward.take([file], event.currentTarget.checked)}
                    />
                    <span>
                      <bdi>{named(file.path)}</bdi>
                      {#if about(file)}<span class="small quiet">{about(file)}</span>{/if}
                    </span>
                  </label>
                </li>
              {/each}
            </ul>
            {#if look.more_files > 0}
              <p class="small quiet">{counted(look.more_files, 'more file')} can’t be listed, and stay as they are.</p>
            {/if}
          </section>
          <label for="outward-message">Message</label>
          <textarea
            id="outward-message"
            rows="2"
            readonly={isBusy}
            value={outward.message}
            {@attach grows(() => outward.message)}
            oninput={(event) => outward.change({ message: event.currentTarget.value })}
          ></textarea>
          <label for="outward-branch">Branch</label>
          <input
            id="outward-branch"
            class="code"
            value={branch}
            readonly={isBusy}
            autocomplete="off"
            autocapitalize="off"
            spellcheck="false"
            oninput={(event) => {
              typed = event.currentTarget.value
            }}
            onchange={useBranch}
          />
        {/if}

        {#if outward.isFull && look.outgoing.count > 0 && isIn('push')}
          <section aria-label="Commits that go along">
            <p class="small quiet">{first === 'commit' ? 'Goes along, from before:' : 'Goes along:'}</p>
            <ul class="commits">
              {#each look.outgoing.commits as one (one.commit)}
                <li><code>{short(one.commit)}</code> {visibly(one.title)}</li>
              {/each}
              {#if look.outgoing.count > look.outgoing.commits.length}
                <li class="quiet">and {look.outgoing.count - look.outgoing.commits.length} more</li>
              {/if}
            </ul>
          </section>
        {/if}

        {#if asksFor}
          <label for="outward-title">Title of the pull request</label>
          <input
            id="outward-title"
            value={outward.title}
            readonly={isBusy}
            autocomplete="off"
            oninput={(event) => outward.change({ title: event.currentTarget.value })}
          />
          <label for="outward-body">Text</label>
          <textarea
            id="outward-body"
            rows="2"
            readonly={isBusy}
            value={outward.body}
            {@attach grows(() => outward.body)}
            aria-describedby={outward.draft.body === undefined && outward.body ? 'outward-wrote' : undefined}
            oninput={(event) => outward.change({ body: event.currentTarget.value })}
          ></textarea>
          {#if outward.draft.body === undefined && outward.body}
            <p id="outward-wrote" class="small quiet">This is the agent’s last answer. Others will read it.</p>
          {/if}
          <label class="box">
            <input
              type="checkbox"
              disabled={isBusy}
              checked={outward.draft.isDraft ?? false}
              onchange={(event) => outward.change({ isDraft: event.currentTarget.checked })}
            />
            As a draft
          </label>
        {/if}

        {#if plan.length > 0 && notes.length > 0}
          <ul class="notes small quiet">
            {#each notes as note (note)}<li><Words text={note} /></li>{/each}
          </ul>
        {/if}
        {#if hasFiles && copy?.ignored.length}
          <details class="small quiet">
            <summary>
              {counted(copy.ignored.length + copy.more_ignored, 'file')} that Git ignores stay in the copy
            </summary>
            <ul class="notes">
              {#each copy.ignored as path (path)}<li><bdi>{named(path)}</bdi></li>{/each}
              {#if copy.more_ignored > 0}<li>and {copy.more_ignored} more</li>{/if}
            </ul>
          </details>
        {/if}
        {#each look.place === 'copy' ? (outward.from?.elsewhere ?? []) : [] as other (other.folder)}
          <p class="attention">
            The agent also works in <code>{visibly(other.folder)}</code>. What is there doesn’t go
            along.
            {#if other.get}To get its commits: <code>{visibly(other.get)}</code>.{/if}
          </p>
        {/each}
      {/if}
    </div>

    <div class="foot">
      {#if onNext && !isBusy}
        <button
          class="other"
          onclick={() => {
            dialog?.close()
            onNext()
          }}>Next step…</button
        >
      {/if}
      {#if isBusy}<p class="small quiet other">It goes on if you close this.</p>{/if}
      <button class={{ main: plan.length === 0 && !isBusy && !isAsking }} onclick={() => dialog?.close()}>Close</button>
      {#if running}
        <button class="main" aria-disabled="true">{doing[running]}</button>
      {:else if isAsking}
        <button class="main" aria-disabled="true">Asking {visibly(look?.remote?.name ?? '')}…</button>
      {:else if does}
        <button class="main" aria-disabled={!canPress} onclick={press}>{does}</button>
      {/if}
    </div>
  {/if}
</dialog>

<style>
  dialog {
    width: min(560px, 100vw - 16px);
    max-height: calc(100dvh - 16px);
    padding: 0;
    overflow: hidden;
  }

  dialog[open] {
    display: flex;
    flex-direction: column;
  }

  header {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 6px 12px;
    padding: 14px 20px 6px;
  }

  h2 {
    margin: 0;
    outline: none;
  }

  .views {
    display: flex;
    gap: 2px;
    padding: 2px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-quiet);
  }

  .views button {
    min-height: 30px;
    padding: 0 10px;
    background: none;
    color: var(--flab-text-quiet);
    font-size: 13px;
  }

  .views button[aria-pressed='true'] {
    background: var(--flab-panel);
    color: var(--flab-text);
  }

  .body {
    display: grid;
    grid-auto-rows: max-content;
    flex: 1;
    align-content: start;
    gap: 8px;
    min-height: 0;
    padding: 6px 20px 16px;
    overflow-x: hidden;
    overflow-y: auto;
    overflow-wrap: anywhere;
  }

  .body > :global(*) {
    min-width: 0;
  }

  p,
  ul {
    margin: 0;
  }

  .steps {
    display: grid;
    min-width: 0;
    margin: 0 0 4px;
    padding: 4px 12px;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-item);
  }

  .steps label {
    position: relative;
    display: grid;
    grid-template-columns: 20px minmax(0, 1fr);
    gap: 10px;
    align-items: start;
    min-height: 44px;
    padding: 10px 0;
    cursor: pointer;
  }

  .steps label:has(:disabled) {
    cursor: default;
  }

  /* The way from one step to the next. */
  .steps label:not(:last-child)::after {
    position: absolute;
    top: 33px;
    bottom: -9px;
    left: 9px;
    width: 2px;
    background: var(--flab-line);
    content: '';
  }

  .steps input {
    position: absolute;
    width: 20px;
    height: 20px;
    margin: 12px 0;
    opacity: 0;
  }

  .sign {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    margin-top: 1px;
    border: 2px solid var(--flab-line);
    border-radius: 999px;
    background: var(--flab-panel);
  }

  .in .sign {
    border: 6px solid var(--flab-accent-fill);
  }

  .was .sign {
    border-color: var(--flab-good-fill);
    background: var(--flab-good-fill);
    color: var(--flab-good-text);
  }

  .now .sign {
    border-color: var(--flab-accent-fill);
    border-top-color: var(--flab-line);
    animation: turn 1s linear infinite;
  }

  @keyframes turn {
    to {
      transform: rotate(1turn);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .now .sign {
      animation: none;
    }
  }

  .steps input:focus-visible + .sign {
    outline: 2px solid var(--flab-selected-text);
    outline-offset: 2px;
  }

  .what {
    display: flex;
    flex-wrap: wrap;
    gap: 0 8px;
    line-height: 22px;
  }

  .what b {
    font-weight: 600;
  }

  .where {
    min-width: 0;
    color: var(--flab-text-quiet);
    font-size: 13.5px;
  }

  .no b {
    color: var(--flab-text-quiet);
    font-weight: 500;
  }

  .files {
    display: grid;
    gap: 2px;
  }

  .line {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .line button {
    min-height: 32px;
    padding: 0 8px;
    background: none;
    font-size: 13px;
  }

  .files ul {
    max-height: 26vh;
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }

  .files label,
  .box {
    display: flex;
    align-items: start;
    gap: 10px;
    min-height: 30px;
    padding: 4px 0;
  }

  .files input,
  .box input {
    flex: none;
    width: 16px;
    height: 16px;
    margin: 3px 2px;
    accent-color: var(--flab-accent-fill);
  }

  .files li span > span {
    margin-left: 6px;
  }

  label[for] {
    margin-top: 4px;
    font-weight: 600;
  }

  input:not([type]),
  textarea {
    width: 100%;
    min-width: 0;
    min-height: 40px;
    padding: 8px 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
  }

  input.code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  textarea {
    max-height: calc(8lh + 20px);
    overflow-y: auto;
    resize: none;
  }

  .commits {
    padding: 0;
    list-style: none;
    font-size: 13.5px;
  }

  .notes {
    display: grid;
    gap: 2px;
    padding: 0;
    list-style: none;
  }

  summary {
    min-height: 24px;
    cursor: pointer;
  }

  .out {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    min-height: 32px;
    color: var(--flab-selected-text);
  }

  .problem,
  .attention {
    display: grid;
    justify-items: start;
    gap: 6px;
    min-width: 0;
    padding: 8px 14px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .attention {
    display: block;
  }

  .problem > :global(*) {
    min-width: 0;
    max-width: 100%;
  }

  .aside {
    display: grid;
    justify-items: start;
    gap: 4px;
  }

  .said {
    width: 100%;
    max-height: 24vh;
    padding: 8px 10px;
    overflow: auto;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    color: var(--flab-text);
    font: var(--flab-type-size-code) / 1.5 var(--flab-type-code);
    overflow-wrap: anywhere;
    white-space: pre-wrap;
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

  .other {
    margin-right: auto;
  }

  button.other {
    padding: 0 8px;
    margin-left: -8px;
    background: none;
    color: var(--flab-text-quiet);
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  .main[aria-disabled='true'],
  .aside [aria-disabled='true'] {
    opacity: 0.6;
  }

  .words {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  @media (pointer: coarse), (width < 760px) {
    .files label,
    .box,
    .views button,
    .line button,
    .out,
    summary,
    input:not([type]),
    textarea {
      min-height: 44px;
    }

    summary {
      align-content: center;
    }

    .files label,
    .box {
      padding-block: 10px;
    }

    /* Under a thumb, and without a line that is half empty. */
    .foot > .main:last-child:not(:only-child) {
      flex: 1 1 auto;
    }
  }
</style>

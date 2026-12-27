<script lang="ts">
import type { ConnectionAgents, Ref } from '@forkline/flab-tool'
import { tick, untrack } from 'svelte'
import AskCommand from './AskCommand.svelte'
import { type CommandQuestion, type FlabApi, NoReply } from './api.ts'
import ConnectionForm from './ConnectionForm.svelte'
import type { Connections, Known, Mine, NewConnection, SetUp, Share } from './connections.ts'
import EditPlan from './EditPlan.svelte'
import { Editor } from './editor.svelte.ts'
import ProblemList from './ProblemList.svelte'
import ShareConnection from './ShareConnection.svelte'
import { visibly } from './visibly.ts'
import { type Watched, watched } from './watched.svelte.ts'

/** Where tickets come from: what there is, and the form for one. */
interface Props {
  api: FlabApi
  /** What the address says: nothing for the list, `new` or the name of a connection. */
  name: string
  /** The connector of a new one, or `set-up` or `share` of the one with this name. */
  from: string | undefined
  /** The name that a new one should have. */
  prefill?: string | undefined
  onSaid(words: string): void
  /** The connections that give agents, with those that are there. */
  agents: ConnectionAgents[]
  /** Opens the map of the agents of one. */
  onAgents(ref: Ref): void
}

const { api, name, from, prefill, onSaid, agents, onAgents }: Props = $props()
const connections = untrack(() => api.connections as Connections)

let all = $state.raw<SetUp>()
let problem = $state<string>()
let warnings = $state.raw<string[]>([])
const editor = new Editor<NewConnection>(async (name, wanted, agree) => {
  const saved = await connections.save(name, wanted, agree)
  return saved.result === 'kept' ? { result: 'done', commit: '' } : saved
})
const sharer = new Editor<Share>(async (name, share, agree) => {
  const saved = await connections.share(name, share, agree)
  if (saved.result === 'plan') warnings = saved.warnings
  return saved.result === 'kept' ? { result: 'done', commit: '' } : saved
})
/** The one with agents that was just allowed, to say where they are. */
let given = $state.raw<string>()
const found = $derived(agents.find(({ ref }) => ref.id === given))
/** Reading it has Flab ask the service. */
let asks = $state.raw<Watched<ConnectionAgents>>()
$effect(() => {
  const ref = found?.ref
  if (!ref) return
  const mine = untrack(() => watched(api, (reader) => reader.read(ref) as Promise<ConnectionAgents>))
  asks = mine
  return () => mine.close()
})
/** Only once Flab has asked it, and nothing went wrong. */
const isEmpty = $derived.by(() => {
  const now = asks?.value
  if (!now || now.ref.id !== given || now.at === undefined) return false
  return !now.asking && !now.problem && now.agents?.length === 0
})
/** What has to be allowed now. */
let asked = $state.raw<{ name: string; title: string; question: CommandQuestion }>()
/** A connection that only the person has, which they are about to remove. */
let going = $state.raw<Known>()
let list = $state<HTMLElement>()

function givesAgents(name: string) {
  const uses = all?.connections.find((one) => one.name === name)?.uses
  return !!all?.connectors.find((one) => one.name === uses)?.kinds.includes('flab/agent')
}

const read = () =>
  connections.all().then(
    (now) => {
      all = now
      problem = undefined
    },
    (error) => {
      problem = String(error)
    },
  )
void read()

const known = $derived(all?.connections.find((one) => one.name === name))
const isSetUp = $derived(from === 'set-up')
const connector = $derived(
  all?.connectors.find((one) => one.name === (name === 'new' ? from : known?.uses)),
)

const titleOf = (uses: string) => all?.connectors.find((one) => one.name === uses)?.title ?? uses
const settingsOf = (uses: string | undefined) =>
  all?.connectors.find((one) => one.name === uses)?.settings ?? []
const titles = (uses: string | undefined, names: string[]) =>
  names.map((name) => settingsOf(uses).find((one) => one.name === name)?.title ?? name).join(', ')

/** Keeps what was set, and then asks what has to be allowed. */
async function save(name: string, wanted: NewConnection) {
  const title = wanted.connection?.title ?? known?.title ?? name
  try {
    await connections.save(name, wanted)
  } catch (error) {
    // What the form says is lost with it, so only a lost reply is taken from it.
    if (!(error instanceof NoReply)) throw error
    onSaid(visibly(String(error)))
    await read()
    return
  }
  await read()
  api.looking?.soon()
  onSaid(`Saved the connection “${visibly(title)}”.`)
  location.hash = 'tools/connect'
  if (all?.connections.find((one) => one.name === name)?.asks) await allow(name, title)
}

async function share(name: string, title: string, share: Share) {
  const how = await sharer.do({
    tool: name,
    edit: share,
    title: `Save “${visibly(title)}” to the file?`,
    yes: 'Save it',
  })
  await read()
  if (how !== 'done') return
  api.looking?.soon()
  onSaid(`Saved “${visibly(title)}” to the file. Flab pushes nothing.`)
  location.hash = 'tools/connect'
}

async function remove({ name, title, base, in_file }: Known) {
  try {
    const wanted = { connection: null, base }
    if (in_file) {
      const about =
        'Flab removes its file from your Flab repository, and what is only here with it. Nothing changes in the tracker.'
      const how = await editor.do({
        tool: name,
        edit: wanted,
        title: `Remove the connection “${visibly(title)}”?`,
        yes: 'Remove it',
        about,
      })
      if (how !== 'done') return await read()
    } else await connections.save(name, wanted)
    onSaid(`Removed the connection “${visibly(title)}”.`)
  } catch (error) {
    const before = error instanceof NoReply ? '' : 'That didn’t work. '
    onSaid(`${before}${visibly(String(error))}`)
  }
  await read()
  api.looking?.soon()
}

/** A shared one goes with a plan. One that is only the person's can't be brought back. */
function askToRemove(one: Known) {
  if (one.in_file) void remove(one)
  else going = one
}

async function change({ name, title, base }: Known, what: Mine['do']) {
  try {
    await connections.mine(name, { do: what, base })
    const said = {
      off: `Not used on this computer: “${visibly(title)}”.`,
      on: `Used again: “${visibly(title)}”.`,
      keep: `“${visibly(title)}” is only yours now.`,
    }
    onSaid(said[what])
  } catch (error) {
    onSaid(`That didn’t work. ${visibly(String(error))}`)
  }
  await read()
  api.looking?.soon()
  // The button that was pressed is gone, so the one that takes it back gets the keyboard.
  await tick()
  const back = what === 'off' ? 'on' : 'off'
  list?.querySelector<HTMLElement>(`[data-on="${CSS.escape(name)}"][data-do="${back}"]`)?.focus()
  if (what !== 'off' && all?.connections.find((one) => one.name === name)?.asks) {
    const now = all.connections.find((one) => one.name === name)
    if (now && !now.allowed) await allow(name, now.title)
  }
}

async function allow(name: string, title: string) {
  try {
    const question = await connections.question(name)
    if (question) asked = { name, title, question }
    else await read()
  } catch (error) {
    onSaid(`That didn’t work. ${visibly(String(error))}`)
  }
}

/** The programs that its connector starts and that aren't on this computer. */
const missingOf = (uses: string | undefined) =>
  all?.connectors.find((one) => one.name === uses)?.programs.filter(({ path }) => path === null) ??
  []

async function answer(yes: 'yes' | 'no' | 'later') {
  const now = asked
  asked = undefined
  if (yes !== 'yes' || !now) return
  const done = await connections.allow(now.name, now.question)
  const what = givesAgents(now.name) ? 'agents' : 'tickets'
  if (done.result === 'done') {
    const [missing] = missingOf(all?.connections.find((one) => one.name === now.name)?.uses)
    onSaid(
      missing
        ? `Allowed “${visibly(now.title)}”. It can’t show ${what} yet: \`${visibly(missing.name)}\` isn’t on this computer. ${visibly(missing.install)}`
        : `Tools can show the ${what} of “${visibly(now.title)}” now.`,
    )
    if (what === 'agents') given = now.name
  } else onSaid(`That didn’t work. ${('reason' in done && done.reason) || 'Flab doesn’t answer.'}`)
  api.looking?.soon()
  await read()
}

async function stopIds(name: string) {
  const done = await connections.withdrawIds(name)
  if (done.result !== 'done') onSaid(`That didn’t work. ${('reason' in done && done.reason) || ''}`)
  api.looking?.soon()
  await read()
}

async function withdraw(name: string) {
  if (given === name) given = undefined
  await connections.withdraw(name)
  api.looking?.soon()
  await read()
}
</script>

{#if problem}
  <p class="note" role="alert">{visibly(problem)}</p>
{/if}
{#if all}
  {#if all.blocked}
    <p class="note" role="status">Flab can’t save a connection right now: {visibly(all.blocked)}</p>
  {/if}
  {#if name === ''}
    <p>
      A connection says what Flab gets from elsewhere: tickets from a tracker, or the agents that work
      on a service. Most connectors only read. One that can do more asks you first.
    </p>
    {#if found}
      <section class="given" aria-label="Where its agents are" role="status">
        <p>
          The agents of “{visibly(found.title)}” are on the map of agents.
          {#if isEmpty}None are there now. Stopped ones aren’t shown.{/if}
        </p>
        <button class="main" onclick={() => onAgents(found.ref)}>
          Agents on {visibly(found.title)}
        </button>
      </section>
    {/if}
    <ul class="there" bind:this={list}>
      {#each all.connections as one (one.name)}
        {const { name, title, uses, file, asks, allowed, problems, warnings = [] } = $derived(one)}
        {const lacks = $derived(one.lacks ?? [])}
        {const mine = $derived(one.other ? [] : Object.keys(one.mine?.settings ?? {}))}
        <li>
          <h3>{visibly(title)}</h3>
          <p class="quiet">
            {uses ? `${visibly(titleOf(uses))}, in ` : ''}<code>{visibly(file)}</code>
          </p>
          {#if one.shared && mine.length > 0}
            <p class="quiet">Only here: {visibly(titles(uses, mine))}. The rest is from the file.</p>
          {:else if !one.shared && !one.gone && all.has_file}
            <p class="quiet">Only here.</p>
          {/if}
          {#if problems.length > 0}
            <div class="note"><ProblemList {problems} /></div>
          {/if}
          {#each warnings as warning (warning)}
            <p class="note">{visibly(warning)}</p>
          {/each}
          {#if one.off}
            <p>You don’t use it on this computer.</p>
          {:else if one.gone}
            <p class="note">
              The shared file is gone. What you set is still here.
              {#if lacks.length > 0}Missing now: {visibly(titles(uses, lacks))}.{/if}
            </p>
          {:else if lacks.length > 0}
            <p class="note">It needs your own: {visibly(titles(uses, lacks))}.</p>
          {/if}
          {#if one.other}
            <p class="note">The file uses another connector than what you set, so that isn’t used.</p>
          {/if}
          {#if !one.off}
            {#each missingOf(uses) as program (program.name)}
              <p class="note">
                It needs <code>{visibly(program.name)}</code>, which isn’t on this computer.
                {visibly(program.install)}
              </p>
            {/each}
          {/if}
          {#if one.ids !== undefined}
            <p>
              It gets the ids of tasks that
              {one.ids === 'always'
                ? 'any conversation'
                : one.ids === 1
                  ? '1 conversation'
                  : `${one.ids} conversations`}
              started there.
              <button aria-label="Don’t send {visibly(title)} ids any more" onclick={() => stopIds(name)}>
                Don’t send them any more
              </button>
            </p>
          {/if}
          <div class="actions">
            {#if one.off}
              <button data-on={name} data-do="on" aria-label="Use {visibly(title)} here" onclick={() => change(one, 'on')}>Use it here</button>
            {:else if one.gone}
              <button class="main" aria-label="Keep {visibly(title)} as mine" onclick={() => change(one, 'keep')}>
                Keep it as mine
              </button>
            {:else if problems.length === 0 && lacks.length === 0}
              {#if allowed && asks === false}
                <!-- It only reads the servers that it names, so there is nothing to allow. -->
              {:else if allowed}
                <button aria-label="Don’t allow {visibly(title)} any more" onclick={() => withdraw(name)}>
                  Don’t allow it any more
                </button>
              {:else}
                <button class="main" aria-label="Allow {visibly(title)}" onclick={() => allow(name, title)}>
                  Look at it and allow it
                </button>
              {/if}
            {/if}
            {#if uses && !one.off && !one.gone}
              {#if lacks.length > 0}
                <a
                  class="button main"
                  href="#tools/connect/{encodeURIComponent(name)}/set-up"
                  aria-label="Set up {visibly(title)}">Set it up</a
                >
              {/if}
              <a class="button" href="#tools/connect/{encodeURIComponent(name)}" aria-label="Change {visibly(title)}">Change</a>
              {#if one.can_share && problems.length === 0}
                <a
                  class="button"
                  href="#tools/connect/{encodeURIComponent(name)}/share"
                  aria-label="Save {visibly(title)} to the file">Save to the file</a
                >
              {/if}
              {#if one.shared}
                <button data-on={name} data-do="off" aria-label="Not here: {visibly(title)}" onclick={() => change(one, 'off')}>Not here</button>
              {/if}
            {/if}
            <button aria-label="Remove {visibly(title)}" onclick={() => askToRemove(one)}>
              Remove
            </button>
          </div>
        </li>
      {/each}
    </ul>
    <h3>{all.connections.length > 0 ? 'Set up another one' : 'Set one up'}</h3>
    <div class="actions">
      {#each all.connectors as { name, title, problems } (name)}
        {#if problems.length === 0}
          <a class="button" href="#tools/connect/new/{encodeURIComponent(name)}">{visibly(title)}</a>
        {:else}
          <div class="note"><ProblemList {problems} /></div>
        {/if}
      {/each}
    </div>
    <p class="quiet">
      Your tracker isn’t here? A folder in <code>connectors</code> of your Flab repository can add it,
      with a few lines of TypeScript or a program that prints tickets.
    </p>
  {:else if connector && known && from === 'share'}
    {#key known.base}
      <ShareConnection
        {connector}
        connection={known}
        blocked={all.blocked}
        onShare={(what) => share(known.name, known.title, what)}
      />
    {/key}
  {:else if connector && (name === 'new' || known)}
    {#key `${name} ${from}`}
      <ConnectionForm
        {connector}
        names={all.connections.map(({ name }) => name)}
        connection={known}
        {isSetUp}
        wantedName={prefill}
        hasFile={all.has_file}
        onSave={save}
      />
    {/key}
  {:else if known}
    <p>The form can’t read this file. Correct it in your editor.</p>
    <p><code>{visibly(known.file)}</code></p>
    <div class="note"><ProblemList problems={known.problems} /></div>
  {:else if name !== 'new'}
    <p>There is no connection <code>{visibly(name)}</code> yet. Set it up with:</p>
    <div class="actions">
      {#each all.connectors.filter((one) => one.problems.length === 0) as one (one.name)}
        <a class="button" href="#tools/connect/new/{encodeURIComponent(one.name)}/{encodeURIComponent(name)}">
          {visibly(one.title)}
        </a>
      {/each}
    </div>
  {:else}
    <p>There is no such connector.</p>
  {/if}
{/if}

{#if editor.open}
  <EditPlan
    {...editor.open.wish}
    back="You can take it back with Git."
    plan={editor.open.plan}
    isNew={editor.open.isNew}
    onAgree={editor.agree}
    onClose={editor.close}
  />
{/if}
{#if sharer.open}
  <EditPlan
    {...sharer.open.wish}
    about={warnings.length > 0
      ? `Look twice. ${warnings.join(' ')}`
      : 'This is what goes into the file.'}
    back="You can take it back with Git."
    plan={sharer.open.plan}
    isNew={sharer.open.isNew}
    onAgree={sharer.agree}
    onClose={sharer.close}
  />
{/if}
{#if going}
  <dialog {@attach (element: HTMLDialogElement) => element.showModal()} aria-labelledby="going" closedby="any" onclose={() => (going = undefined)}>
    <h2 id="going" class="panel-title">Remove the connection “{visibly(going.title)}”?</h2>
    <p>It is only on this computer, so it can’t be brought back. Nothing changes in the tracker.</p>
    <div class="actions">
      <!-- svelte-ignore a11y_autofocus (pressing Enter by accident must not remove it) -->
      <button autofocus onclick={() => (going = undefined)}>Leave it as it is</button>
      <button
        class="main"
        onclick={() => {
          const one = going
          going = undefined
          if (one) void remove(one)
        }}>Remove it</button
      >
    </div>
  </dialog>
{/if}
{#if asked}
  <AskCommand
    title={asked.title}
    question={asked.question}
    values={{}}
    isConnection
    isAgents={givesAgents(asked.name)}
    {answer}
  />
{/if}

<style>
  h3 {
    margin: 0;
    font-size: inherit;
    overflow-wrap: anywhere;
  }

  p {
    max-width: 70ch;
    overflow-wrap: anywhere;
  }

  .given {
    display: grid;
    gap: 8px;
    justify-items: start;
  }

  .there,
  li {
    display: grid;
    gap: 12px;
    min-width: 0;
  }

  li {
    gap: 6px;
    padding: 14px var(--flab-space-panel);
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-panel);
    background: var(--flab-panel);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .button {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    padding: 0 19px;
    border-radius: var(--flab-shape-button);
    background: var(--flab-quiet);
    color: var(--flab-text);
    font-weight: 600;
    text-decoration: none;
  }

  .button:hover {
    box-shadow: inset 0 0 0 1px var(--flab-text-quiet);
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  dialog {
    max-width: min(560px, calc(100vw - 32px));
    padding: var(--flab-space-panel);
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-panel);
    background: var(--flab-panel);
    color: var(--flab-text);
  }

  .note {
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }
</style>

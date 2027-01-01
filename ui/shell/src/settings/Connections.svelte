<script lang="ts">
/** What Flab gets from elsewhere: the connections that are there, and the form for one. */
import type { ConnectionAgents, Ref } from '@forkline/flab-tool'
import { tick, untrack } from 'svelte'
import AskCommand from '../AskCommand.svelte'
import { type CommandQuestion, type FlabApi, NoReply } from '../api.ts'
import type {
  About,
  Connections,
  Connector,
  Known,
  Mine,
  NewConnection,
  SetUp,
  Share,
} from '../connections.ts'
import EditPlan from '../EditPlan.svelte'
import { Editor } from '../editor.svelte.ts'
import More from '../form/More.svelte'
import Row, { type Tone } from '../form/Row.svelte'
import Told from '../form/Told.svelte'
import Icon from '../Icon.svelte'
import ProblemList from '../ProblemList.svelte'
import { when } from '../shared.ts'
import { visibly } from '../visibly.ts'
import { type Watched, watched } from '../watched.svelte.ts'
import ConnectionForm from './ConnectionForm.svelte'
import ShareConnection from './ShareConnection.svelte'

interface Props {
  api: FlabApi
  /**
   * Nothing for the list. `new` with a connector and maybe a name, or the name of a connection and
   * maybe `set-up` or `share`.
   */
  path: string[]
  onSaid(words: string): void
  /** The connections that give agents, with those that are there. */
  agents: ConnectionAgents[]
  /** Opens the map of the agents of one. */
  onAgents(ref: Ref): void
  heading: HTMLElement | undefined
}

let { api, path, onSaid, agents, onAgents, heading = $bindable() }: Props = $props()
const connections = untrack(() => api.connections as Connections)
const LIST = '#settings/connections'
const to = (...path: string[]) => [LIST, ...path.map(encodeURIComponent)].join('/')

const name = $derived(path[0] ?? '')
const from = $derived(path[1])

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

const read = () =>
  connections.all().then(
    (now) => {
      all = now
      problem = undefined
      // Before any of them has answered, and once: a line that opened later would move the others.
      if (opened === undefined)
        opened = now.connections.find((one) => stateOf(one) !== undefined)?.name ?? null
    },
    (error) => {
      problem = String(error)
    },
  )
void read()
// Somebody can have changed a file while a form was open.
$effect(() => {
  if (!name && untrack(() => all)) void read()
})

// How each of them answers. Flab asks them while somebody looks at this list.
let abouts = $state.raw<About[]>([])
/** The last look didn’t work. */
let isUnanswered = $state(false)
const hasAllowed = $derived(!name && !!all?.connections.some((one) => one.allowed && !one.off))
$effect(() => {
  if (!hasAllowed || !api.looking) return
  return api.looking.start((look, problem) => {
    abouts = look?.connections ?? []
    isUnanswered = problem !== undefined
  })
})
const aboutOf = (one: Known) => abouts.find(({ name }) => name === one.name)
/**
 * Each text with a key that is its own, also when a connector says it twice, so that what has the
 * keyboard stays where it is when a text before it goes away.
 */
function keyed(texts: string[]) {
  const seen = new Map<string, number>()
  return texts.map((text) => {
    const before = seen.get(text) ?? 0
    seen.set(text, before + 1)
    return { text, key: `${before} ${text}` }
  })
}
/** Whether Flab asks it for tickets while this list is looked at. */
const isLookedAt = (one: Known) =>
  one.allowed &&
  !one.off &&
  one.problems.length === 0 &&
  !!api.looking &&
  !!connectorOf(one.uses)?.kinds.includes('flab/ticket')

const connectorOf = (uses: string | undefined): Connector | undefined =>
  all?.connectors.find((one) => one.name === uses)
/** What can be added, with what most people look for first. */
const offered = $derived(
  (all?.connectors ?? []).toSorted(
    (one, other) => Number(other.name === 'github') - Number(one.name === 'github'),
  ),
)
const known = $derived(all?.connections.find((one) => one.name === name))
const connector = $derived(connectorOf(name === 'new' ? from : known?.uses))
const givesAgents = (uses: string | undefined) =>
  !!connectorOf(uses)?.kinds.includes('flab/agent')
const titleOf = (uses: string) => connectorOf(uses)?.title ?? uses
const titles = (uses: string | undefined, names: string[]) =>
  names
    .map((name) => connectorOf(uses)?.settings.find((one) => one.name === name)?.title ?? name)
    .join(', ')
/** The programs that its connector starts and that aren't on this computer. */
const missingOf = (uses: string | undefined) =>
  connectorOf(uses)?.programs.filter(({ path }) => path === null) ?? []

function whatIt(gives: Connector) {
  if (!gives.folder && ['github', 'forgejo'].includes(gives.name)) return 'Issues and pull requests'
  return gives.kinds.includes('flab/agent') ? 'Agents that work there' : 'Tickets'
}

const waits = (one: Known) => !one.allowed && one.asks !== false

/** The one thing that a person has to do about it, if there is one. */
function stateOf(one: Known): [string, Tone] | undefined {
  if (one.off) return
  if (one.problems.length > 0) return ['Has a problem', 'bad']
  if (one.gone) return ['Its file is gone', 'attention']
  if (one.lacks?.length) return ['Needs a value', 'attention']
  if (missingOf(one.uses).length > 0) return ['Program missing', 'attention']
  if (waits(one)) return ['Waits for your yes', 'attention']
  if (aboutOf(one)?.state === 'failed' || aboutOf(one)?.state === 'broken')
    return ['Doesn’t answer', 'bad']
  if (one.warnings?.length) return ['Has a warning', 'attention']
}

/** What comes later has its place from the start too, or the title beside it wraps when it comes. */
function nowOf(one: Known) {
  if (one.off) return 'Off'
  if (stateOf(one) || !isLookedAt(one)) return
  const about = aboutOf(one)
  if (about && (about.at || about.state !== 'asking')) return `${about.count + about.more} found`
  return isUnanswered ? 'Not known' : 'Asking…'
}
/** Shared with everybody who has the repository, or only on this computer. */
const whose = (one: Known) =>
  [one.uses && visibly(titleOf(one.uses)), one.shared || one.in_file ? 'Shared' : 'Only here']
    .filter(Boolean)
    .join(' · ')

/** The first that needs something as the list comes, and then what the person opened or closed. */
let opened = $state<string | null>()

/** The person installs a program elsewhere, and what is here is looked at anew. */
let looking = $state(false)
async function lookAgain() {
  if (looking) return
  looking = true
  api.looking?.again()
  await read()
  looking = false
}
/** The form of a new one, although a program is missing. */
let anyway = $state(false)

/** Keeps what was set, and then asks what has to be allowed. */
async function save(name: string, wanted: NewConnection) {
  const title = wanted.connection?.title ?? known?.title ?? name
  const wasAllowed = all?.connections.some((one) => one.name === name && one.allowed)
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
  opened = name
  location.hash = LIST
  const now = all?.connections.find((one) => one.name === name)
  onSaid(`Saved the connection “${visibly(title)}”.`)
  if (now?.allowed && !wasAllowed && givesAgents(now.uses)) given = name
  // Saving it was the yes to what the form showed. Flab only asks if that wasn't all of it.
  if (now?.asks && !now.allowed && missingOf(now.uses).length === 0) await allow(name, title)
}

async function share(name: string, title: string, share: Share) {
  const how = await sharer.do({
    tool: name,
    edit: share,
    title: `Share “${visibly(title)}” with your team?`,
    yes: 'Share it',
  })
  await read()
  if (how !== 'done') return
  api.looking?.soon()
  onSaid(`“${visibly(title)}” is in your Flab repository now. Flab pushes nothing.`)
  opened = name
  location.hash = LIST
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
  opened = name
  await read()
  api.looking?.soon()
  // The button that was pressed is gone, so its line gets the keyboard.
  await tick()
  list?.querySelector<HTMLElement>(`#${CSS.escape(`row-connection-${name}`)} > .line`)?.focus()
  const now = all?.connections.find((one) => one.name === name)
  if (what !== 'off' && now?.asks && !now.allowed) await allow(name, now.title)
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

async function answer(yes: 'yes' | 'no' | 'later') {
  const now = asked
  asked = undefined
  if (yes !== 'yes' || !now) return
  const done = await connections.allow(now.name, now.question)
  const uses = all?.connections.find((one) => one.name === now.name)?.uses
  const isAgents = givesAgents(uses)
  if (done.result === 'done') {
    const [missing] = missingOf(uses)
    const what = isAgents ? 'agents' : 'tickets'
    onSaid(
      missing
        ? `Allowed “${visibly(now.title)}”. It can’t show ${what} yet: \`${visibly(missing.name)}\` isn’t on this computer.`
        : `Tools can show the ${what} of “${visibly(now.title)}” now.`,
    )
    if (isAgents) given = now.name
  } else onSaid(`That didn’t work. ${('reason' in done && done.reason) || 'Flab doesn’t answer.'}`)
  opened = now.name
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

const title = $derived.by(() => {
  if (!name) return 'Connections'
  if (name === 'new') return connector ? `Add ${visibly(connector.title)}` : 'Add a connection'
  const its = visibly(known?.title ?? name)
  if (from === 'share') return `Share ${its} with your team`
  return known && from !== 'set-up' ? `Change ${its}` : `Set up ${its}`
})
</script>

{#snippet missing(connector: Connector | undefined)}
  {#each connector?.programs.filter(({ path }) => path === null) ?? [] as program (program.name)}
    <p>{visibly(connector?.title ?? '')} needs <code>{visibly(program.name)}</code>, which isn’t on this computer.</p>
    <Told text={program.install} />
  {/each}
{/snippet}

{#snippet checkAgain(isMain: boolean)}
  <button class={[isMain && 'main']} aria-disabled={looking} onclick={() => void lookAgain()}>
    {looking ? 'Looking…' : 'Check again'}
  </button>
{/snippet}

{#if name}
  <nav aria-label="Back"><a class="back" href={LIST}><Icon path="M15 6l-6 6 6 6" /> Connections</a></nav>
{/if}
<h2 bind:this={heading} class="part" tabindex="-1">{title}</h2>
{#if problem}<p class="note" role="alert">{visibly(problem)}</p>{/if}
{#if all}
  {#if all.blocked}
    <p class="note" role="status">Flab can’t save a connection right now: {visibly(all.blocked)}</p>
  {/if}
  {#if name === ''}
    {#if found}
      <section class="card" aria-label="Where its agents are" role="status">
        <p>
          The agents of “{visibly(found.title)}” are on the map of agents.
          {#if isEmpty}None are there now.{/if}
        </p>
        <div class="buttons">
          <button class="main" onclick={() => onAgents(found.ref)}>Agents on {visibly(found.title)}</button>
        </div>
      </section>
    {/if}
    {#if all.connections.length > 0}
      <ul class="card rows" aria-label="Connections" bind:this={list}>
        {#each all.connections as one (one.name)}
          {const { name, title, uses, file, allowed, problems, warnings = [] } = $derived(one)}
          {const state = $derived(stateOf(one))}
          {const about = $derived(aboutOf(one))}
          {const lacks = $derived(one.lacks ?? [])}
          {const mine = $derived(one.other ? [] : Object.keys(one.mine?.settings ?? {}))}
          {const absent = $derived(missingOf(uses))}
          {const canChange = $derived(!!uses && !one.off && !one.gone)}
          <Row
            key="connection-{name}"
            {title}
            about={whose(one)}
            value={nowOf(one)}
            state={state?.[0]}
            tone={state?.[1]}
            open={opened === name}
            onToggle={() => (opened = opened === name ? null : name)}
          >
            {#if problems.length > 0}<div class="note"><ProblemList {problems} /></div>{/if}
            {#if one.off}
              <p>You don’t use it on this computer.</p>
            {:else if one.gone}
              <p>The shared file is gone. What you set is still here.</p>
            {:else if lacks.length > 0}
              <p>It needs your own: {visibly(titles(uses, lacks))}.</p>
            {:else if absent.length > 0}
              {@render missing(connectorOf(uses))}
            {:else if waits(one) && problems.length === 0}
              <p>You see what it may do before it starts.</p>
            {:else if about?.problem}
              <div class="note">
                <p>{visibly(about.problem)}</p>
                {#if about.todo}<Told text={about.todo} />{/if}
              </div>
            {:else if isLookedAt(one)}
              <!-- Its place is there from the start: what comes later would move the buttons. -->
              <p>
                {#if about?.at}
                  {about.count + about.more} found {when(about.at)}.
                {:else}
                  {isUnanswered ? 'Flab can’t ask it right now.' : 'Asking…'}
                {/if}
              </p>
            {/if}
            {#if one.other}
              <p class="note">The shared file uses another connector than what you set, so that isn’t used.</p>
            {/if}
            {#each keyed(absent.length > 0 ? [] : warnings) as warning (warning.key)}
              <p class="note">{visibly(warning.text)}</p>
            {/each}
            {#each keyed(about?.notes ?? []) as note (note.key)}<div class="note"><Told text={note.text} /></div>{/each}
            {#if one.ids !== undefined}
              <div class="note">
                <p>
                  It gets the ids of tasks that
                  {one.ids === 'always' ? 'any conversation' : one.ids === 1 ? '1 conversation' : `${one.ids} conversations`}
                  started there.
                </p>
                <button aria-label="Don’t send {visibly(title)} ids any more" onclick={() => stopIds(name)}>
                  Don’t send them any more
                </button>
              </div>
            {/if}
            <div class="buttons">
              {#if one.off}
                <button class="main" aria-label="Use {visibly(title)} here" onclick={() => change(one, 'on')}>Use it here</button>
              {:else if one.gone}
                <button class="main" aria-label="Keep {visibly(title)} as mine" onclick={() => change(one, 'keep')}>
                  Keep it as mine
                </button>
              {:else if problems.length > 0}
                <!-- What is wrong is in its file. -->
              {:else if lacks.length > 0}
                <a class="button main" href={to(name, 'set-up')} aria-label="Set up {visibly(title)}">Set it up</a>
              {:else if absent.length > 0 || about?.problem}
                {@render checkAgain(true)}
              {:else if waits(one)}
                <button class="main" aria-label="Allow {visibly(title)}…" onclick={() => allow(name, title)}>Allow…</button>
              {/if}
              {#if canChange}
                <a class="button" href={to(name)} aria-label="Change {visibly(title)}">Change</a>
              {/if}
              {#if !uses || one.gone}
                <button aria-label="Remove {visibly(title)}" onclick={() => askToRemove(one)}>Remove</button>
              {/if}
            </div>
            <More label="More">
              {#if uses && !one.gone}
                <div class="buttons">
                  {#if canChange && one.can_share && problems.length === 0}
                    <a class="button" href={to(name, 'share')} aria-label="Share with your team: {visibly(title)}">
                      Share with your team
                    </a>
                  {/if}
                  {#if canChange && one.shared}
                    <button aria-label="Not here: {visibly(title)}" onclick={() => change(one, 'off')}>Not here</button>
                  {/if}
                  {#if canChange && allowed && one.asks !== false}
                    <button aria-label="Don’t allow {visibly(title)} any more" onclick={() => withdraw(name)}>
                      Don’t allow it any more
                    </button>
                  {/if}
                  <button aria-label="Remove {visibly(title)}" onclick={() => askToRemove(one)}>Remove</button>
                </div>
              {/if}
              <dl class="facts small">
                <dt>File</dt>
                <dd><code>{visibly(file)}</code></dd>
                {#if one.shared && mine.length > 0}<dt>Only here</dt><dd>{visibly(titles(uses, mine))}</dd>{/if}
              </dl>
            </More>
          </Row>
        {/each}
      </ul>
    {/if}
    <section class="group" aria-labelledby="add-connection">
      <h3 id="add-connection">
        {all.connections.length > 0 ? 'Add another' : 'See your issues, pull requests and agents in Flab'}
      </h3>
      <ul class="tiles">
        {#each offered as one (one.name)}
          <li>
            {#if one.problems.length === 0}
              <a class="tile" href={to('new', one.name)}>
                <b>{visibly(one.title)}</b>
                <span class="small quiet">{whatIt(one)}</span>
              </a>
            {:else}
              <div class="note"><ProblemList problems={one.problems} /></div>
            {/if}
          </li>
        {/each}
      </ul>
      <More label="Another service">
        <p>
          A connector of your own is a folder in <code>connectors</code> of your Flab repository, with
          a few lines of TypeScript or a program that prints tickets.
        </p>
      </More>
    </section>
  {:else if connector && known && from === 'share'}
    {#key known.base}
      <ShareConnection
        {connector}
        connection={known}
        blocked={all.blocked}
        onShare={(what) => share(known.name, known.title, what)}
      />
    {/key}
  {:else if connector && !known && missingOf(connector.name).length > 0 && !anyway}
    <!-- Without the program nothing that is written in the form helps, so this comes first. -->
    <div class="card">
      {@render missing(connector)}
      <div class="buttons">
        {@render checkAgain(true)}
        <button onclick={() => (anyway = true)}>Go on without it</button>
      </div>
    </div>
  {:else if connector && (name === 'new' || known)}
    {#key path.join('/')}
      <ConnectionForm
        {connector}
        names={all.connections.map(({ name }) => name)}
        connection={known}
        isSetUp={from === 'set-up'}
        wantedName={name === 'new' ? path[2] : undefined}
        onLook={connections.wouldAllow}
        onSave={save}
      />
    {/key}
  {:else if known}
    <div class="note">
      <p>Correct the file in your editor: <code>{visibly(known.file)}</code></p>
      <ProblemList problems={known.problems} />
    </div>
  {:else if name !== 'new'}
    <p>There is no connection <code>{visibly(name)}</code> yet. Where is it from?</p>
    <ul class="tiles">
      {#each offered.filter((one) => one.problems.length === 0) as one (one.name)}
        <li>
          <a class="tile" href={to('new', one.name, name)}>
            <b>{visibly(one.title)}</b>
            <span class="small quiet">{whatIt(one)}</span>
          </a>
        </li>
      {/each}
    </ul>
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
    <div class="buttons">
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
  {const { name } = $derived(asked)}
  <AskCommand
    title={asked.title}
    question={asked.question}
    values={{}}
    isConnection
    isAgents={givesAgents(all?.connections.find((one) => one.name === name)?.uses)}
    {answer}
  />
{/if}

<style>
  /* As wide as “1234 found”, so that the title beside it wraps the same before and after. */
  ul :global(.value) {
    min-width: 11ch;
  }

  .back {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    min-height: 44px;
    margin: 0 0 -12px -6px;
    font-weight: 600;
    text-decoration: none;
  }

  .part {
    /* Only as wide as its words, for the line around it when it has the keyboard. */
    justify-self: start;
    display: flex;
    align-items: center;
    min-height: 44px;
    font: 600 22px / 1.2 var(--flab-type-title);
  }

  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
    gap: 10px;
  }

  .tile {
    display: grid;
    align-content: center;
    gap: 2px;
    height: 100%;
    min-height: 64px;
    padding: 10px 16px;
    border: var(--flab-shape-border) solid var(--flab-line);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    text-decoration: none;
  }

  /* Its name is the link, and what it gives is not. */
  .tile b {
    font-weight: 600;
  }

  .tile:hover {
    border-color: var(--flab-text-quiet);
    background: var(--flab-quiet);
  }

  dialog {
    width: min(560px, calc(100vw - 32px));
    padding: 20px;
  }

  dialog p {
    margin: 12px 0 16px;
  }
</style>

<script lang="ts">
/** The programs that talk to a model: which are here, which one is used for what, and when they end. */
import { onDestroy, untrack } from 'svelte'
import type { FlabApi } from '../api.ts'
import ModelField from '../form/ModelField.svelte'
import More from '../form/More.svelte'
import { ModelsOf } from '../form/models.svelte.ts'
import Row, { type Tone } from '../form/Row.svelte'
import Told from '../form/Told.svelte'
import Words from '../form/Words.svelte'
import type { ReadyEngine } from '../ready.ts'
import type { Page } from '../setup/page.svelte.ts'
import { engineTitle, installed } from '../setup/todos.ts'
import { Checks } from '../talk/checks.svelte.ts'
import { signInOf, versionOf } from '../talk/says.ts'
import { visibly } from '../visibly.ts'
import Saved from './Saved.svelte'
import Setting from './Setting.svelte'
import type { Values } from './values.svelte.ts'

const { api, page, values }: { api: FlabApi; page: Page; values: Values } = $props()

const now = $derived(page.now)
const models = untrack(() => new ModelsOf(page.ready))
// Read again with the rest, because a check of an engine can bring its models.
$effect(() => {
  void now
  untrack(() => models.read())
})
const said = $derived(now.settings.values)
/** The version and the sign-in, of those that Flab can ask. */
const checks = untrack(() => new Checks(api.talks))
onDestroy(() => checks.close())
const names = $derived(installed(now).map(({ name }) => name).join(' '))

function ask() {
  for (const name of names.split(' ').filter(Boolean)) void checks.ask(name)
}
$effect(() => {
  if (names) untrack(ask)
})

/** After a press that started it: only then does Flab ask some engines whether somebody is signed in. */
function askAgain(name: string) {
  const { tried } = now.engines.find((one) => one.name === name) ?? {}
  void (tried?.ok ? checks.follow(name) : checks.ask(name, true))
}
async function check(name: string) {
  if (page.tries.going.has(name)) return
  await page.check(name)
  askAgain(name)
}

/** One that nobody uses doesn't need anything, also if it isn't here. */
const isUsed = ({ name }: ReadyEngine) =>
  (['conversation.engine', 'tool_maker.engine'] as const).some(
    (setting) => String(said[setting].value) === name,
  )

function stateOf(engine: ReadyEngine): [string | undefined, Tone] {
  if (engine.missing) return isUsed(engine) ? ['Not installed', 'attention'] : [undefined, 'quiet']
  if (checks.all[engine.name]?.signed_in === false) return ['Not signed in', 'attention']
  if (engine.tried) return engine.tried.ok ? [undefined, 'quiet'] : ['Didn’t answer', 'bad']
  // Whether one works that nobody uses needn't be known.
  return isUsed(engine) ? ['Not checked yet', 'attention'] : [undefined, 'quiet']
}

/** The model that the person chose for it, as the engine calls it to people. */
function modelOf({ name }: ReadyEngine) {
  const value = said[`models.${name}`]?.value
  if (!value) return
  return models.of(name).list?.models.find((one) => one.value === value)?.name ?? String(value)
}

function nowOf(engine: ReadyEngine) {
  if (engine.missing) return isUsed(engine) ? undefined : 'Not installed'
  const model = modelOf(engine)
  if (model || stateOf(engine)[0]) return model
  return engine.tried ? 'Works' : 'Not checked'
}

/** A model that an older version wrote for making tools. The usual one of its engine wins. */
const older = $derived.by(() => {
  const { value, set } = said['tool_maker.model']
  const maker = String(said['tool_maker.engine'].value)
  return set && value && !said[`models.${maker}`]?.set ? String(value) : undefined
})

const at = (time: string) =>
  new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' }).format(Date.parse(time))

/** The engines that can be chosen, and the one that is. */
function choices(name: 'conversation.engine' | 'tool_maker.engine') {
  const chosen = String(said[name].value)
  const all = installed(now).map((one) => one.name)
  return all.includes(chosen) ? all : [...all, chosen]
}

const listing = $derived(values.saving('task_lists'))
/** The box says what the file says, also when the change didn’t get there. */
async function list(box: HTMLInputElement) {
  await values.save('task_lists', box.checked)
  box.checked = said.task_lists.value === true
}

const MINUTES = [5, 10, 30, 60, 240]
const minutes = $derived(said.idle_minutes.value as number | null)
/** Another number can be written into the file, and is then one of them. */
const times = $derived(
  [...new Set([...MINUTES, ...(minutes === null ? [] : [minutes])])].sort((a, b) => a - b),
)
const long = (minutes: number) => {
  if (minutes < 60 || minutes % 60) return `${minutes} ${minutes === 1 ? 'minute' : 'minutes'}`
  return minutes === 60 ? '1 hour' : `${minutes / 60} hours`
}
let looking = $state(false)

async function lookAgain() {
  if (looking) return
  looking = true
  await page.lookAgain()
  ask()
  looking = false
}
</script>

<!-- Somebody may have signed in meanwhile, in a terminal. Asking starts no server of an engine. -->
<svelte:window onfocus={ask} />

{#snippet engine(name: 'conversation.engine' | 'tool_maker.engine', title: string)}
  {const saving = $derived(values.saving(name))}
  <Setting id={name} {title} {saving}>
    {#snippet children(describes)}
      <select
        id={name}
        aria-describedby={describes}
        value={String(said[name].value)}
        onchange={(event) => values.save(name, event.currentTarget.value)}
      >
        {#each choices(name) as one (one)}
          <option value={one}>{visibly(engineTitle(now, one))}</option>
        {/each}
      </select>
    {/snippet}
  </Setting>
{/snippet}

<ul class="card rows" aria-label="Engines">
  {#each now.engines as engine (engine.name)}
    {const { title } = $derived(engine)}
    {const [state, tone] = $derived(stateOf(engine))}
    {const key = $derived(`engine-${engine.name}`)}
    {const why = $derived(page.tries.why(engine.name))}
    <Row {key} {title} value={nowOf(engine)} {state} {tone} open={page.open === key} onToggle={() => page.toggle(key)}>
      {#if why}
        <div class="note" role="alert"><p><Words text={why} /></p></div>
      {/if}
      {#if engine.missing}
        <Told text={engine.install ?? `Flab can’t find ${engine.missing}.`} />
        <div class="buttons">
          <button class="main" aria-disabled={looking} onclick={() => void lookAgain()}>
            {looking ? 'Looking…' : 'Check again'}
          </button>
        </div>
      {:else}
        {#if engine.tried && !engine.tried.ok}
          <div class="note" role="status">
            <p><Words text={engine.tried.said ?? 'It didn’t answer.'} /></p>
            {#if engine.tried.details}
              <More label="What it said"><pre>{visibly(engine.tried.details)}</pre></More>
            {/if}
          </div>
        {:else if engine.tried}
          <p>
            It answered on {at(engine.tried.at)}{engine.tried.model ? `, with ${visibly(engine.tried.model)}` : ''}.
          </p>
        {/if}
        {const says = $derived(checks.of(engine.name))}
        {#if says}
          <dl class="facts">
            <dt>Version</dt>
            <dd>
              {#if says === 'asking'}Flab asks for it…{:else if says === 'cannot'}It isn’t known: Flab can’t ask
                this engine.{:else if says === 'unheard'}It isn’t known: Flab couldn’t ask just now.{:else}{versionOf(says)}{/if}
            </dd>
            <dt>Sign-in</dt>
            <dd>
              {#if says === 'asking'}Flab asks for it…{:else if says === 'cannot' || says === 'unheard'}Whether somebody is
                signed in isn’t known.{:else}
                {signInOf(says)}
                {#if says.signed_in === false}
                  Run <code>{visibly(says.sign_in_with)}</code> in a terminal, and sign in there.
                {/if}
              {/if}
            </dd>
          </dl>
        {/if}
        <div class="buttons">
          <button
            class={[!engine.tried && isUsed(engine) && 'main']}
            aria-label="Check that {title} answers"
            aria-disabled={page.tries.going.has(engine.name)}
            onclick={() => void check(engine.name)}
          >
            {page.tries.elsewhere.has(engine.name) ? 'Being tried…' : page.tries.going.has(engine.name) ? 'Starting it…' : engine.tried ? 'Check again' : 'Check that it answers'}
          </button>
        </div>
        {const name = $derived(`models.${engine.name}` as const)}
        {const usual = $derived(said[name])}
        {#if usual}
          {const saving = $derived(values.saving(name))}
          <div class="setting">
            <ModelField
              id={name}
              label="Usual model"
              engine={title}
              known={models.of(engine.name)}
              value={String(usual.value ?? '')}
              help={usual.set || usual.value === null ? undefined : 'From an older setting for conversations.'}
              error={saving.problem}
              // To ask is also to check the engine, which its line says.
              onAsk={() => void models.ask(engine.name).then(page.lookAgain).then(() => askAgain(engine.name))}
              onChange={(value) => void (value ? values.save(name, value) : values.ownModel(engine.name))}
            />
            <Saved {saving} title="the usual model of {title}" />
          </div>
        {/if}
        <More>
          <dl class="facts small">
            <dt>It may</dt>
            <dd>
              {engine.may}
              {#if engine.asks_link}
                <a href={engine.asks_link} target="_blank" rel="noopener noreferrer">Change what it asks first</a>
              {/if}
            </dd>
            <dt>Command</dt>
            <dd><code>{visibly(engine.command.join(' '))}</code>{engine.in_file ? ', from settings.json' : ''}</dd>
            {#if engine.path}<dt>Program</dt><dd><code>{visibly(engine.path)}</code></dd>{/if}
            {#if engine.tried?.ok}
              <dt>Check</dt>
              <dd>{engine.tried.deleted ? 'Its session is deleted again.' : 'It keeps the empty session of the check.'} No model was asked.</dd>
            {/if}
          </dl>
        </More>
      {/if}
    </Row>
  {/each}
</ul>
<div class="card">
  {@render engine('conversation.engine', 'New conversations use')}
  <div class="group">
    {@render engine('tool_maker.engine', 'Tools are made with')}
    {#if older}
      <p class="small quiet">
        With the model “{visibly(older)}”, from an older setting.
        <button onclick={() => void values.save('tool_maker.model', undefined)}>Use its usual model</button>
      </p>
    {/if}
  </div>
  <Setting
    id="idle_minutes"
    title="Stop an unused engine after"
    help="It starts again when you write."
    saving={values.saving('idle_minutes')}
  >
    {#snippet children(describes)}
      <select
        id="idle_minutes"
        aria-describedby={describes}
        value={minutes === null ? 'never' : String(minutes)}
        onchange={(event) => {
          const { value } = event.currentTarget
          void values.save('idle_minutes', value === 'never' ? null : Number(value))
        }}
      >
        {#each times as one (one)}<option value={String(one)}>{long(one)}</option>{/each}
        <option value="never">Never</option>
      </select>
    {/snippet}
  </Setting>
  <div class="setting" id="setting-task_lists">
    <label class="choice">
      <input
        id="task_lists"
        type="checkbox"
        checked={said.task_lists.value === true}
        disabled={listing.busy}
        aria-describedby="task_lists-help"
        onchange={(event) => void list(event.currentTarget)}
      >
      Agents keep a list of tasks
    </label>
    <p id="task_lists-help" class="help small quiet">
      Flab switches it on for your conversations, also where a settings file of OpenCode says no.
      Counts from the next start of an engine.
    </p>
    <Saved saving={listing} title="the list of tasks" />
    {#if listing.problem}<p class="note" role="alert">{visibly(listing.problem)}</p>{/if}
  </div>
</div>

<script lang="ts">
/** The values of `settings.json` that a person may want to change. Each is written in one step. */
import type { ReadyState, SettingChange, SettingData, SettingName } from '../ready.ts'
import { type ReadyNow, takingBack } from '../setup/now.svelte.ts'
import { engineTitle, installed } from '../setup/todos.ts'
import { visibly } from '../visibly.ts'
import Setting from './Setting.svelte'
import { Saving } from './saving.svelte.ts'
import TextValue from './TextValue.svelte'

const { ready, now }: { ready: ReadyNow; now: ReadyState } = $props()

const names = [
  'conversation.engine',
  'conversation.model',
  'tool_maker.engine',
  'tool_maker.model',
  'idle_minutes',
  'daily_file',
] as const satisfies SettingName[]
const saving = Object.fromEntries(names.map((name) => [name, new Saving()])) as Record<
  SettingName,
  Saving
>
const values = $derived(now.settings.values)

/** What else a change did, with the model or the engine that goes with it. */
function besides({ name, old, also }: SettingChange): string | undefined {
  if (!also) return
  if (name.endsWith('.engine'))
    return `The model “${String(also.old.value)}” is cleared: it was written for ${engineTitle(String(old.value))}.`
  return `${engineTitle(String(also.new.value))} is written as its engine, which the model is written for.`
}

/** Writes one value, or takes it out of the file, and reads all of it again. */
function save(name: SettingName, value: SettingData | undefined) {
  return saving[name].save(async () => {
    const change = await ready.ready.set(
      value === undefined ? { name, usual: true } : { name, value },
    )
    saving[name].note = besides(change)
    await ready.read()
    return async () => {
      // Only if it still is what was saved here. Either way, what is there now is shown.
      try {
        await ready.ready.set(takingBack(change))
      } finally {
        await ready.read()
      }
    }
  })
}

const isSet = (name: SettingName) => values[name].set
const text = (data: SettingData) =>
  data === null ? '' : typeof data === 'object' ? data.path : String(data)

/** The engines that can be chosen, and the one that is. */
const engines = (name: 'conversation.engine' | 'tool_maker.engine') => {
  const chosen = String(values[name].value)
  const all = installed(now).map((one) => one.name)
  return all.includes(chosen) ? all : [...all, chosen]
}
const usualEngine = (name: 'conversation.engine' | 'tool_maker.engine') =>
  isSet(name) ? engineTitle(String(values[name].usual)) : undefined

const minutes = $derived(values.idle_minutes.value)
</script>

{#snippet engine(name: 'conversation.engine' | 'tool_maker.engine', title: string, about: string)}
  <Setting
    {title}
    {about}
    saving={saving[name]}
    usual={usualEngine(name)}
    onUsual={() => save(name, undefined)}
  >
    {#snippet children(ids)}
      <select
        aria-labelledby={ids.name}
        aria-describedby={ids.about}
        value={String(values[name].value)}
        onchange={(event) => save(name, event.currentTarget.value)}
      >
        {#each engines(name) as one (one)}
          <option value={one}>{visibly(engineTitle(one))}</option>
        {/each}
      </select>
    {/snippet}
  </Setting>
{/snippet}

{#snippet model(name: 'conversation.model' | 'tool_maker.model', title: string, about: string)}
  <Setting
    {title}
    {about}
    saving={saving[name]}
    usual={isSet(name) ? 'the engine’s own model' : undefined}
    onUsual={() => save(name, undefined)}
  >
    {#snippet children(ids)}
      <TextValue
        name={ids.name}
        about={ids.about}
        value={text(values[name].value)}
        placeholder="The engine’s own"
        onSave={(typed) => save(name, typed || undefined)}
      />
    {/snippet}
  </Setting>
{/snippet}

<section class="card" id="settings-conversations" aria-labelledby="conversations-title">
  <h2 id="conversations-title" class="panel-title">Conversations</h2>
  {@render engine('conversation.engine', 'Engine for new conversations', 'The engine of new conversations. You can choose another one for each.')}
  {@render model('conversation.model', 'Model for new conversations', 'The model of new conversations, written as the engine calls it. Empty is the engine’s own.')}
  <Setting
    title="Minutes until an idle engine ends"
    about="An engine that nobody uses is ended after this time, and starts again when you write."
    saving={saving.idle_minutes}
    usual={isSet('idle_minutes') ? `${String(values.idle_minutes.usual)} minutes` : undefined}
    onUsual={() => save('idle_minutes', undefined)}
    advice="Keep 10: a waiting engine takes about half a gigabyte of memory and starts again in under a second. Choose never if an engine starts something that has to keep running, such as a development server."
  >
    {#snippet children(ids)}
      <TextValue
        type="number"
        name={ids.name}
        about={ids.about}
        value={text(minutes)}
        placeholder="Never"
        onSave={(typed) => save('idle_minutes', typed === '' ? undefined : Number(typed))}
      />
      <label class="check">
        <input
          type="checkbox"
          checked={minutes === null}
          onchange={(event) => save('idle_minutes', event.currentTarget.checked ? null : undefined)}
        >
        Never end an idle engine
      </label>
    {/snippet}
  </Setting>
</section>

<section class="card" id="settings-tool-maker" aria-labelledby="tool-maker-title">
  <h2 id="tool-maker-title" class="panel-title">Making tools</h2>
  <p class="small quiet">When you ask an agent for a tool, or for a change in one.</p>
  {@render engine('tool_maker.engine', 'Engine that makes tools', 'The engine that writes the tool.')}
  {@render model('tool_maker.model', 'Model that makes tools', 'Its model, written as the engine calls it. Empty is the engine’s own.')}
</section>

<section class="card" id="settings-daily-file" aria-labelledby="daily-file-title">
  <h2 id="daily-file-title" class="panel-title">Your day</h2>
  <Setting
    title="Daily file"
    about="A Markdown file of yours for each day. Today shows its lines under “Agenda” and “Tasks”. Flab only reads it."
    saving={saving.daily_file}
    usual={isSet('daily_file') ? 'no file' : undefined}
    onUsual={() => save('daily_file', undefined)}
  >
    {#snippet children(ids)}
      <TextValue
        name={ids.name}
        about="{ids.about} daily-example"
        value={text(values.daily_file.value)}
        placeholder="~/notes/&#123;year&#125;/&#123;month&#125;/&#123;day&#125;.md"
        onSave={(typed) => save('daily_file', typed || undefined)}
      />
      <p id="daily-example" class="small quiet">
        The full path, or one from <code>~</code>. Such as
        <code>{'~/notes/{year}/{month}/{day}.md'}</code>: Flab puts today’s date in.
      </p>
    {/snippet}
  </Setting>
</section>

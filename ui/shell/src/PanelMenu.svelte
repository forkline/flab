<script lang="ts" module>
/** A thing that a panel is about, in the person's words. */
export interface Thing {
  ref: Ref
  kind: string
  name: string
  actions: AddedAction[]
  /** Whether a tool shows it in full. */
  hasPage: boolean
  /** Of a ticket that is an open pull request. */
  pull?: Ticket | undefined
}

/** What can be done with all of the workspace, where no row above the panels has it. */
export interface Act {
  words: string
  /** A sentence about this one and those after it with the same. */
  about?: string
  /** It stands at the top of the menu of a conversation, where one finds it. */
  isFirst?: boolean
  does(): void
}
</script>

<script lang="ts">
import type { Ref, Ticket } from '@forkline/flab-tool'
import type { AddedAction, PanelSettings } from './api.ts'
import { type Board, isSameSource, type Opened, titleOf } from './board.svelte.ts'
import { modal } from './hands.ts'
import SettingsForm from './SettingsForm.svelte'
import { type Adds, titleOfKind } from './shared.ts'
import { settingsOf } from './tool-settings.ts'
import { quoted, visibly } from './visibly.ts'

interface Props {
  board: Board
  slot: Opened
  acts?: Act[] | undefined
  adds: Adds
  things: Thing[]
  onOpen(ref: Ref): void
  /** What Flab itself knows about it. */
  onDetails(ref: Ref): void
  onAct(action: AddedAction, ref: Ref): void
  /** Asks an agent to change the tool. Missing if Flab can't change it. */
  onChange: (() => void) | undefined
  /** What you set in this workspace, and how to set it. Missing if Flab can't keep it. */
  settings:
    | {
        yours: PanelSettings | undefined
        hasFile: boolean
        save(panel: string, values: Record<string, string | null>): Promise<void>
        toFile: (() => void) | undefined
      }
    | undefined
  onClose(): void
}

const { board, slot, acts = [], adds, things, onOpen, onDetails, onAct, onChange, settings, onClose }: Props =
  $props()

let isSetting = $state(false)
const mine = $derived(settings?.yours?.[slot.panel?.id ?? ''])
const set = $derived(settingsOf(slot.tool.settings, slot.panel?.settings, mine))
const canSet = $derived(set.rows.length > 0 || set.gone.length > 0)
/** A panel that you opened for now, or one without a name, has nowhere to keep them. */
const unkept = $derived(
  !slot.panel
    ? `This panel is only open for now. Press ${acts.length > 0 ? '“Keep what is open here”' : '“Keep” above the panels'}, and then set it here.`
    : slot.panel.id.startsWith('#')
      ? 'Give this panel an `id` in the file of the workspace, and then set it here.'
      : undefined,
)

let dialog = $state<HTMLDialogElement>()
const inputs = $derived(
  Object.entries(slot.inputs).filter(([name]) => !board.isQuiet(slot, name)).map(([name, source]) => ({
    name,
    source,
    kind: titleOfKind(slot.tool.inputs[name] ?? '', adds),
    choices: board.choices(slot, name),
  })),
)
const isAlone = $derived(inputs.length === 1)

/** Closes first, because what follows can open another dialog. */
function leave(then: () => void) {
  dialog?.close()
  then()
}
</script>

<dialog
  bind:this={dialog}
  {@attach modal}
  aria-labelledby="menu-title"
  closedby="any"
  onclose={onClose}
>
  <h2 id="menu-title" class="panel-title">
    {isSetting ? `Settings of ${titleOf(slot)}` : titleOf(slot)}
  </h2>
  {#if isSetting && settings}
    <SettingsForm
      rows={set.rows}
      gone={set.gone}
      hasFile={settings.hasFile && slot.panel !== undefined}
      blocked={unkept}
      onSave={(values) => settings.save(slot.panel?.id ?? '', values)}
      onDone={() => dialog?.close()}
      onToFile={settings.toFile && (() => leave(settings.toFile as () => void))}
    />
  {:else}
  {#each inputs as { name, source, kind, choices } (name)}
    <fieldset>
      <legend>{isAlone ? 'Shows' : `Shows as ${quoted(name)}`} the {kind.toLowerCase()} of</legend>
      {#each choices as choice (JSON.stringify(choice.source))}
        <label class={{ quiet: choice.isCircle }}>
          <input
            type="radio"
            name="follow-{name}"
            checked={isSameSource(choice.source, source)}
            disabled={choice.isCircle}
            onchange={() => board.follow(slot, name, choice.source)}
          >
          <span>
            {choice.from}
            {#if choice.isCircle}
              <small>Not possible: it follows this panel, so they would go round in a circle.</small>
            {/if}
          </span>
        </label>
      {/each}
      <label>
        <input
          type="radio"
          name="follow-{name}"
          checked={'pin' in source}
          onchange={() => board.togglePin(slot, name)}
        >
        <span>{board.resolve(source) ? 'Always the one it shows now' : 'Nothing'}</span>
      </label>
    </fieldset>
  {/each}
  {#each things as { ref, kind, name, actions, hasPage } (JSON.stringify(ref))}
    <section>
      <h3><span class="quiet">{kind}</span> {name}</h3>
      <div>
        {#if hasPage}
          <button onclick={() => leave(() => onOpen(ref))}>Open</button>
        {/if}
        <button onclick={() => leave(() => onDetails(ref))}>Details</button>
        {#each actions as action (action.name)}
          <button onclick={() => leave(() => onAct(action, ref))}>{visibly(action.title)}</button>
        {/each}
      </div>
    </section>
  {/each}
  {#if acts.length > 0}
    <section aria-label="This workspace">
      <h3>This workspace</h3>
      {#each acts as { about }, at (at)}
        {#if about && about !== acts[at - 1]?.about}<p class="quiet">{about}</p>{/if}
      {/each}
      <div>
        {#each acts as { words, does } (words)}
          <button onclick={() => leave(does)}>{words}</button>
        {/each}
      </div>
    </section>
  {/if}
  <div class="end">
    {#if settings && canSet}<button onclick={() => (isSetting = true)}>Settings</button>{/if}
    {#if onChange}<button onclick={() => leave(onChange)}>Ask for a change</button>{/if}
    <button onclick={() => dialog?.close()}>Close</button>
  </div>
  {/if}
</dialog>

<style>
  dialog {
    width: min(480px, 100vw - 24px);
    max-height: calc(100dvh - 24px);
    padding: 20px;
    overflow: auto;
  }

  fieldset {
    margin: 14px 0 0;
    padding: 0;
    border: 0;
  }

  legend {
    padding: 0;
    font-weight: 600;
  }

  label {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
  }

  input {
    flex: none;
    width: 18px;
    height: 18px;
    accent-color: var(--flab-accent-fill);
  }

  small {
    display: block;
    font-size: 0.9em;
  }

  section {
    margin-top: 14px;
    padding-top: 14px;
    border-top: 1px solid var(--flab-line);
  }

  h3 {
    margin: 0;
    font-size: 1em;
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  div {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 10px;
  }

  .end {
    justify-content: flex-end;
    margin-top: 18px;
  }
</style>

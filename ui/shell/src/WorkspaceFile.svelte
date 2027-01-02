<script lang="ts">
/** The file of a workspace in your Flab repository: what you arranged goes into it, or it goes back. */
import { untrack } from 'svelte'
import type { FilePanel, EditPlan as Plan, ToolChange, WorkspaceEdit, WorkspaceFiles, WorkspaceSaved } from './api.ts'
import { inWords } from './arranged.ts'
import type { Tool } from './board.svelte.ts'
import EditPlan from './EditPlan.svelte'
import { modal } from './hands.ts'
import { when } from './shared.ts'
import { visibly } from './visibly.ts'
import { isFlabs, type Workspace } from './workspaces.ts'

interface Props {
  files: WorkspaceFiles
  workspace: Workspace
  mode: 'save' | 'history' | 'remove'
  tools: readonly Tool[]
  /** It's in the file now, or it already was. */
  onSaved(): void
  onClose(): void
}

const { files, workspace, mode, tools, onSaved, onClose }: Props = $props()

const id = untrack(() => workspace.id)
const path = `workspaces/${id}.yaml`
/** What the person looks at, which stays as it was when they opened this. */
const yours = untrack(() => workspace.yours)
const base = untrack(() => workspace.base)
const hasFile = untrack(() => Boolean(workspace.file ?? workspace.offered))
const isMoved = untrack(() => Boolean(workspace.offered) || yours?.base !== base?.revision)

let wanted = $state.raw<WorkspaceEdit>()
let plan = $state.raw<Plan>()
let out = $state.raw<string[]>([])
let values = $state.raw<NonNullable<WorkspaceSaved['values']>>([])
let warnings = $state.raw<string[]>([])
/** The values of yours that go into the file too. None at the beginning. */
let ticks = $state.raw<{ panel: string; name: string }[]>([])
let isNew = $state(false)
/** Why nothing happens, or that nothing has to. */
let instead = $state<string>()
let changes = $state.raw<ToolChange[]>()

const titleOf = (name: string) => tools.find((tool) => tool.name === name)?.title ?? name
/** Those in what you arranged that run commands. */
const waits = $derived.by(() => {
  const found = new Set<string>()
  const walk = (value: unknown) => {
    if (Array.isArray(value)) return value.forEach(walk)
    if (!value || typeof value !== 'object') return
    const { tool } = value as { tool?: unknown }
    if (typeof tool === 'string') {
      const known = tools.find(({ name }) => name === tool)
      if (Object.keys(known?.commands ?? {}).length > 0) found.add(titleOf(tool))
    }
    Object.values(value).forEach(walk)
  }
  walk(yours?.columns)
  return [...found]
})

const panels = (value: unknown): FilePanel[] => {
  if (Array.isArray(value)) return value.flatMap(panels)
  if (!value || typeof value !== 'object') return []
  const one = value as Partial<FilePanel>
  return one.id ? [one as FilePanel] : Object.values(value).flatMap(panels)
}
/** With their titles. What a tool doesn't have, or can't have, isn't offered. */
const offered = $derived.by(() => {
  const all = panels(yours?.columns ?? workspace.layout?.columns)
  return values.flatMap((one) => {
    const panel = all.find((panel) => panel.id === one.panel)
    const tool = panel?.own ?? tools.find(({ name }) => name === panel?.tool)
    const setting = tool?.settings?.find(({ name }) => name === one.name)
    const choices = setting?.choices ?? []
    if (!panel || !setting || (choices.length > 0 && !choices.includes(one.value))) return []
    const title = panel.title ?? titleOf(panel.tool ?? panel.id)
    return [{ ...one, panelTitle: title, title: setting.title }]
  })
})
const isTicked = (one: { panel: string; name: string }) =>
  ticks.some(({ panel, name }) => panel === one.panel && name === one.name)

function tick({ panel, name }: { panel: string; name: string }, on: boolean) {
  ticks = on
    ? [...ticks, { panel, name }]
    : ticks.filter((one) => one.panel !== panel || one.name !== name)
  void ask({ do: 'save', seen: yours?.turn ?? 0, ticks })
}

const why = (error: unknown) => (error instanceof Error ? error.message : String(error))

async function ask(next: WorkspaceEdit) {
  wanted = next
  const answer = await files.save(id, next).catch((error) => why(error))
  take(answer)
}

/** Whether there is something left to say. */
function take(answer: WorkspaceSaved | string) {
  if (typeof answer === 'string') instead = answer
  else if (answer.result === 'plan') {
    plan = answer.plan
    out = answer.out ?? []
    values = answer.values ?? []
    warnings = answer.warnings ?? []
  } else if (answer.result === 'same') {
    values = answer.values ?? []
    warnings = []
    // With values to tick, there can still be something to say.
    if (wanted?.do === 'save' && !yours?.columns && values.length > 0) plan = undefined
    else {
      if (wanted?.do === 'save') onSaved()
      instead = 'The file already says this, so there is nothing to commit.'
    }
  }
}

async function agree(agreed: Plan) {
  if (!wanted) return
  const answer = await files.save(id, { ...wanted, agree: agreed.agree }).catch(why)
  if (typeof answer === 'string') return answer
  if (answer.result === 'done') {
    if (wanted.do === 'save') onSaved()
    onClose()
    return
  }
  isNew = answer.result === 'plan'
  if (!isNew) plan = undefined
  take(answer)
}

untrack(() => {
  if (mode === 'save') void ask({ do: 'save', seen: yours?.turn ?? 0 })
  else if (mode === 'remove') void ask({ do: 'remove' })
  else files.history(id).then(
    (found) => {
      changes = found
    },
    (error) => {
      instead = why(error)
    },
  )
})

function show(element: HTMLDialogElement) {
  return modal(element)
}

const title = $derived.by(() => {
  const name = `“${workspace.title}”`
  if (wanted?.do === 'go_back') return `Bring ${name} back to how it was`
  if (wanted?.do === 'remove') return `Remove the file of ${name}`
  return mode === 'save' ? `Save ${name} to the file` : `The file of ${name}`
})
const others = $derived(
  wanted?.do === 'remove'
    ? isFlabs(id)
      ? 'After you push, others see Flab’s own again at their next git pull.'
      : 'After you push, the workspace is gone for others at their next git pull.'
    : isFlabs(id)
      ? 'After you push, others get this file at their next git pull. It counts for them only after they press “Use the file” in this workspace. Here it counts at once.'
      : 'After you push, others see this at their next git pull.',
)
</script>

{#snippet ticking()}
  {#if offered.length > 0}
    <fieldset>
      <legend>Your settings. Tick what the file should say for everybody.</legend>
      {#each offered as one (`${one.panel} ${one.name}`)}
        <label>
          <input
            type="checkbox"
            checked={isTicked(one)}
            onchange={(event) => tick(one, event.currentTarget.checked)}
          />
          <span>
            {visibly(one.panelTitle)}, <strong>{visibly(one.title)}</strong>:
            <code>{visibly(one.value)}</code>
            <span class="quiet small">in the file too</span>
          </span>
        </label>
        {#if one.warning}<p class="note">{one.warning}</p>{/if}
      {/each}
    </fieldset>
  {/if}
  {#each warnings as warning (warning)}<p class="note" role="status">{visibly(warning)}</p>{/each}
{/snippet}

{#snippet more()}
  {#if wanted?.do === 'save'}
    {@render ticking()}
    {#if waits.length > 0}
      <p>
        Tools with commands wait there until each person presses “Open it”:
        {visibly(waits.join(', '))}.
      </p>
    {/if}
    {#if isMoved && hasFile && yours?.columns && base}
      <div class="note">
        <p>
          The file changed since you began to arrange. Saving puts yours in its place. What it says now
          stays in its history, and “Bring it back” has yours.
        </p>
        <p>Each line is a column, from left to right. The file now:</p>
        <pre>{inWords((workspace.offered ?? base).columns, titleOf)}</pre>
        <p>Yours:</p>
        <pre>{inWords(yours.columns, titleOf)}</pre>
      </div>
    {/if}
    {#if out.length > 0}
      <div class="note">
        <p>This stays out of the file, as only this computer has it:</p>
        <ul>
          {#each out as one (one)}<li>{visibly(one)}</li>{/each}
        </ul>
        <p>After saving you see what the file says. “Bring it back” has your arrangement as it was.</p>
      </div>
    {/if}
  {/if}
{/snippet}

{#if plan && instead === undefined}
  <EditPlan
    {title}
    yes={wanted?.do === 'save' ? 'Save to the file' : wanted?.do === 'remove' ? 'Remove the file' : 'Go back to this'}
    about={others}
    back="You can take it back in the history of this file."
    {plan}
    {isNew}
    onAgree={agree}
    {onClose}
    children={more}
  />
{:else}
  <dialog {@attach show} aria-labelledby="file-title" closedby="any" onclose={onClose}>
    <h2 id="file-title" class="panel-title">{title}</h2>
    {#if instead !== undefined}
      <p class="said" role="status">{visibly(instead)}</p>
    {:else if wanted?.do === 'save' && offered.length > 0}
      <p class="quiet">Nothing is ticked, so the file stays as it is.</p>
      {@render ticking()}
    {:else if changes}
      <p><code>{path}</code> in your Flab repository:</p>
      <ol>
        {#each changes as change, at (change.commit)}
          <li>
            <div>
              <strong>{visibly(change.message)}</strong>
              <span class="quiet">
                {when(change.at)}, by {visibly(change.by)}, <code>{change.commit.slice(0, 7)}</code>
              </span>
            </div>
            {#if at > 0 && change.there}
              <button
                aria-label="Go back to {change.commit.slice(0, 7)}, {change.message}"
                onclick={() => void ask({ do: 'go_back', commit: change.commit })}
              >
                Go back to this
              </button>
            {/if}
          </li>
        {:else}
          <li class="quiet">There is no commit with this file yet.</li>
        {/each}
      </ol>
      {#if changes[0]?.there}
        <button class="remove" onclick={() => void ask({ do: 'remove' })}>Remove the file</button>
      {/if}
    {:else}
      <p class="quiet" role="status">Looking at your Flab repository…</p>
    {/if}
    <div class="buttons"><button onclick={onClose}>Close</button></div>
  </dialog>
{/if}

<style>
  dialog {
    width: min(720px, 100vw - 24px);
    max-height: calc(100dvh - 24px);
    padding: 20px;
    overflow-wrap: anywhere;
  }

  dialog[open] {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
  }

  ol {
    display: grid;
    gap: 8px;
  }

  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  li div {
    display: grid;
  }

  fieldset {
    display: grid;
    gap: 4px;
    min-width: 0;
    margin: 0;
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
    width: 20px;
    height: 20px;
  }

  p {
    margin: 0;
  }

  code,
  pre {
    margin: 0;
    font: var(--flab-type-size-code) / 1.5 var(--flab-type-code);
    white-space: pre-wrap;
  }

  .note {
    display: grid;
    gap: 6px;
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .note ul {
    padding-left: 22px;
    list-style: disc;
  }

  .remove {
    justify-self: start;
  }

  .buttons {
    display: flex;
    justify-content: flex-end;
  }
</style>

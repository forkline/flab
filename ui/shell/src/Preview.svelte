<script lang="ts" module>
/** How a tool is connected in a workspace. */
export interface Wired {
  inputs: Record<string, Ref | null>
  selections: Record<string, Ref | null>
  settings?: Settings | undefined
  onSelect(name: string, ref: Ref | null): void
  onSelectByUser(name: string): void
}
</script>

<script lang="ts">
import type { Product, Ref, RunSummary, SharedRecord, Work } from '@forkline/flab-tool'
import type { Settings, Theme } from '@forkline/flab-tool/protocol'
import { type Snippet, untrack } from 'svelte'
import type { Commands, FlabApi } from './api.ts'
import type { Chosen, Failure } from './asked.ts'
import type { Tool } from './board.svelte.ts'
import type { Status } from './host.ts'
import Slot, { type Services } from './Slot.svelte'
import { type Adds, rowOf, titleOfKind } from './shared.ts'
import { visibly } from './visibly.ts'
import { type Watched, watched } from './watched.svelte.ts'
import type { Repository } from './where.ts'

/** A tool with things to try it with, such as a panel as it would be. See decision 0015. */
interface Props {
  api: FlabApi
  tool: Tool | undefined
  /** What the person sees here, in a sentence. */
  said: string
  label?: string
  /** Those that it runs, such as the ones of a version that isn't saved. */
  commands: Commands
  /** The person is choosing a part of the tool. */
  pointing?: boolean
  onPointed?(chosen: Chosen | undefined): void
  /** What fails in it now. */
  onFailures?(failures: Failure[]): void
  /** Nobody has read its code. See `Slot.svelte`. */
  preview?: 'mine' | 'made-up' | undefined
  tag?: string | undefined
  extra?: Snippet | undefined
  /** Only the panel, in a low place. */
  small?: boolean
  /** As high as its place, which has the words about it. */
  fills?: boolean
  /** See `Slot.svelte`. */
  isNew?: boolean
  onLarge?: (() => void) | undefined
  onStatus?(status: Status): void
  /** What the panels around it give it and take from it. Without, the person chooses here. */
  wired?: Wired | undefined
  services: Services
  theme: Theme
  adds: Adds
  product: Product | undefined
}

const {
  api,
  tool,
  said,
  label = 'Preview',
  commands,
  pointing = false,
  onPointed,
  onFailures,
  preview,
  tag,
  extra,
  small = false,
  fills = false,
  isNew = false,
  onLarge,
  onStatus,
  wired,
  services,
  theme,
  adds,
  product,
}: Props = $props()

let load = $state(0)

const previewed = $derived<Services>({ ...services, api: { ...api, commands } })

interface Thing {
  ref: Ref
  name: string
  /** The run of an agent that makes a tool. The newest one mostly made this one. */
  isAboutATool?: boolean
}

/** What there is of each kind that the panel follows. */
let known = $state.raw<Record<string, Watched<Thing[]>>>({})
const kinds = $derived([...new Set(Object.values(tool?.inputs ?? {}))].sort().join(' '))
$effect(() => {
  const open = kinds.split(' ').filter(Boolean)
  const lists = open.map((kind) => [
    kind,
    watched(api, async (reader) => ((await reader.list(kind, null)) as never[]).map(nameOf)),
  ])
  known = Object.fromEntries(lists)
  return () => {
    for (const list of Object.values(untrack(() => known))) list.close()
  }
})

function nameOf(thing: Product | RunSummary | Work | SharedRecord | Repository): Thing {
  // A repository has no `ref`: its address is its id and its name.
  if (!('ref' in thing)) {
    const id = thing.repository
    return { ref: { connection: 'local', kind: 'flab/repository', id }, name: id }
  }
  const { ref } = thing
  if ('data' in thing) return { ref, name: rowOf(thing, adds).name }
  if (!('title' in thing)) return { ref, name: thing.name }
  return { ref, name: thing.title, isAboutATool: 'tool' in thing && thing.tool !== undefined }
}

/** Two connections can have something with the same id. */
const idOf = ({ connection, id }: Ref) => (connection === 'local' ? id : `${connection} ${id}`)

/** What the person chose for each input, by the id. An empty one is nothing. */
let chosen = $state<Record<string, string>>({})
/** An input of these kinds is about all of them until the person chooses one. */
const canBeAll = (kind: string) => kind === 'flab/product' || kind === 'flab/repository'

const inputs = $derived(
  Object.entries(tool?.inputs ?? {}).map(([name, kind]) => {
    const things = known[kind]?.value ?? []
    // Everything is a good start, and nothing of a kind that has no "all" isn't.
    const first = things.find(({ isAboutATool }) => !isAboutATool) ?? things[0]
    const top = kind === 'flab/product' ? product?.ref.id : undefined
    const usual = canBeAll(kind) ? (top ?? '') : first ? idOf(first.ref) : ''
    const id = chosen[name] ?? usual
    return { name, kind, things, ref: things.find(({ ref }) => idOf(ref) === id)?.ref ?? null }
  }),
)
/** Before that, a panel would show everything for a moment, and maybe run a command for nothing. */
const isReady = $derived(inputs.every(({ kind }) => known[kind]?.value ?? known[kind]?.problem))

let selections = $state.raw<Record<string, Ref | null>>({})
const selected = $derived(
  Object.fromEntries(Object.keys(tool?.selects ?? {}).map((name) => [name, selections[name] ?? null])),
)
</script>

<section class={['preview', fills && 'fills']} aria-label={label}>
  <p class={['quiet', 'small', (small || fills) && 'words']} role="status">{said}</p>
  {#each small || wired ? [] : inputs as { name, kind, things, ref } (name)}
    <label>
      <span>Try it with the {titleOfKind(kind, adds).toLowerCase()}</span>
      <select
        value={ref ? idOf(ref) : ''}
        onchange={(event) => (chosen = { ...chosen, [name]: event.currentTarget.value })}
      >
        <option value="">{canBeAll(kind) ? 'All' : 'Nothing selected'}</option>
        {#each things as thing (idOf(thing.ref))}
          <option value={idOf(thing.ref)}>{visibly(thing.name)}</option>
        {/each}
      </select>
    </label>
  {/each}
  {#if tool}
    <!-- As high as it will be from the start, so that nothing moves when the panel comes. -->
    <div class={['slot', small && 'low']}>
      {#if isReady}{#key `${tool.name} ${tool.version} ${load}`}
        <Slot
          id={0}
          {tool}
          gone={false}
          services={previewed}
          {theme}
          inputs={inputs.map(({ name, ref }) => ({
            name,
            ref: wired ? (wired.inputs[name] ?? null) : ref,
            isPinned: false,
            canFollow: false,
          }))}
          selections={wired?.selections ?? selected}
          settings={wired?.settings}
          onSelect={(name, ref) => {
            if (wired) wired.onSelect(name, ref)
            else selections = { ...selections, [name]: ref }
          }}
          onSelectByUser={(name) => wired?.onSelectByUser(name)}
          onTogglePin={() => {}}
          onReload={() => load++}
          {pointing}
          {onPointed}
          {onFailures}
          {preview}
          {tag}
          {extra}
          {isNew}
          {onLarge}
          {onStatus}
        />
      {/key}{/if}
    </div>
  {/if}
</section>

<style>
  .preview {
    display: grid;
    /* A long name in a choice may not make it wider than its place. */
    grid-template-columns: minmax(0, 1fr);
    gap: 10px;
    min-width: 0;
  }

  .slot {
    display: grid;
    grid-template: minmax(0, 1fr) / minmax(0, 1fr);
    height: min(460px, 60dvh);
  }

  .slot.low {
    height: clamp(160px, 30dvh - 60px, 320px);
  }

  .preview.fills {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  .fills > .slot {
    flex: 1;
    height: auto;
    min-height: 0;
  }

  .words {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  label {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 12px;
  }

  .fills > label {
    padding: 8px var(--flab-space-panel) 0;
  }

  select {
    flex: 1 1 160px;
    min-width: 0;
    min-height: 44px;
    padding: 0 10px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
  }
</style>

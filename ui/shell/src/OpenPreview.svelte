<script lang="ts">
/**
 * The preview of a tool that an agent made, which opens by itself. Its place has the same size from
 * the start, whatever is in it, so that nothing around it moves. See decision 0015.
 */
import type { Product } from '@forkline/flab-tool'
import type { Theme } from '@forkline/flab-tool/protocol'
import { type Snippet, untrack } from 'svelte'
import type { FlabApi, LocalTool } from './api.ts'
import type { Chosen, Failure } from './asked.ts'
import { commandsOf } from './made-yes.svelte.ts'
import { browserName } from './offline.ts'
import { dataOf, didHang, isUnsure, madeUpData, opens, showWith } from './opening.svelte.ts'
import Panel from './Panel.svelte'
import Preview, { type Wired } from './Preview.svelte'
import { requestIn } from './rights.ts'
import type { Services } from './Slot.svelte'
import type { Adds } from './shared.ts'
import type { Steady } from './talk/steady.svelte.ts'
import { visibly } from './visibly.ts'

interface Props {
  api: FlabApi
  /** The conversation or the run that it is from. */
  of: string
  /** Nothing while there is none, and then `waits` stands in its place. */
  tool: LocalTool | undefined
  title: string
  waits: string
  /** What the person sees here, in a sentence. */
  said: string
  tag: string
  /** In a conversation, with little room: the panel and nothing beside it. */
  small?: boolean
  /** As high as its place, which has the words about it. */
  fills?: boolean
  extra?: Snippet | undefined
  /** It isn't one of your tools yet, also not an older one with its name. */
  isNew?: boolean
  /** Opens it on its page, for what has no room here. */
  onLarge?: (() => void) | undefined
  /** For buttons that come by themselves. */
  steady?: Steady | undefined
  pointing?: boolean
  onPointed?(chosen: Chosen | undefined): void
  onFailures?(failures: Failure[]): void
  /** Whether Flab asks here with which data it opens. What the tool brings up doesn't count. */
  onAsks?(isAsking: boolean): void
  /** Whether there is something that can be pointed at. */
  shown?: boolean
  wired?: Wired | undefined
  services: Services
  theme: Theme
  adds: Adds
  product: Product | undefined
}

let {
  api,
  of,
  tool,
  title,
  waits,
  said,
  tag,
  small = false,
  fills = false,
  extra,
  isNew = false,
  onLarge,
  steady,
  pointing = false,
  onPointed,
  onFailures,
  onAsks,
  shown = $bindable(false),
  wired,
  services,
  theme,
  adds,
  product,
}: Props = $props()

const data = $derived(dataOf(of))
const version = $derived(tool?.version ?? '')
const key = $derived(`${of} ${tool?.name}`)
/** The version that the person opened although it hung. */
let anyway = $state<string>()
/** The version that left the page almost no time, so Flab took it away. */
let hogged = $state<string>()
/** For a moment after the page was loaded, nobody knows yet. */
const unsure = $derived(tool !== undefined && anyway !== version && isUnsure(key, version))
const hung = $derived(
  tool !== undefined &&
    !unsure &&
    (hogged === version || (didHang(key, version) && anyway !== version)),
)
const silence = $derived(
  hogged === version
    ? 'The preview worked all the time and left Flab’s page almost none, so Flab closed it.'
    : 'The preview stopped working, so Flab didn’t open it again by itself.',
)

let made = $state.raw<FlabApi>()
let problem = $state<string>()
$effect(() => {
  if (data !== 'made-up') return
  madeUpData().then(
    (api) => (made = api),
    (error) => (problem = String(error)),
  )
})
/** Nothing of the person's work is in it. Only where a mistake is, Flab still looks up. */
const source = $derived(data === 'made-up' ? made && { ...made, where: api.where } : api)

const isOpen = $derived(
  tool !== undefined && data !== undefined && !unsure && !hung && source !== undefined,
)
$effect.pre(() => {
  shown = isOpen
})

const isAsking = $derived(tool !== undefined && data === undefined)
$effect(() => {
  if (!isAsking) return
  untrack(() => onAsks?.(true))
  return () => onAsks?.(false)
})

let note = $state.raw<ReturnType<typeof opens>>()
$effect.pre(() => {
  if (!isOpen) return
  const mine = untrack(() => {
    const opened = version
    return opens(key, version, () => (hogged = opened))
  })
  void [key, version]
  note = mine
  return () => mine.closes()
})

$effect(() => {
  if (hung) untrack(() => onFailures?.([{ message: silence, place: null }]))
})

const outside = $derived<Services>(
  data === 'made-up'
    ? {
        ...services,
        describe: () => undefined,
        onShow: async () => false,
        async onConfirm(_tool, action, _target, _values, hold) {
          const text = 'It is with made-up data, so nothing of yours would change.'
          const agreed = await hold?.({ would: requestIn(action), text, yes: 'Go on' })
          return agreed ? { agreed } : { result: 'declined' }
        },
      }
    : services,
)

const press = (what: () => void) => (event: Event) => {
  if (!steady || steady.allows(event)) what()
}
const isEarly = $derived(steady ? !steady.ready : false)
</script>

{#if isOpen && source}
  <!-- With other data, it begins anew. -->
  {#key data}
    <Preview
      api={source}
      {tool}
      said={data === 'made-up' ? 'A preview with made-up data. None of it is yours.' : said}
      commands={data === 'made-up' ? source.commands : commandsOf(source.commands, version)}
      preview={data}
      tag={data === 'made-up' ? 'Preview, made-up data' : tag}
      {small}
      {fills}
      {extra}
      {isNew}
      {onLarge}
      {wired}
      services={outside}
      {theme}
      {adds}
      product={data === 'made-up' ? undefined : product}
      {pointing}
      {onPointed}
      {onFailures}
      onStatus={(status) => note?.goes(status)}
    />
  {/key}
  {#if data === 'made-up'}
    <p class="small quiet">
      Whether it is right, only your work can show.
      <button class="inline" aria-disabled={isEarly} onclick={press(() => showWith(of, 'mine'))}>
        Show it with my work
      </button>
    </p>
  {/if}
{:else}
  <p class={['quiet', 'small', (small || fills) && 'words']}>{tool && data ? said : ''}</p>
  <div class={['slot', small && 'low', fills && 'fills']}>
    <Panel title={visibly(tool?.title ?? title)} {tag} buttons={extra}>
      <div class={['ask', small && 'tight']}>
        {#if !tool}
          <p class="quiet" role="status">{waits}</p>
        {:else if data === undefined}
          <p>
            {browserName} can’t keep a tool from sending what it reads. Show it with your work, or with
            made-up data?
          </p>
          <div class="buttons">
            <button class="yes" aria-disabled={isEarly} onclick={press(() => showWith(of, 'made-up'))}>
              With made-up data
            </button>
            <button aria-disabled={isEarly} onclick={press(() => showWith(of, 'mine'))}>
              With my work
            </button>
          </div>
          <p class="small quiet">Flab asks this once in a conversation.</p>
        {:else if unsure}
          <p class="quiet" role="status">Flab looks whether another tab has this preview open.</p>
        {:else if hung}
          <p>
            {hogged === version
              ? 'This preview left Flab’s page almost no time, so Flab closed it.'
              : 'This preview stopped working the last time, so Flab didn’t open it by itself.'}
          </p>
          <div class="buttons">
            <button aria-disabled={isEarly} onclick={press(() => ([anyway, hogged] = [version, undefined]))}>
              Open it anyway
            </button>
          </div>
        {:else if problem}
          <p role="alert">{visibly(problem)}</p>
        {/if}
      </div>
    </Panel>
  </div>
{/if}

<style>
  .slot {
    display: grid;
    grid-template: minmax(0, 1fr) / minmax(0, 1fr);
    height: min(460px, 60dvh);
  }

  /* All around it scrolls already, so what it asks is there in full. */
  .slot.low {
    height: auto;
    min-height: clamp(160px, 30dvh - 60px, 320px);
  }

  .slot.fills {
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

  .ask {
    display: grid;
    gap: 10px;
    margin: auto;
    padding: 12px var(--flab-space-frame);
    max-width: 52ch;
    overflow: auto;
    overflow-wrap: anywhere;
  }

  .tight {
    gap: 6px;
    padding-top: 0;
    padding-bottom: 4px;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .yes {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  .inline {
    padding: 0 8px;
  }

  [aria-disabled='true'] {
    background: var(--flab-quiet);
    color: var(--flab-text-quiet);
  }
</style>

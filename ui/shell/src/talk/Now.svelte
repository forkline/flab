<script lang="ts">
/** The one line of what an engine does now, with its clock. Only for the eye: a screen reader hears the state. */
import { type Conversation, type Entry, sayOperation } from '@forkline/flab-tool'
import { untrack } from 'svelte'
import type { FlabApi } from '../api.ts'
import { visibly } from '../visibly.ts'

const { talk, name, api }: { talk: Conversation; name: string; api: FlabApi } = $props()

const id = $derived(talk.ref.id)
/** The latest thing that it said or did. */
let latest = $state.raw<Entry>()
$effect(() => {
  void id
  const end = new AbortController()
  latest = undefined
  const { ref } = untrack(() => talk)
  api
    .entries(ref, { limit: 1 }, end.signal)
    .then(({ entries, end: after }) => {
      latest = entries.at(-1)
      return api.follow(ref, { after }, end.signal, async (parts) => {
        // Text at the end of an entry doesn’t change what kind of thing it does.
        for (const part of parts) if ('n' in part && part.n >= (latest?.n ?? 0)) latest = part
      })
    })
    // It says less then, and the tool above says what is wrong.
    .catch(() => {})
  return () => end.abort()
})

const main = $derived(talk.agents?.find(({ id }) => id === 'main') ?? talk.agents?.[0])
const does = $derived.by(() => {
  if (main?.waits_for)
    return main.waits_for === 1 ? 'Waits for an agent' : `Waits for ${main.waits_for} agents`
  if (latest?.type !== 'tool') return
  const own = sayOperation(latest, talk.tools)
  return own ? [own.verb, own.title].filter(Boolean).join(' ') : visibly(latest.title).split('\n', 1)[0]
})
/** Since when this turn goes on, without the time in which it waited for the person. */
const since = $derived(
  Date.parse(
    main?.spans?.findLast(({ state, to }) => state === 'working' && !to)?.from ??
      main?.started ??
      '',
  ),
)

let time = $state(Date.now())
$effect(() => {
  const timer = setInterval(() => {
    time = Date.now()
  }, 1_000)
  return () => clearInterval(timer)
})
const clock = $derived.by(() => {
  if (!Number.isFinite(since)) return ''
  const all = Math.max(0, Math.floor((time - since) / 1_000))
  const [hours, minutes, seconds] = [Math.floor(all / 3600), Math.floor(all / 60) % 60, all % 60]
  const two = (value: number) => String(value).padStart(2, '0')
  return hours > 0 ? `${hours}:${two(minutes)}:${two(seconds)}` : `${minutes}:${two(seconds)}`
})
</script>

<p class="now" aria-hidden="true">
  <i></i>
  <span title={does}>{does ? `${name} · ${does}` : `${name} works`}</span>
  <time>{clock}</time>
</p>

<style>
  .now {
    display: flex;
    align-items: center;
    gap: 9px;
    min-height: 22px;
    color: var(--flab-text-quiet);
    font-size: 13px;
  }

  i {
    flex: none;
    width: 12px;
    height: 12px;
    border: 2px solid var(--flab-line);
    border-top-color: var(--flab-selected-text);
    border-radius: 50%;
    animation: turn 0.8s linear infinite;
  }

  span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  time {
    flex: none;
    margin-left: auto;
    color: var(--flab-text);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  @keyframes turn {
    to {
      transform: rotate(1turn);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    i {
      animation: none;
    }
  }
</style>

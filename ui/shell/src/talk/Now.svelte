<script lang="ts">
/** The one line of what an engine does now, with its clock. Only for the eye: a screen reader hears the state. */
import type { Conversation } from '@forkline/flab-tool'
import { visibly } from '../visibly.ts'

const { talk, name }: { talk: Conversation; name: string } = $props()

const main = $derived(talk.agents?.find(({ id }) => id === 'main') ?? talk.agents?.[0])
const does = $derived.by(() => {
  if (main?.waits_for)
    return main.waits_for === 1 ? 'Waits for an agent' : `Waits for ${main.waits_for} agents`
  return main?.doing && visibly(main.doing).split('\n', 1)[0]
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
    margin-left: auto;
    color: var(--flab-text);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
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

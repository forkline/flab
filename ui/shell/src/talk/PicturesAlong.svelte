<script lang="ts">
/** The pictures that go with the next message, above its words. */
import { tick } from 'svelte'
import Icon from '../Icon.svelte'
import { visibly } from '../visibly.ts'
import type { FieldPictures } from './field-pictures.svelte.ts'
import type { Steady } from './steady.svelte.ts'
import Thumb from './Thumb.svelte'

interface Props {
  pictures: FieldPictures
  removes: Steady
  refuses(event: Event): boolean
}

const { pictures, removes, refuses }: Props = $props()
const list = $derived(pictures.list)

let root = $state<HTMLElement>()

async function remove(event: MouseEvent, key: string, at: number) {
  if (!removes.allows(event)) return
  pictures.remove(key)
  await tick()
  // What was pressed is gone, and the keyboard with it. It goes to what doesn't remove anything.
  if (document.activeElement !== document.body) return
  const rows = root?.querySelectorAll('li') ?? []
  const next =
    rows[Math.min(at, rows.length - 1)]?.querySelector<HTMLElement>('.thumb:is(button)') ??
    document.getElementById(root?.closest('.strip')?.querySelector('textarea')?.id ?? '')
  next?.focus({ preventScroll: true })
}

/** One that was just added is in sight, and once more when its reason makes it taller. */
let before = 0
const told = new Set<string>()
$effect(() => {
  const now = list.length
  if (now > before) root?.lastElementChild?.scrollIntoView({ block: 'nearest' })
  before = now
  for (const [at, { key, state }] of list.entries()) {
    if (state !== 'refused') told.delete(key)
    else if (!told.has(key)) {
      told.add(key)
      root?.children[at]?.scrollIntoView({ block: 'nearest' })
    }
  }
})
</script>

{#if list.length > 0}
  <ul class="pictures" aria-label="Pictures that go along" bind:this={root}>
    {#each list as one, at (one.key)}
      <li class={one.state}>
        <!-- An empty one would only take room from the reason. -->
        {#if one.state !== 'refused' || one.small || one.whole}
          <Thumb
            name={one.name}
            small={one.small}
            whole={one.whole}
            {refuses}
            onOpen={() => {
              if (one.whole) pictures.large = { name: one.name, whole: one.whole }
            }}
          />
        {/if}
        <div class="about">
          <span class="name" title={visibly(one.name)}>{visibly(one.name)}</span>
          <span class="says" role={one.state === 'refused' ? 'alert' : undefined}>{one.says}</span>
        </div>
        {#if one.again}
          <button
            type="button"
            class="again"
            aria-label="Try again: “{visibly(one.name)}”"
            aria-disabled={!removes.ready}
            onclick={(event) => {
              if (removes.allows(event)) pictures.again(one.key)
            }}
          >
            Try again
          </button>
        {/if}
        <button
          type="button"
          class="remove"
          aria-disabled={!removes.ready}
          aria-label="Remove “{visibly(one.name)}”"
          title="Remove"
          onclick={(event) => remove(event, one.key, at)}
        >
          <Icon path="M6 6l12 12M18 6L6 18" size={14} />
        </button>
      </li>
    {/each}
  </ul>
{/if}

<style>
  /* It never takes the room of a question or of the field. */
  .pictures {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    max-height: min(168px, 24dvh);
    overflow-y: auto;
  }

  /* Its reason has to be read, all of it, also on a narrow screen. In a low window, what stands above
     and below the list takes about 420px. */
  .pictures:has(.refused) {
    max-height: min(200px, max(24dvh, 100dvh - 420px));
  }

  :global(.along:has(li)) + .pictures {
    margin-top: 6px;
  }

  li {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    max-width: 100%;
    padding: 4px 2px 4px 4px;
    border-radius: 9px;
    background: var(--flab-quiet);
  }

  li.refused {
    flex: 1 1 100%;
  }

  .coming :global(.thumb) {
    opacity: 0.6;
  }

  .about {
    display: grid;
    flex: 1;
    min-width: 0;
    max-width: 280px;
    font-size: 12.5px;
    line-height: 1.35;
  }

  .refused .about {
    max-width: none;
  }

  .name {
    overflow: hidden;
    font-size: 13px;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .says {
    color: var(--flab-text-quiet);
    overflow-wrap: anywhere;
  }

  .refused .says {
    color: var(--flab-attention-text);
  }

  li > button {
    min-height: 28px;
    border-radius: 9px;
    background: none;
  }

  .again {
    flex: none;
    padding: 0 8px;
    font-size: 13px;
    font-weight: 500;
  }

  .remove {
    display: grid;
    flex: none;
    place-items: center;
    width: 28px;
    padding: 0;
    color: var(--flab-text-quiet);
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }

  @media (pointer: coarse) {
    li > button {
      min-height: 44px;
    }

    .remove {
      width: 44px;
    }
  }
</style>

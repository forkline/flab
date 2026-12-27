<script lang="ts">
import type { Connection } from './api.ts'
import { inApp } from './app.ts'

interface Props {
  connection: Connection
  /** Whether this page shows made-up data. */
  sample: boolean
  /** Flab runs with `--safe`. */
  safe?: boolean
  /** What just happened because the person asked for it. */
  said: string | undefined
  /** Goes to what that is about, if there is something to see. */
  onSee?: (() => void) | undefined
  onHide(): void
}

const { connection, sample, safe = false, said, onSee, onHide }: Props = $props()

const seen = 'told that tools can send data'
/**
 * `Connection-Allowlist` keeps a tool offline, and browsers made from Chromium have it since 152. See
 * `docs/experiments/0003-frames-speed-and-network.md`. Only they say which Chromium they are.
 */
const { userAgentData } = navigator as Navigator & {
  userAgentData?: { brands: { brand: string; version: string }[] }
}
const canIsolate = !!userAgentData?.brands.some(
  ({ brand, version }) => brand === 'Chromium' && Number(version) >= 152,
)
const browser = /Firefox\//.test(navigator.userAgent) ? 'Firefox' : 'This browser'
// The window of Flab's own keeps tools offline by itself.
let warned = $state(canIsolate || inApp || localStorage.getItem(seen) !== null)

function dismiss() {
  warned = true
  localStorage.setItem(seen, 'yes')
}
</script>

{#if sample}
  <p class="sample">Sample data. None of these runs are real.</p>
{/if}

{#if safe}
  <p class="sample">
    Flab runs with <code>--safe</code>: only its own tools, connectors, themes and workspaces are
    loaded. The workspaces can’t be arranged, changed or added to until it runs without it.
  </p>
{/if}

<!-- Always there, so that a screen reader says it when it appears. -->
<div role="status">
  {#if connection === 'gone'}
    <p class="attention">
      <strong>Flab isn’t answering.</strong>
      What you see may be old. Runs go on without it. Start it again with <code>flab</code>,
      and this page goes on by itself.
    </p>
  {/if}
  {#if said}
    <div class="said"><p>{said}</p>
      {#if onSee}<button onclick={onSee}>Open it</button>{/if}
      <button onclick={onHide}>Hide</button></div>
  {/if}
</div>

{#if !warned}
  <div class="attention warning" role="note" aria-label="About this browser">
    <p>
      <strong>{browser} can’t keep a tool completely offline.</strong>
      A tool that means harm could send out what it reads in Flab. Flab’s own tools don’t do that. Open
      tools from other people only if you trust them, or use Chrome, Edge or Chromium 152 or later for Flab.
    </p>
    <button onclick={dismiss}>I understand</button>
  </div>
{/if}

<style>
  p {
    padding: 8px 18px;
    text-align: center;
  }

  .sample {
    background: var(--flab-quiet);
    color: var(--flab-text-quiet);
    font-weight: 600;
  }

  .said {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 0 10px;
    padding: 0 10px;
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
    overflow-wrap: anywhere;
  }

  .said button {
    background: var(--flab-panel);
    color: var(--flab-text);
  }

  .attention {
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  .warning {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 0 10px;
    padding: 4px 18px;
  }

  .warning p {
    flex: 0 1 auto;
    min-width: 0;
    max-width: var(--flab-reading-width);
    padding: 6px 0;
    text-align: left;
  }

  .warning button {
    background: var(--flab-panel);
    color: var(--flab-text);
  }
</style>

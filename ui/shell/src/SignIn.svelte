<script lang="ts">
import { inApp } from './app.ts'
import { session } from './session.svelte.ts'

/** `over` means that the page stays below, so nothing on it is lost. */
const { over }: { over: boolean } = $props()

const show = (element: HTMLElement) => element.focus()
</script>

<!-- The desktop app sees by the id `sign-in` whether the page asks somebody to sign in. -->
<main class={{ over }} tabindex="-1" aria-labelledby="sign-in" {@attach show}>
  <div>
    <h1 id="sign-in" class="page-title">Sign in to Flab</h1>
    <p>Run <code>flab</code> in a terminal. It {inApp ? 'signs you in here' : 'opens this page signed in'}.</p>
    {#if session.problem}
      <p class="problem" role="alert">{session.problem}</p>
    {/if}
    <p class="small quiet">
      {#if inApp}
        This window goes on by itself after that.{#if over}{' '}What you wrote stays here until then.{/if}
      {:else}
        This page goes on by itself after that. A link works once, and signs this browser in for 30
        days.{#if over}{' '}What you wrote stays here until then.{/if}
      {/if}
    </p>
  </div>
</main>

<style>
  main {
    display: grid;
    height: 100dvh;
    padding: 20px;
    place-items: center;
    outline: none;
  }

  .over {
    position: fixed;
    z-index: 2;
    inset: 0;
    background: rgb(0 0 0 / 0.4);
  }

  div {
    display: grid;
    gap: 14px;
    max-width: 480px;
    padding: 28px;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-panel);
    background: var(--flab-panel);
  }

  code {
    padding: 2px 7px;
    border-radius: 6px;
    background: var(--flab-code);
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  .problem {
    padding: 8px 14px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }
</style>

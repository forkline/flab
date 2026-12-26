<script lang="ts">
import type { Manifest, Theme } from '@forkline/flab-tool/protocol'
import App from './App.svelte'
import type { FlabApi } from './api.ts'
import SignIn from './SignIn.svelte'
import { session, signIn } from './session.svelte.ts'

interface Props {
  tools: Manifest[]
  api: FlabApi
  firstTheme: Theme
}

const props: Props = $props()

/** Once there was a key, the page stays, also while it has to sign in again. */
let started = $state(session.key !== null)
$effect(() => {
  if (session.key !== null) started = true
})
</script>

<!-- A link that is opened in this same tab only changes what follows the `#`. -->
<svelte:window onhashchange={signIn} />

{#if started}
  <div inert={session.key === null}><App {...props} /></div>
{/if}
{#if session.key === null}
  <SignIn over={started} />
{/if}

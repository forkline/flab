import '@forkline/flab-tool/base.css'
import { fillIn } from '@forkline/flab-tool/engine'
import type { Manifest } from '@forkline/flab-tool/protocol'
import { applyTheme } from '@forkline/flab-tool/theme'
import { mount } from 'svelte'
import type { Source } from './api.ts'
import { createData } from './data.ts'
// Also before anything else: it takes a folder out of the address.
import './opened-folder.svelte.ts'
import { access, signIn } from './session.svelte.ts'
import { chosenTheme } from './settings.svelte.ts'
import { loadTheme } from './themes.ts'

fillIn()

// Before anything else, because the address holds a secret until then.
const signingIn = signIn()

const target = document.body

/** What the page needs before it can show anything. */
async function start() {
  const [tools, theme] = await Promise.all([
    // Without credentials, for the same reason as in `public/here.js`.
    fetch('/tools.json', { credentials: 'omit' }).then(
      (response): Promise<Manifest[]> => response.json(),
    ),
    loadTheme(chosenTheme()),
    signingIn,
  ])
  applyTheme(theme)
  return (source: Source) => ({ tools, api: createData(source), firstTheme: theme })
}

// The scripts are asked for right away, together with this one. Whoever has the port later, when all
// the rest is there, could be another program.

// A build of its own, for tests and for looking at the design. The real page doesn't contain it.
if (import.meta.env.MODE === 'sample') {
  const [props, { default: App }, { sampleSource }] = await Promise.all([
    start(),
    import('./App.svelte'),
    import('./fixtures.ts'),
  ])
  // `?delay=500` makes the sample data answer slowly.
  const delay = Number(new URLSearchParams(location.search).get('delay') ?? 0)
  mount(App, { target, props: { ...props(sampleSource(delay)), sample: true } })
} else {
  const [props, { default: Root }, { coreSource }] = await Promise.all([
    start(),
    import('./Root.svelte'),
    import('./core.ts'),
  ])
  mount(Root, { target, props: props(coreSource(access)) })
}
// It started.
document.getElementById('stuck')?.remove()

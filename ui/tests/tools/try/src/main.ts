import * as library from '@forkline/flab-tool'
import './style.css'

/** Gives the tests the whole library, inside a tool that is as isolated as any other. */
declare global {
  interface Window {
    blocks: typeof library
  }
}

await library.connect()
window.blocks = library
document.body.append('Ready')

/**
 * The suite starts its own links to the programs that cargo built. Another cargo command in the same
 * folder, such as `cargo test`, puts other files under the same names, and for a moment none. A `flab`
 * that was started just then can't find itself, and ends.
 */
import { existsSync, linkSync, mkdirSync, readdirSync, rmSync } from 'node:fs'
import { join } from 'node:path'

export default function programs() {
  const built = process.env.FLAB_TARGET ?? join(import.meta.dirname, '../../target')
  // Tests of the sample data alone need none.
  if (!existsSync(join(built, 'debug/flab'))) return
  const own = join(built, `ui-tests/${process.pid}`)
  const link = (file: string) => linkSync(join(built, file), join(own, file))
  mkdirSync(join(own, 'debug/examples'), { recursive: true })
  link('debug/flab')
  for (const entry of readdirSync(join(built, 'debug/examples'), { withFileTypes: true })) {
    // The others are what cargo notes about them.
    if (entry.isFile() && !entry.name.includes('.')) link(`debug/examples/${entry.name}`)
  }
  process.env.FLAB_TARGET = own
  return () => rmSync(own, { recursive: true, force: true })
}

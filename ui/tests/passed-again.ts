/**
 * On GitHub a test that fails is tried once more (`playwright.config.ts`). One that passes then is
 * said, so that it doesn't go unseen: a warning on the run, a line in the job's summary, and
 * `passed_again` for the step that keeps what the first try saw. Titles and the names of files go in
 * as data only.
 */
import { appendFileSync } from 'node:fs'
import { join, relative } from 'node:path'
import type { FullConfig, Reporter, Suite, TestCase } from '@playwright/test/reporter'

const root = join(import.meta.dirname, '../..')

/** As the message of a workflow command: nothing in it ends the line. */
const message = (text: string) =>
  text.replaceAll('%', '%25').replaceAll('\r', '%0D').replaceAll('\n', '%0A')

/** As a property of one: nor can it end the property or the command. */
const property = (text: string) => message(text).replaceAll(':', '%3A').replaceAll(',', '%2C')

/** As a line inside of `<pre>`, where nothing is read as Markdown. */
const plain = (text: string) =>
  text
    .replace(/[\r\n]+/g, ' ')
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')

export default class PassedAgain implements Reporter {
  private suite: Suite | undefined

  printsToStdio() {
    // The usual reporter prints beside this one.
    return false
  }

  onBegin(_config: FullConfig, suite: Suite) {
    this.suite = suite
  }

  onEnd() {
    const again = this.suite?.allTests().filter((test) => test.outcome() === 'flaky') ?? []
    if (!again.length) return
    const said = again.map((test: TestCase) => {
      const { file, line } = test.location
      // Before the title are the root, the project and the file.
      const [, project = '', , ...titles] = test.titlePath()
      return { file: relative(root, file), line, title: `[${project}] ${titles.join(' › ')}` }
    })
    for (const { file, line, title } of said) {
      const where = `file=${property(file)},line=${line},title=Passed only at the second try`
      process.stdout.write(`\n::warning ${where}::${message(title)}\n`)
    }
    const { GITHUB_STEP_SUMMARY: summary, GITHUB_OUTPUT: output } = process.env
    if (summary) {
      const lines = said.map(({ file, line, title }) => plain(`${file}:${line}  ${title}`))
      appendFileSync(
        summary,
        `### Passed only at the second try\n\n<pre>\n${lines.join('\n')}\n</pre>\n`,
      )
    }
    if (output) appendFileSync(output, 'passed_again=true\n')
  }
}

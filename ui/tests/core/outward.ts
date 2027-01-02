/**
 * From a conversation to a pull request, with a remote that is a folder beside the repository and a
 * `gh` that only stands in. Nothing here leaves the computer.
 */
import { expect, type Page } from '@playwright/test'
import { pressToOpen, slot } from '../flab.ts'
import type { Bench } from './bench.ts'
import { choose, ended, openTalk } from './talking.ts'

const gh = `cd "$HOME/gh" || exit 1
printf '%s\\n' "$*" >> asked
case "$1 $2" in
  "pr list") cat list ;;
  "pr create") cat > body; cp opened list; echo https://github.com/acme/shop/pull/7 ;;
  "pr view") cat view ;;
  "api --hostname=github.com") cat lines ;;
  "run view") cat log ;;
  *) echo "no such command: $*" >&2; exit 1 ;;
esac
`

const onGitHub = 'https://github.com/acme/shop'
const check = (name: string, conclusion: string) => ({
  __typename: 'CheckRun',
  name,
  status: conclusion ? 'COMPLETED' : 'IN_PROGRESS',
  conclusion,
  detailsUrl: `${onGitHub}/actions/runs/1/job/2`,
})
/** What `gh pr view` answers. */
export const view = (
  checks: Record<string, 'FAILURE' | 'SUCCESS' | ''>,
  comments: { login: string; body: string; url?: string }[] = [],
) =>
  JSON.stringify({
    statusCheckRollup: Object.entries(checks).map(([name, how]) => check(name, how)),
    comments: comments.map(({ login, body, url }, at) => ({
      author: { login },
      body,
      createdAt: `2027-01-02T10:0${at}:00Z`,
      url: url ?? `${onGitHub}/pull/7#issuecomment-${at + 1}`,
    })),
    reviews: [],
  })

/** The remote of `shop`. It is on GitHub by its address, which the settings of Git send to a folder. */
export function giveRemote(bench: Bench, where: 'github' | 'elsewhere' = 'github') {
  bench.git('.', 'clone', '--quiet', '--bare', 'shop', 'served.git')
  const address = where === 'github' ? `${onGitHub}.git` : bench.path('served.git')
  bench.git('shop', 'remote', 'add', 'origin', address)
  if (where === 'elsewhere') return
  const settings = `[url "${bench.path('served.git')}"]\ninsteadOf = ${address}\n`
  bench.write('home/gitconfig', settings)
  bench.variables = { ...bench.variables, GIT_CONFIG_GLOBAL: bench.path('home/gitconfig') }
  bench.program('gh', gh)
  const pull = { number: 7, url: `${onGitHub}/pull/7`, title: 'Round once, at the total' }
  const opened = [{ ...pull, state: 'OPEN', isDraft: false, isCrossRepository: false }]
  bench.write('home/gh/opened', JSON.stringify(opened))
  bench.write('home/gh/list', '[]')
  bench.write('home/gh/lines', '[]')
  bench.write('home/gh/log', '')
  bench.write('home/gh/view', view({}))
}

/** The conversation, whose first turn has ended, on the page. */
export async function begin(
  page: Page,
  bench: Bench,
  wish = 'Round once, at the total',
  ...more: string[]
) {
  const about = [wish, '--no-wait', '--product', 'shop', ...more]
  const id: string = (await bench.flab('talk', ...about)).ref.id
  await ended(bench, 1)
  await bench.serve()
  await openTalk(page, bench)
  await choose(page, new RegExp(`^${wish.slice(0, 12)}`))
  return id
}

export const button = (page: Page) => slot(page, 'Conversation').locator('[data-outward]')
export const dialog = (page: Page) =>
  page.getByRole('dialog', { name: /^(Commit and push|Pull request #\d+)$/ })
export const open = (page: Page) => pressToOpen(button(page), dialog(page))
/** One step of the way, with where it goes or why it can't. */
export const way = (page: Page, name: 'Commit' | 'Push' | 'Pull request') =>
  dialog(page).getByRole('radio', { name: new RegExp(`^${name}\\b`) })

/** A button of the dialog counts once it has been there for a moment. */
export async function press(page: Page, name: string) {
  const one = dialog(page).getByRole('button', { name, exact: true })
  await expect(one).not.toHaveAttribute('aria-disabled', 'true')
  await one.click()
}

export const all = 'Commit, push and open a pull request'

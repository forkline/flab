// Prepares a release: the version and the changelog in a commit on a branch `release/v<version>`, a
// pull request for it, and auto-merge. Once it is merged and the checks of `main` passed, the release
// workflow builds and publishes it. See docs/releasing.md.
//
//   just release <version> [--dry-run]     or: node packaging/release.mjs <version> [--dry-run]
//
// --dry-run makes the branch and its commit, and pushes nothing and opens no pull request.

import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { compare, isCandidate, isVersion, manifest, version, versionLine } from './version.mjs'

const root = path.dirname(import.meta.dirname)
const changelog = path.join(root, 'CHANGELOG.md')

/** Says why there is no release, and ends. */
function refuse(why) {
  console.error(why)
  process.exit(1)
}

/** Runs a command in the repository and gives what it wrote. */
function run(command, ...args) {
  return execFileSync(command, args, {
    cwd: root,
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'inherit'],
  }).trim()
}

/** The part of the changelog about `x.y.z`, which its candidates share: from its heading on. */
function part(text, release) {
  const at = text.split(/^(?=## )/m)
  return at.find((it) => it.startsWith(`## ${release}\n`))
}

/** The part with what it says about its release brought up to date. */
function upToDate(found, next) {
  const state = isCandidate(next)
    ? `Not released yet. It is tried first as release candidates, of which ${next} is the newest.`
    : `Released on ${new Intl.DateTimeFormat('en-GB', { dateStyle: 'long' }).format(new Date())}.`
  const [heading, ...rest] = found.split('\n\n')
  if (rest[0]?.startsWith('Not released yet')) rest.shift()
  return [heading, state, ...rest].join('\n\n')
}

const { values, positionals } = parseArgs({
  options: { 'dry-run': { type: 'boolean' } },
  allowPositionals: true,
})
const [next] = positionals
const dryRun = values['dry-run']
if (positionals.length !== 1) refuse('usage: just release <version> [--dry-run]')
if (!isVersion(next)) refuse(`${next} isn't a version such as 0.2.0 or 0.2.0-rc.1`)

const tag = `v${next}`
const branch = `release/${tag}`
const release = next.split('-')[0]

if (run('git', 'status', '--porcelain')) refuse('the tree has changes: commit or remove them first')
run('git', 'fetch', '--quiet', 'origin', 'main')
if (run('git', 'rev-parse', 'HEAD') !== run('git', 'rev-parse', 'FETCH_HEAD')) {
  refuse(
    "HEAD isn't origin/main: a release starts from what is there, `git switch main && git pull`",
  )
}
const tags = run('git', 'ls-remote', '--tags', '--refs', 'origin', 'v*')
  .split('\n')
  .map((line) => line.split('refs/tags/v')[1])
  .filter((it) => it && isVersion(it))
if (tags.includes(next) || run('git', 'tag', '--list', tag))
  refuse(`the tag ${tag} is there already`)
const before = version()
const newest = [before, ...tags].sort(compare).at(-1)
if (compare(next, newest) <= 0) refuse(`${next} isn't newer than ${newest}`)
if (run('git', 'branch', '--list', branch)) {
  refuse(`the branch ${branch} is there already: \`git branch -D ${branch}\` removes it`)
}
if (run('git', 'ls-remote', '--heads', 'origin', branch)) {
  refuse(`origin has the branch ${branch} already: is there a pull request for it?`)
}
const text = fs.readFileSync(changelog, 'utf8')
const found = part(text, release)
if (!found || !/^- /m.test(found)) {
  refuse(`CHANGELOG.md says nothing under "## ${release}": write there what changed, and merge it`)
}
if (!dryRun) run('gh', 'auth', 'status')

const from = run('git', 'rev-parse', '--abbrev-ref', 'HEAD')

/** Goes back to where this started. */
function goBack() {
  if (from === 'HEAD') run('git', 'switch', '--quiet', '--detach', 'FETCH_HEAD')
  else run('git', 'switch', '--quiet', from)
}

run('git', 'switch', '--quiet', '--create', branch)
try {
  const toml = fs.readFileSync(manifest, 'utf8')
  fs.writeFileSync(manifest, toml.replace(versionLine, `$1${next}"`))
  run('cargo', 'update', '--quiet', '--workspace')
  // Only the versions of the workspace's own packages: a release brings no other dependency.
  const other = run('git', 'diff', '--unified=0', '--', 'Cargo.lock')
    .split('\n')
    .filter((line) => /^[+-](?![+-])/.test(line))
    .filter((line) => line !== `-version = "${before}"` && line !== `+version = "${next}"`)
  if (other.length) {
    throw new Error(`cargo would change more in Cargo.lock than the versions:\n${other.join('\n')}`)
  }
  const updated = upToDate(found, next)
  fs.writeFileSync(
    changelog,
    text.replace(found, () => updated),
  )
  const files = ['Cargo.toml', 'Cargo.lock', 'CHANGELOG.md']
  run('git', 'commit', '--quiet', '--message', `Release ${next}`, '--', ...files)
} catch (error) {
  // Leaves the tree as it was. It had no changes of its own.
  run('git', 'reset', '--quiet', '--hard')
  goBack()
  run('git', 'branch', '--quiet', '-D', branch)
  refuse(error.message)
}

const body = `${part(fs.readFileSync(changelog, 'utf8'), release).trim()}\n`
if (dryRun) {
  console.log(run('git', 'show', '--stat', '--format=%s', 'HEAD'))
  console.log(`\nThe pull request would say:\n\n${body}`)
  goBack()
  console.log(
    `Nothing was pushed. \`git show ${branch}\` shows the commit, \`git branch -D ${branch}\` removes it.`,
  )
  process.exit()
}

try {
  run('git', 'push', '--quiet', '--set-upstream', 'origin', branch)
  const create = ['pr', 'create', '--base', 'main', '--head', branch, '--title', `Release ${next}`]
  // The changelog's part is the text of the pull request, read from the standard input.
  execFileSync('gh', [...create, '--body-file', '-'], {
    cwd: root,
    input: body,
    stdio: ['pipe', 'inherit', 'inherit'],
  })
  run('gh', 'pr', 'merge', branch, '--auto', '--merge')
  console.log(
    `It merges once its checks passed. The release then starts by itself when those of main did.`,
  )
} catch {
  console.error(
    `\nStopped after the commit on ${branch}. Do what is left by hand:\n` +
      `  git push -u origin ${branch}\n` +
      `  gh pr create --base main --head ${branch} --title "Release ${next}" --fill\n` +
      `  gh pr merge ${branch} --auto --merge`,
  )
  process.exitCode = 1
} finally {
  goBack()
}

// What the release workflow asks npm about the packages, for the version of Cargo.toml.
//
//   node packaging/registry.mjs same-commit <commit>   fails if a package of this version is on npm,
//                                                      built from another commit
//   node packaging/registry.mjs tag <package>          the dist-tag to publish it with
//   node packaging/registry.mjs latest [--dry-run]     moves `latest` of @forkline/flab, if it should

import { execFileSync } from 'node:child_process'
import { setTimeout as sleep } from 'node:timers/promises'
import { compare, isCandidate, version } from './version.mjs'

const REGISTRY = 'https://registry.npmjs.org'
export const PACKAGES = ['flab-linux-x64-gnu', 'flab-linux-arm64-gnu', 'flab'].map(
  (name) => `@forkline/${name}`,
)

/** The JSON at an address, or nothing if there is nothing there. */
async function get(address) {
  const answer = await fetch(address, { headers: { 'cache-control': 'no-cache' } })
  if (answer.status === 404) return undefined
  if (!answer.ok) throw new Error(`${address} answered ${answer.status}`)
  return answer.json()
}

/** What npm has of a package: no versions and no tags, if it has none of it. */
async function packument(name) {
  const found = await get(`${REGISTRY}/${name.replace('/', '%2f')}`)
  return { versions: found?.versions ?? {}, tags: found?.['dist-tags'] ?? {} }
}

/** The commit that a published version was built from, as its provenance says. */
async function commitOf(published) {
  const address = published.dist?.attestations?.url
  const { attestations = [] } = (address && (await get(address))) || {}
  const provenance = attestations.find((it) =>
    it.predicateType.startsWith('https://slsa.dev/provenance'),
  )
  if (!provenance) return undefined
  const said = JSON.parse(Buffer.from(provenance.bundle.dsseEnvelope.payload, 'base64'))
  return said.predicate.buildDefinition.resolvedDependencies[0].digest.gitCommit
}

/** One version is one commit: a release never mixes packages of two. */
async function sameCommit(commit) {
  if (!/^[0-9a-f]{40}$/.test(commit ?? '')) throw new Error(`not a commit: ${commit}`)
  const at = version()
  for (const name of PACKAGES) {
    const published = (await packument(name)).versions[at]
    if (!published) continue
    const from = await commitOf(published)
    if (from !== commit) {
      throw new Error(
        `${name}@${at} is on npm already, ${from ? `built from ${from}` : 'without provenance'}, ` +
          `and this run builds ${commit}. If a release of that commit stopped half-way, choose ` +
          `"Re-run failed jobs" on its run. Otherwise release the next version.`,
      )
    }
    console.log(`${name}@${at} is on npm, built from this commit`)
  }
}

/** `latest` and `next` never go back to an older version: an old run that is repeated gets `older`. */
async function tagFor(name) {
  const at = version()
  const tag = isCandidate(at) ? 'next' : 'latest'
  const current = (await packument(name)).tags[tag]
  return current && compare(current, at) > 0 ? 'older' : tag
}

/**
 * A stable version goes to `latest`. Until there is one, the newest candidate does, so that
 * `npm install -g @forkline/flab` gives it.
 */
async function latest(dryRun) {
  const name = '@forkline/flab'
  const at = version()
  let known = await packument(name)
  // It was published a moment ago.
  for (let tries = 0; !known.versions[at] && !dryRun && tries < 30; tries++) {
    await sleep(10_000)
    known = await packument(name)
  }
  if (!known.versions[at] && !dryRun) throw new Error(`${name}@${at} can't be seen on npm`)
  const current = known.tags.latest
  const stable = Object.keys(known.versions).some((it) => !isCandidate(it))
  if (isCandidate(at) && stable) {
    console.log(`latest stays at ${current}: a stable version is on npm, and ${at} is a candidate`)
    return
  }
  if (current === at) {
    console.log(`latest is ${at} already`)
    return
  }
  if (current && compare(current, at) > 0) {
    console.log(`latest stays at ${current}, which is newer than ${at}`)
    return
  }
  const args = ['dist-tag', 'add', `${name}@${at}`, 'latest']
  if (dryRun) {
    console.log(`npm ${args.join(' ')}   (latest is ${current ?? 'not set'})`)
    return
  }
  // Trusted publishing takes dist-tags since npm 11.21.0, and 12.2.0 of the 12 line.
  const npm = execFileSync('npm', ['--version'], { encoding: 'utf8' }).trim()
  if (compare(npm, npm.startsWith('12.') ? '12.2.0' : '11.21.0') < 0) {
    throw new Error(`npm ${npm} can't set a dist-tag with trusted publishing: it needs 11.21.0`)
  }
  try {
    execFileSync('npm', args, { stdio: 'inherit' })
  } catch {
    throw new Error(
      `npm refused to move latest of ${name} to ${at}. The packages are published.\n` +
        `Switch this on once: npmjs.com, ${name}, Settings, Trusted publishing, the publisher with ` +
        `release.yml: "Allow npm dist-tag". Then choose "Re-run failed jobs".\n` +
        `Or move it yourself: npm login && npm ${args.join(' ')}`,
    )
  }
}

if (process.argv[1] === import.meta.filename) {
  const [command, argument] = process.argv.slice(2)
  try {
    if (command === 'same-commit') await sameCommit(argument)
    else if (command === 'tag' && PACKAGES.includes(argument)) console.log(await tagFor(argument))
    else if (command === 'latest') await latest(argument === '--dry-run')
    else
      throw new Error(
        'usage: node packaging/registry.mjs same-commit <commit> | tag <package> | latest [--dry-run]',
      )
  } catch (error) {
    console.error(error.message)
    process.exitCode = 1
  }
}

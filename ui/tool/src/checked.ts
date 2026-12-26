/** A pull request from elsewhere and what your own checks said about it. */

import type { RunSummary } from './model.ts'

/**
 * What a ticket says about the checks that were run here. It says “here”, so that nobody takes it for
 * the checks on GitHub.
 */
export const checkedHere: Record<string, string> = {
  passed: 'Checks passed here',
  failed: 'Checks failed here',
  unknown: 'Checks here: not known',
  older: 'Checked an older version here',
}

/** A run that only ran checks, with no agent. */
export const isOnlyChecks = ({ of, factory }: Pick<RunSummary, 'of' | 'factory'>) =>
  !!of && !!factory?.startsWith('flab/check@')

/** The word for how a run is. One that only checked says what the checks said, and no more. */
export function stateWord(run: RunSummary): string {
  const { state, result, checked_here } = run
  if (result !== 'succeeded' || !isOnlyChecks(run)) return result ?? state
  return checked_here === 'passed' ? 'checks passed' : 'checks not known'
}

/** An open pull request that Flab can fetch: one of GitHub or Forgejo. */
export const isPullRequest = ({ type, url, state }: object & Record<string, unknown>) =>
  type === 'change' && state === 'open' && repositoryOf(url) !== undefined

/** The address of the repository of a pull request, as in `product.yaml`. */
export function repositoryOf(url: unknown) {
  const found = /^https?:\/\/(?:[^/@]*@)?([^/]+)\/(.+?)\/pulls?\/\d+\/?$/.exec(String(url))
  return found ? `${found[1]?.replace(/:443$/, '')}/${found[2]}` : undefined
}

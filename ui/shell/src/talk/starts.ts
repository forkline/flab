/** What a repository starts or uses by itself, for the engines that somebody can choose. */
import type { EngineAbout, RepositoryStarts, Where } from './source.ts'

/** Those that can be started here, and for which Flab can look in a repository. */
const lookedFor = (about: Record<string, EngineAbout>) =>
  Object.values(about).filter((one) => one.looks_in_repository && !one.missing)

export const canLook = (about: Record<string, EngineAbout>) => lookedFor(about).length > 0

/** What it starts with this engine. */
export const startsOf = (
  where: Where | undefined,
  engine: EngineAbout | undefined,
): RepositoryStarts | undefined =>
  engine?.looks_in_repository ? where?.starts?.find(({ kind }) => kind === engine.kind) : undefined

/** What it starts with any of them, where a worker can be each. */
export const startsOfAny = (where: Where | undefined, about: Record<string, EngineAbout>) =>
  (where?.starts ?? []).filter(({ kind }) => lookedFor(about).some((one) => one.kind === kind))

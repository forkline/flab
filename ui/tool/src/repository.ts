/**
 * What is in one repository, for a tool that follows the one that the person chose. Flab's core
 * reads addresses and gives them in one form, so here only capital and small letters can differ.
 */
import type { Facts } from './attention.ts'

/**
 * Whether a thing is in the repository with this address. Without one, everything is: `null` is how
 * an input says all, and `undefined` is what `inputs.repository?.id` then gives.
 */
export function isIn(
  thing: { repository?: readonly string[] | null },
  address: string | null | undefined,
) {
  if (address === undefined || address === null) return true
  const wanted = address.toLowerCase()
  return thing.repository?.some((one) => one.toLowerCase() === wanted) ?? false
}

/** Only what is in this repository. What doesn't say where it is isn't there. */
export function factsIn(facts: Facts, address: string | null | undefined): Facts {
  if (address === undefined || address === null) return facts
  const within = <T extends { repository?: readonly string[] | null }>(all?: readonly T[]) =>
    all?.filter((one) => isIn(one, address))
  return {
    ...facts,
    works: within(facts.works),
    runs: within(facts.runs),
    conversations: within(facts.conversations),
    tickets: within(facts.tickets),
    agents: facts.agents?.map((one) => ({ ...one, agents: within(one.agents) })),
  }
}

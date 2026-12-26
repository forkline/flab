/** A conversation that goes on elsewhere, on a service that a connection talks to. */
import type { Ref } from '@forkline/flab-tool'

/** The first word of the name of a draft to elsewhere, which no id of a conversation here is. */
export const elsewhere = 'there'

export const isThere = ({ connection }: Ref) => connection !== 'local'

/** Where its draft and its place are kept, so that no id there passes for one here. */
export const draftOf = ({ connection, id }: Ref) => `${elsewhere} ${connection} ${id}`

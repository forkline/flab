import type { Ref } from '@forkline/flab-tool'
import {
  type ActionValues,
  type FromTool,
  mostOfAnError,
  mostOfAPart,
  type Part,
} from '@forkline/flab-tool/protocol'

const maxText = 1_000
const maxAddress = 10_000
const maxJson = 1_000_000
/** The core takes a little less, and explains it. */
const maxData = 300_000
const maxQuery = 10_000
/** Of the core's words for how far something went. */
const maxPlace = 10_000
/** For what a person writes in an answer. */
const maxValue = 100_000

/** Copies the fields we know from an untrusted message. Returns undefined if any is wrong. */
export function parseMessage(data: unknown): FromTool | undefined {
  if (!isObject(data)) return
  if (
    data.type === 'alive' ||
    data.type === 'commands' ||
    data.type === 'terminal' ||
    data.type === 'finds' ||
    data.type === 'goes-on'
  )
    return { type: data.type }
  if (data.type === 'new-work') {
    if (data.below === undefined) return { type: data.type }
    const below = parseRef(data.below)
    return below && { type: data.type, below }
  }
  if (data.type === 'failed') {
    const { type, message, stack } = data
    return isText(message, mostOfAnError.message) && isText(stack, mostOfAnError.stack)
      ? { type, message, stack }
      : undefined
  }
  if (data.type === 'pointed') {
    const part = data.part === null ? null : parsePart(data.part)
    return part === undefined ? undefined : { type: data.type, part }
  }
  if (data.type === 'height') {
    const { type, height } = data
    return isNumber(height) && height >= 0 ? { type, height } : undefined
  }
  const { id, type } = data
  if (!isNumber(id)) return
  if (type === 'stop' || type === 'got') return { type, id }
  switch (type) {
    case 'read': {
      const ref = parseRef(data.ref)
      const { input, binding, offset } = data
      if (!ref || !isNumber(binding) || !isMissingOr(input, isText)) return
      if (!isMissingOr(offset, isNumber) || (offset ?? 0) < 0) return
      return {
        type,
        id,
        binding,
        ref,
        ...(input !== undefined && { input }),
        ...(offset !== undefined && { offset }),
      }
    }
    case 'entries': {
      const ref = parseRef(data.ref)
      const { input, binding, before, limit, agent } = data
      if (!ref || !isText(input) || !isNumber(binding)) return
      if (!isMissingOr(before, isNumber) || !isMissingOr(limit, isNumber)) return
      if (!isMissingOr(agent, isText)) return
      return {
        type,
        id,
        input,
        binding,
        ref,
        ...(before !== undefined && { before }),
        ...(limit !== undefined && { limit }),
        ...(agent !== undefined && { agent }),
      }
    }
    case 'follow': {
      const ref = parseRef(data.ref)
      const { input, binding, after, agent } = data
      if (!ref || !isText(input) || !isNumber(binding) || !isText(after, maxPlace)) return
      if (!isMissingOr(agent, isText)) return
      const wanted = { type, id, input, binding, ref, after }
      return agent === undefined ? wanted : { ...wanted, agent }
    }
    case 'picture': {
      const ref = parseRef(data.ref)
      const { input, binding, picture } = data
      return ref && isText(input) && isNumber(binding) && isText(picture)
        ? { type, id, input, binding, ref, picture }
        : undefined
    }
    case 'changes': {
      const ref = parseRef(data.ref)
      const { input, binding, turn } = data
      if (!ref || !isText(input) || !isNumber(binding)) return
      if (turn === undefined) return { type, id, input, binding, ref }
      return isNumber(turn) ? { type, id, input, binding, ref, turn } : undefined
    }
    case 'list': {
      const of = data.of === null ? null : parseRef(data.of)
      const { binding, kind } = data
      return of !== undefined && isNumber(binding) && isText(kind)
        ? { type, id, binding, kind, of }
        : undefined
    }
    case 'history': {
      const ref = parseRef(data.ref)
      const { binding } = data
      return ref && isNumber(binding) ? { type, id, binding, ref } : undefined
    }
    case 'notes': {
      const ref = parseRef(data.ref)
      const { binding, before } = data
      if (!ref || !isNumber(binding)) return
      if (before === undefined) return { type, id, binding, ref }
      return isNumber(before) ? { type, id, binding, ref, before } : undefined
    }
    case 'show': {
      const ref = parseRef(data.ref)
      if (!ref) return
      const { file } = data.ref as Record<string, unknown>
      if (file === undefined) return { type, id, ref }
      return isText(file, 4_096) ? { type, id, ref: { ...ref, file } } : undefined
    }
    case 'query': {
      const { binding, json } = data
      return isNumber(binding) && isText(json, maxQuery) ? { type, id, binding, json } : undefined
    }
    case 'select': {
      const ref = data.ref === null ? null : parseRef(data.ref)
      return ref !== undefined && isText(data.name) ? { type, id, name: data.name, ref } : undefined
    }
    case 'choose': {
      const ref = data.ref === null ? null : parseRef(data.ref)
      return ref !== undefined && isText(data.input)
        ? { type, id, input: data.input, ref }
        : undefined
    }
    case 'act': {
      const target = parseRef(data.target)
      if (!target || !isText(data.action)) return
      if (data.values === undefined) return { type, id, action: data.action, target }
      const values = parseValues(data.values)
      return values && { type, id, action: data.action, target, values }
    }
    case 'create': {
      const { kind, json, as } = data
      if (!isText(kind) || !isText(json, maxData)) return
      if (as === undefined) return { type, id, kind, json }
      return isText(as) ? { type, id, kind, json, as } : undefined
    }
    case 'change': {
      const ref = parseRef(data.ref)
      const { revision, json } = data
      return ref && isNumber(revision) && isText(json, maxData)
        ? { type, id, ref, revision, json }
        : undefined
    }
    case 'remove': {
      const ref = parseRef(data.ref)
      return ref && isNumber(data.revision) ? { type, id, ref, revision: data.revision } : undefined
    }
    case 'publish': {
      const about = parseRef(data.about)
      const { event, json } = data
      return about && isText(event) && isText(json, maxData)
        ? { type, id, event, about, json }
        : undefined
    }
    case 'events':
      return data.name === null || isText(data.name) ? { type, id, name: data.name } : undefined
    case 'describe':
      return isText(data.kind) ? { type, id, kind: data.kind } : undefined
    case 'run': {
      const values = parseValues(data.values)
      const { command, binding, follow } = data
      if (!values || !isText(command)) return
      const wanted = { type, id, command, values, ...(follow === true && { follow }) }
      if (binding === undefined) return wanted
      return isNumber(binding) ? { ...wanted, binding } : undefined
    }
    case 'open':
      return isText(data.address, maxAddress) ? { type, id, address: data.address } : undefined
    case 'load':
      return isText(data.key) ? { type, id, key: data.key } : undefined
    case 'save':
      return isText(data.key) && isText(data.json, maxJson)
        ? { type, id, key: data.key, json: data.json }
        : undefined
  }
}

function parseRef(value: unknown): Ref | undefined {
  if (!isObject(value)) return
  const { connection, kind, id, revision } = value
  if (!isText(connection) || !isText(kind) || !isText(id)) return
  if (revision === undefined) return { connection, kind, id }
  return isText(revision) ? { connection, kind, id, revision } : undefined
}

function parsePart(value: unknown): Part | undefined {
  if (!isObject(value)) return
  const { what, isBlock, label, text, stack } = value
  if (!isText(what, mostOfAPart.what) || !isText(label, mostOfAPart.label)) return
  if (!isText(text, mostOfAPart.text) || !isText(stack, mostOfAPart.stack)) return
  return { what, isBlock: isBlock === true, label, text, stack }
}

function parseValues(value: unknown): ActionValues | undefined {
  if (!isObject(value)) return
  const values: ActionValues = {}
  for (const [name, one] of Object.entries(value)) {
    if (one === undefined) continue
    if (!isNumber(one) && !isText(one, maxValue)) return
    values[name] = one
  }
  return values
}

const isObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null
const isNumber = (value: unknown): value is number => Number.isSafeInteger(value)
const isMissingOr = <T>(
  value: unknown,
  is: (value: unknown) => value is T,
): value is T | undefined => value === undefined || is(value)
const isText = (value: unknown, max = maxText): value is string =>
  typeof value === 'string' && value.length <= max

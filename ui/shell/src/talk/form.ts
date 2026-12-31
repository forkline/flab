/** The fields of a question from an engine, as ACP writes them. All words in it are the engine's. */

type Fields = Record<string, unknown>

export interface Choice {
  value: string
  title: string
  /** What the engine says about it. */
  about?: string
  /** The name says something else than what the engine gets. */
  sends?: string
}

export interface Field {
  name: string
  title: string
  about?: string
  type: 'text' | 'number' | 'integer' | 'yes-no' | 'one' | 'several'
  choices: Choice[]
  isRequired: boolean
  /** Such as "3 to 20 characters". */
  limits?: string
  first: Value
  /** It is for other words than the choices of the field with this name. */
  ownOf?: string
}

/** What is in a field: a text, whether it is ticked, or the ticked choices. */
export type Value = string | boolean | string[]

const fieldsOf = (value: unknown): Fields =>
  typeof value === 'object' && value !== null && !Array.isArray(value) ? (value as Fields) : {}
const isText = (value: unknown): value is string => typeof value === 'string'
const textOr = (value: unknown, other: string) => (isText(value) && value ? value : other)

function choicesOf({ enum: names, oneOf, anyOf }: Fields): Choice[] {
  if (Array.isArray(names)) return names.filter(isText).map((value) => ({ value, title: value }))
  const choiceOf = (value: string, title: string): Choice => {
    if (title === value) return { value, title }
    // As Claude Code’s questions come: the name, and then what it means.
    if (title.startsWith(`${value}: `)) {
      return { value, title: value, about: title.slice(value.length + 2) }
    }
    return { value, title, sends: value }
  }
  const titled = Array.isArray(oneOf) ? oneOf : Array.isArray(anyOf) ? anyOf : []
  return titled
    .map(fieldsOf)
    .flatMap(({ const: value, title }) =>
      isText(value) ? choiceOf(value, textOr(title, value)) : [],
    )
}

function limitsOf(least: unknown, most: unknown, what: string) {
  const [from, to] = [least, most].map((limit) => (typeof limit === 'number' ? limit : undefined))
  if (from !== undefined && to !== undefined) return `${from} to ${to}${what}`
  if (from !== undefined && from > 0) return `At least ${from}${what}`
  if (to !== undefined) return `At most ${to}${what}`
}

export function formOf(request: unknown) {
  const { message, requestedSchema } = fieldsOf(request)
  const { properties, required } = fieldsOf(requestedSchema)
  const needed = Array.isArray(required) ? required : []
  const fields = Object.entries(fieldsOf(properties)).map(([name, value]): Field => {
    const field = fieldsOf(value)
    const { type, title, description, _meta: meta } = field
    const ownOf = fieldsOf(meta)['flab/own_words']
    const isList = type === 'array'
    const choices = choicesOf(isList ? fieldsOf(field.items) : field)
    const limits = isList
      ? limitsOf(field.minItems, field.maxItems, ' of them')
      : type === 'string'
        ? limitsOf(field.minLength, field.maxLength, ' characters')
        : limitsOf(field.minimum, field.maximum, '')
    const kind = isList
      ? 'several'
      : type === 'boolean'
        ? 'yes-no'
        : type === 'number' || type === 'integer'
          ? type
          : choices.length
            ? 'one'
            : 'text'
    return {
      name,
      title: textOr(title, name),
      ...(isText(description) && description && { about: description }),
      type: kind,
      choices,
      isRequired: needed.includes(name),
      ...(limits && { limits }),
      first: firstOf(kind, field.default),
      ...(kind === 'text' && isText(ownOf) && ownOf && { ownOf }),
    }
  })
  const questions = fields.filter(({ ownOf }) => !ownOf)
  const only = questions.length === 1 ? questions[0] : undefined
  return {
    message: isText(message) ? message : '',
    fields,
    /** The one thing that it asks. The message above it is its question then. */
    only,
    /** The field for other words than its choices, which the person writes where they write anyway. */
    own: only && fields.find(({ ownOf }) => ownOf === only.name)?.name,
  }
}

/** What was given so far, as the page keeps it. */
export function keptOf(json: string | undefined): Record<string, Value> {
  try {
    return JSON.parse(json || '{}')
  } catch {
    return {}
  }
}

/** Own words stand instead of one choice, and beside several. */
export function withOwn(form: ReturnType<typeof formOf>, kept: string | undefined, words: string) {
  const values: Record<string, unknown> = {}
  if (form.only?.type === 'several') {
    const ticked = keptOf(kept)[form.only.name] ?? form.only.first
    if (Array.isArray(ticked) && ticked.length > 0) values[form.only.name] = ticked
  }
  if (form.own) values[form.own] = words
  return values
}

function firstOf(type: Field['type'], value: unknown): Value {
  if (type === 'several') return Array.isArray(value) ? value.filter(isText) : []
  if (type === 'yes-no') return value === true
  return isText(value) || typeof value === 'number' ? String(value) : ''
}

/** What the engine gets. A field without an answer isn't in there. Or the first one that needs one. */
export function valuesOf(fields: readonly Field[], given: Record<string, Value>) {
  const values: Record<string, unknown> = {}
  for (const { name, title, type, isRequired, first } of fields) {
    const value = given[name] ?? first
    if (type === 'yes-no') values[name] = value === true
    else if (Array.isArray(value)) {
      if (value.length > 0) values[name] = value
      else if (isRequired) return { missing: title, name }
    } else if (String(value).trim() === '') {
      if (isRequired) return { missing: title, name }
    } else if (type === 'number' || type === 'integer') {
      const number = Number(String(value).trim().replace(',', '.'))
      const isRight = type === 'integer' ? Number.isInteger(number) : Number.isFinite(number)
      if (!isRight) return { wrong: title, name }
      values[name] = number
    } else values[name] = value
  }
  return { values }
}

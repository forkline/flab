import type { MarkedToken, Tokens } from 'marked'

export interface CodeBlock {
  /** The first word after the fence, such as `flab`. Empty without one. */
  language: string
  source: string
  /** Its fence is closed. */
  isWhole: boolean
  /** How many of the same language come before it. */
  index: number
}

/** The first word after the fence, or nothing. */
export const languageOf = ({ lang }: Tokens.Code) => lang?.trim().split(/\s+/)[0] ?? ''

/** Fenced code, with what `onCode` needs to know about it. */
export function fenced(token: MarkedToken, languages: Map<string, number>): CodeBlock | undefined {
  if (token.type !== 'code') return
  const fence = /^ {0,3}(`{3,}|~{3,})/.exec(token.raw)?.[1]
  if (!fence) return
  const language = languageOf(token)
  const index = languages.get(language) ?? 0
  languages.set(language, index + 1)
  const last = token.raw.trimEnd().split('\n')
  const end = new RegExp(`^ {0,3}${fence[0]}{${fence.length},}[ \t]*$`)
  const isWhole = last.length > 1 && end.test(last.at(-1) as string)
  return { language, source: token.text, isWhole, index }
}

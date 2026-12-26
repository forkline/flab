/** The `flab` blocks of a whole answer, found the way Flab finds them when it draws it. */
import { Lexer, type MarkedToken } from 'marked'
import { type CodeBlock, fenced } from '../blocks/fenced.ts'

export function blocksOf(answer: string): CodeBlock[] {
  const languages = new Map<string, number>()
  return Lexer.lex(answer).flatMap((token) => {
    const code = fenced(token as MarkedToken, languages)
    return code?.language === 'flab' ? [code] : []
  })
}

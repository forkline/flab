/** Words with what is between single backticks as code. */
import { make } from '../blocks/dom.ts'

export function coded<T extends HTMLElement>(element: T, words: string) {
  words.split(/`([^`]+)`/).forEach((piece, index) => {
    element.append(index % 2 ? make('code', '', piece) : piece)
  })
  return element
}

/**
 * What a link says of where it leads: one rule for every page that makes a link of what somebody
 * else wrote, such as an answer of an agent or what a connector says to do.
 */

/** What opens from a link in a tool. An answer has addresses of mail besides. */
export const web = ['http:', 'https:']

/** Whether the words say the address, so that a person who reads them knows where a press leads. */
export function saysTarget(words: string, target: string) {
  const plain = (text: string) => text.replace(/^mailto:/, '').replace(/\/$/, '')
  return plain(words) === plain(target)
}

/**
 * The host of an address with a name or a password before it, which reads like the host:
 * `http://localhost@example.org` leads to `example.org`.
 */
export const hostBehindName = ({ username, password, host }: URL) =>
  username || password ? host : undefined

/**
 * The address, if the browser may open it from a link by itself, where nothing asks first: one of
 * the web, without a name before its host.
 */
export function openedByItself(address: string | undefined): URL | undefined {
  const url = URL.parse(address ?? '')
  return url && web.includes(url.protocol) && hostBehindName(url) === undefined ? url : undefined
}

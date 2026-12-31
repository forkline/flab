/**
 * What a link says of where it leads: one rule for every page that makes a link of what somebody
 * else wrote, such as an answer of an agent or what a connector says to do.
 */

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

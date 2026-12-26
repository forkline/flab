/**
 * What is on its way to Flab. A page that goes away takes it along, so the browser is to ask before
 * it leaves while there is something.
 */
let onTheWay = 0

export const isOnTheWay = () => onTheWay > 0

export async function counted<T>(sent: Promise<T>): Promise<T> {
  onTheWay++
  try {
    return await sent
  } finally {
    onTheWay--
  }
}

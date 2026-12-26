import { readWhen, type Values, type Work } from '@forkline/flab-tool'

/** What the fields say about an item. */
export function valuesOf(work: Work): Values {
  const waits = work.waiting_for
  return {
    text: work.text,
    next_step: work.next_step ?? '',
    waiting_type: waits?.type ?? '',
    waiting_for: !waits
      ? ''
      : waits.type === 'date'
        ? dateOf(waits.date)
        : waits.type === 'text'
          ? waits.text
          : waits.name,
    look_again: work.look_again ? dateOf(work.look_again) : '',
    product: work.product ?? '',
    part_of: work.part_of ?? '',
  }
}

/** As a person can write it, for where they are. It's only sent if they change it. */
function dateOf(text: string) {
  const when = readWhen(text)
  if (!when || when.isDay) return text
  const at = new Date(when.start)
  const two = (number: number) => String(number).padStart(2, '0')
  const day = `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}`
  return `${day} at ${two(at.getHours())}:${two(at.getMinutes())}`
}

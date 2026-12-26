import { access, session } from './session.svelte.ts'

/**
 * Goes to the recovery screen, signed in. A pass of this page goes in a form, never in an address,
 * and only to Flab. `fields` say which screen, such as
 * `{ do: 'extension', kind: 'tool', name: 'notes' }`.
 */
export async function openRecovery(fields: Record<string, string> = {}) {
  const { key } = session
  if (key === null) return
  const flab = await askFlab(key)
  if (flab.is === 'unknown') access.refused(key)
  // If it's gone, the page says so already.
  if (flab.is !== 'here') return
  const form = document.createElement('form')
  form.method = 'post'
  form.action = '/recovery'
  for (const [name, value] of Object.entries({ page_key: flab.pass, ...fields })) {
    const field = document.createElement('input')
    field.type = 'hidden'
    field.name = name
    field.value = value
    form.append(field)
  }
  document.body.append(form)
  form.submit()
}

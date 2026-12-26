/** `metadata.createdAt` becomes "Created at". */
export function titleOf(field: string) {
  const last = field.split('.').at(-1) ?? field
  const words = last
    .replace(/[_-]+/g, ' ')
    .replace(/([a-z\d])([A-Z])/g, (_, end, start) => `${end} ${start.toLowerCase()}`)
    .trim()
  return words.charAt(0).toUpperCase() + words.slice(1)
}

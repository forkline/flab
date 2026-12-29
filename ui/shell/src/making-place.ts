/** Where a tool is made by talking, in the address after `#tools/`. */
export const makes = ([page, name]: readonly string[]) =>
  page === 'make' ? Boolean(name) : page === 'change' ? Boolean(name) : page === 'ask' && !name

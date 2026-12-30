/**
 * For tests of Flab's page without a browser: it looks once at which one it is in. In one that lets a
 * frame take the keyboard at any time, no press in a preview is certain.
 */
Object.defineProperty(globalThis, 'navigator', {
  configurable: true,
  value: {
    userAgent: 'Chromium',
    userAgentData: { brands: [{ brand: 'Chromium', version: '161' }] },
  },
})

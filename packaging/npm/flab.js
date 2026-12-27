#!/usr/bin/env node
'use strict'

// Becomes the program of this system, which comes in a package of its own, with its window beside it. No second process stays,
// so signals, the terminal and the exit code are those of `flab` itself.

const fs = require('node:fs')

const PACKAGES = {
  'linux x64': '@forkline/flab-linux-x64-gnu',
  'linux arm64': '@forkline/flab-linux-arm64-gnu',
}

function fail(message) {
  console.error(`flab: ${message}`)
  process.exit(1)
}

const name = PACKAGES[`${process.platform} ${process.arch}`]
if (!name) {
  fail(
    `there is no Flab for ${process.platform} on ${process.arch} yet. It runs on Linux with x64 or ` +
      'arm64. macOS and Windows come later. On Windows you can use it in WSL.',
  )
}
// Without this, the report would also ask about the network, which can take long.
if (process.report) process.report.excludeNetwork = true
if (!process.report?.getReport().header.glibcVersionRuntime) {
  fail(
    'there is no Flab yet for Linux with musl, such as Alpine. It runs on Linux with glibc, such ' +
      'as Debian, Ubuntu or Fedora.',
  )
}
if (typeof process.execve !== 'function') {
  fail(`Node ${process.versions.node} is too old. This needs Node 22.15 or newer.`)
}
let program
try {
  program = require.resolve(`${name}/bin/flab`)
  fs.accessSync(program, fs.constants.X_OK)
} catch {
  fail(
    `the package ${name}, which has the program, is missing or incomplete. Install again, ` +
      'without --no-optional or --omit=optional.',
  )
}
process.execve(program, ['flab', ...process.argv.slice(2)], process.env)

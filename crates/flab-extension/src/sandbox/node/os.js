// What Flab can say about the system and is true. The rest, such as the name of the computer or of the
// person, an extension doesn't learn.
module.exports = {
  EOL: '\n',
  devNull: '/dev/null',
  platform: () => 'linux',
  type: () => 'Linux',
  arch: () => flab.own.arch,
  // Not known, as `process.version` is. Packages put it into the name they give a server.
  release: () => '',
  endianness: () => 'LE',
  // There is one thread.
  availableParallelism: () => 1,
}

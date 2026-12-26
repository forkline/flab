/** Small made-up repositories for `measure-look.ts`, each with what a person might do next. */
export interface Case {
  name: string
  commits: { message: string; files: Record<string, string> }[]
  /** The person answers the question with this, and with none of the choices. */
  instead?: string
}

const typescript: Case['commits'] = [
  {
    message: 'Start a small library that writes durations',
    files: {
      'README.md':
        '# duration\n\nWrites a number of seconds as words, such as `1 min 5 s`.\n\nRun the tests with `npm test`.\n',
      'package.json':
        '{ "name": "duration", "version": "0.1.0", "type": "module", "scripts": { "test": "node --test" } }\n',
      'src/duration.ts':
        // biome-ignore lint/suspicious/noTemplateCurlyInString: the code of the made-up project
        'export function duration(seconds: number): string {\n  const minutes = Math.floor(seconds / 60)\n  const rest = Math.round(seconds % 60)\n  if (minutes === 0) return `${rest} s`\n  return `${minutes} min ${rest} s`\n}\n',
      'test/duration.test.ts':
        "import assert from 'node:assert/strict'\nimport { test } from 'node:test'\nimport { duration } from '../src/duration.ts'\n\ntest('writes minutes and seconds', () => {\n  assert.equal(duration(65), '1 min 5 s')\n})\n",
    },
  },
  {
    message: 'Note what is missing',
    files: {
      'TODO.md': '- Hours, once somebody needs them.\n- What should a negative number give?\n',
    },
  },
]

const rust: Case['commits'] = [
  {
    message: 'Count words in files',
    files: {
      'README.md':
        '# tally\n\nCounts the lines and words of a text. `cargo test` runs the tests.\n',
      'Cargo.toml':
        '[package]\nname = "tally"\nversion = "0.1.0"\nedition = "2024"\n\n[dependencies]\n',
      'src/lib.rs':
        '/// The number of lines that have at least one word.\npub fn lines(text: &str) -> usize {\n    text.split(\'\\n\').count()\n}\n\npub fn words(text: &str) -> usize {\n    text.split_whitespace().count()\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn counts_words() {\n        assert_eq!(words("a b  c"), 3);\n    }\n}\n',
      '.gitignore': '/target\n/Cargo.lock\n',
      'src/main.rs':
        'use std::io::Read;\n\nfn main() {\n    let mut text = String::new();\n    std::io::stdin().read_to_string(&mut text).expect("text on stdin");\n    println!("{} lines, {} words", tally::lines(&text), tally::words(&text));\n}\n',
    },
  },
]

const readme: Case['commits'] = [
  {
    message: 'Write down the idea',
    files: {
      'README.md':
        '# habits\n\nA page where I tick off what I want to do each day: water, a walk, reading.\n\nNo account, everything stays in the browser. Nothing is built yet.\n',
    },
  },
]

export const cases: Case[] = [
  { name: 'typescript', commits: typescript },
  { name: 'rust', commits: rust },
  { name: 'readme', commits: readme },
  { name: 'empty', commits: [{ message: 'Begin', files: {} }] },
  {
    name: 'instead',
    commits: typescript,
    instead: 'None of these. Tell me what duration(-5) gives now, and change nothing.',
  },
]

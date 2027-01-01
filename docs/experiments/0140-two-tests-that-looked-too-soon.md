# 140. Why did a test not find the program that it had just started, and why was Flab's port closed in another?

1 January 2027 · Linux 6.18, Chromium from Playwright 1.66.1, OpenCode 2.6.6 and Claude Code 2.1.358, on GitHub's runners and on a Linux computer

## Question

Two tests failed on GitHub in [one run](https://github.com/forkline/flab/actions/runs/53066574590), each once: `every_installed_harness_answers_about_itself` in [itself.rs](../../crates/flab/tests/harnesses/itself.rs), and “a program that keeps its connection and passes questions on hears nothing else” in [stranger.spec.ts](../../ui/tests/core/stranger.spec.ts). Is something wrong in Flab, or are the tests at fault?

**Short answer:** the tests were at fault in both. Each looked for something a moment before it was there.

## What the logs show

- **The program:** “looking for what runs found []”, for OpenCode without a sign-in. The other three cases passed. The test starts `cat` with the home of the test, and looks for it by that home, to know that it would also find what an engine leaves behind.
- **The port:** `connect ECONNREFUSED`, and the wait for “Flab isn’t answering.” to go away ended with “Test ended”, long before its 30 seconds.

## Setup

- A small program started `cat` 3,000 times, twice, and read its environment in `/proc` right after each start.
- The test of the port with one wait more: Flab started again only after the page had asked another question. Five times as it was, and five times with the repair.
- The source of Linux 6.18, for what can be read of a new program and when.

## Result

### The program

In 2,988 and 2,989 of the 3,000 starts, the environment was still empty at the first look. It was there after 0.21 ms at most. An empty one never had a part of it.

Linux lets the parent go on once the new program has its own memory (`exec_mmap` in `fs/exec.c`). Where the environment is gets written down later (`create_elf_tables` in `fs/binfmt_elf.c`), and until then `/proc` gives nothing (`environ_read` in `fs/proc/base.c`). The test nearly always got past that because it goes through all processes first.

That this happened on GitHub is concluded from the empty list and from this. The failure of the whole test wasn't repeated.

### The port

In this test, another program has Flab's port for a while, gives it up, keeps the page's connection and passes on what it hears there. Between giving up the port and the start of Flab, nobody has it. A question of the page in that time was passed on to nobody, and the error ended the test.

With the wait, the test failed 5 of 5 times with GitHub's error, and passed 5 of 5 times with the repair. That the page asked in that moment on GitHub is concluded from the same error. The log doesn't show the question itself.

## What follows

- The first test looks again every 10 ms while it finds nothing, for 5 seconds at most. If it finds anything else, it fails at once, as before. With a `cat` that had another home, it still failed in all four cases.
- In the second, the other program answers without a proof while the connection is refused, as it did before it gave up the port, and doesn't count that as passed on. Any other error still ends the test. What it has to show is the same: at least one question was passed on, and nothing but questions was heard.
- Then the first passed once with both engines, and the second 10 of 10 times in Chromium. That alone proves little, since they passed nearly always before.

## Repeat it

- **The program:** start `cat` with a variable of its own and an open stdin, and read `/proc/<its number>/environ` at once.
- **The port:** in the test, after `giveUpPort()`, wait until `stranger.heard` is longer than before, and only then start Flab.

**Not tested:** the second in WebKit, where it is switched off because of a fault that is open ([0027](../decisions/0027-signing-in-a-page.md)), and other versions of Linux.

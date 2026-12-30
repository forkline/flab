# 100. Why did the test with the real shells time out on a busy computer?

30 December 2026 · bash 5.3 with bash-completion, zsh 5.9, on a Linux computer · For [0108](../decisions/0108-the-desktop-app.md)

## Question

`real_shells_say_what_their_files_add` gives a shell 20 seconds to say its `PATH`, and failed now and then, also on main. A shell needs about a tenth of a second. Is the test at fault, Flab or the limit?

**Short answer:** the test. It ran a program that was installed beside bash and has nothing to do with `PATH`, and that program can stand still for longer than any limit that somebody would wait.

## Setup

- The test under `strace -f`, 300 times while other builds filled the computer.
- The test as it was and as it is now, with a `pidof` first in `PATH` that sleeps 25 seconds.
- Both in turn, 1,000 times each, on the busy computer.

## Result

A login shell that somebody types in runs the startup files of the system, and bash also runs every file in `/etc/bash_completion.d`. One of them, from an installed package, calls `pidof` at each start. `pidof` reads the command line of every process.

In the traced runs, 2 of 300 failed. In the slowest, which took 50 seconds, `pidof` stood still for 17, 23 and 6 seconds between one process and the next, at a load of 90 on 32 processors, while for a quarter of the time nothing could go on for waiting on the disk. That it waits for the memory of the process that it reads, which is being moved to or from the disk, is our reading of how Linux does this, and not measured.

| Test | As it was | Now |
| --- | --- | --- |
| With a `pidof` that sleeps 25 seconds | Failed after 20 seconds | Passed after 0.07 seconds |
| 1,000 times on the busy computer: half took less than | 100 ms | 70 ms |
| The slowest of them | 988 ms | 209 ms |

None of these 2,000 runs failed: the long stall didn't come while they ran.

## What follows

- The test sets `BASH_COMPLETION_COMPAT_DIR` to `/dev/null`, so bash leaves that folder out. The limit stays as it was.
- The test still runs the real shells with the system's other startup files, as a person's shell does.
- Flab itself is as it was. It gives a shell 5 seconds, then goes on with the `PATH` that it has and says so in `app/menu.log`. Somebody with such a file and a computer that is short of memory can meet that.

## Repeat it

Put a program called `pidof` that sleeps into a folder, put that folder first in `PATH`, and run the test as it was, on a computer where a file in `/etc/bash_completion.d` calls `pidof`.

**Not tested:** fish, which wasn't installed, and macOS.

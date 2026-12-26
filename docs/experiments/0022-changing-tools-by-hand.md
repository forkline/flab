# 22. What does it take to change a tool by hand in the page?

24 December 2026 · saphyr-parser 0.4.1, Git 2.56, Chromium 161 from Playwright 1.66.1, Node 26.15, Linux 6.18, 32 threads

## Question

The form of the Tools workspace changes a file that somebody wrote ([0015](../decisions/0015-three-ways-to-make-a-tool.md#the-form-changes-only-the-parts-that-you-changed)), builds a real panel while you type ([0015](../decisions/0015-three-ways-to-make-a-tool.md#a-preview-is-the-real-panel-only-not-saved-yet)) and makes a commit without `git commit` ([0015](../decisions/0015-three-ways-to-make-a-tool.md#every-change-from-the-page-is-a-commit-of-one-tool-and-you-see-it-first)). Does the text stay as it was? Is it fast enough to be called live? And does a large repository make it slow?

## Setup

- `lab` built for release, and the page in Chromium. The computer was busy with other work.
- A Lab repository with one panel, and the same with 10,000 other files.
- The two panels of [Extending Lab](../extensions.md#a-panel), made with the form. Files with comments, quotes, lists over several lines and Windows line ends, changed one part at a time.

## Result

**The form writes both panels of the documents letter by letter.** In a file with comments, one changed part changes one line.

**Times,** in the middle, with the range:

| | A small repository | With 10,000 other files |
| --- | --- | --- |
| From a key to the new preview on the screen | 407 ms (401 to 433) | 425 ms (405 to 477) |
| Of that, waiting for the next key | 350 ms | 350 ms |
| Of that, checking and building | 24 ms | 36 ms |
| One key in a form with six columns | 4.4 ms (1.2 to 5.3) | 4.7 ms (2.0 to 7.1) |
| Making the plan | 26 ms (24 to 29) | 60 ms (40 to 89) |
| Making the change, with its commit | 40 ms (37 to 43) | 87 ms (81 to 108) |
| A copy of the run viewer, until it works | 0.9 s | 0.9 s |

A copy of the run viewer has 46 files and 429 KB. An earlier round, while other programs were writing much, had single requests of 1 to 3 seconds.

**What went wrong on the way:**

- **The page stood still for one to six seconds after every change.** Each field told the form that it's there, in an effect that also read which other fields are there. So each field woke up all others. Making `Pods` took a test 41 seconds, and 2.5 after the fix. The test itself passed, and only its time showed it.
- **The parser says where a value is, but not always where it ends.** For a text in quotes and for a closing bracket, the end is behind the comment that follows. The first version would have removed that comment. Lab now looks for the end itself.
- **Windows line ends got a new line in their middle,** between `\r` and `\n`.
- **`git check-ignore` refuses to run with `GIT_LITERAL_PATHSPECS`.** The first version took this error for "not ignored", so it would have written files that can't be undone. Now every answer except yes and no is an error.
- **A removed file had no name in the difference.** Git writes `a/x a/x` for it when it compares two folders, and not `a/x b/x`.
- **Playwright looks for changes only every few hundred milliseconds.** It said 780 ms for a new preview. A loop inside the page said 407.

## What follows

- **The wait is most of the time.** It could be shorter, but then a preview would be built in the middle of a word.
- **Reading the result again pays off.** A test changes files in many ways of writing, and each time the file has to say exactly what the form says.
- **A large repository isn't a problem.** Git's index is what grows.

**Not tested:** `pnpm install` in a copy, because the tests have no network. They use the same versions, which are there already. Also a repository on a slow disk or a network drive, macOS, and an older Git.

## Repeat it

`node ui/tests/core/measure-edits.ts` after `pnpm build:tests` in `ui/`. The top of the file says how to use a release build. It takes about a minute.

# 68. Does a pull request say that Claude made it?

25 December 2026 · GitHub, public repositories, read only · For [step 28](../plans/wave-4-work-everywhere.md#2-who-made-a-pull-request)

## Question

A board can say that Claude made a pull request from a link to a session, or from a branch called `claude/…`. How often is each one there, and where is the link?

## Setup

Two searches of GitHub, each the 50 newest public pull requests that it found, 100 in all:

- **By the branch:** those whose branch begins with `claude/`.
- **By the link:** those whose text has the address of a session of Claude.

Neither sample can say anything about what it was chosen by, so each one is used for the other sign. Of each pull request, the text, the branch and the message of its newest commit were read. Only the counts were kept.

## Result

| | By the branch (50) | By the link (50) |
| --- | --- | --- |
| Branch `claude/…` | 50 | **12** |
| Link in the text | **2** | 50 |
| Link in the message of the newest commit | **32** | 46 |
| Link in the commit, and not in the text | 30 | 0 |
| "Claude Code" somewhere in the text | 45 | 45 |
| From a fork | 1 | 2 |
| Opened by an account that is a bot | 0 | 1 |
| Repositories | 48 | 49 |

- In all 50 with a link in the text, it stood on a line of its own or next to the word Claude, and in none only in a quote.
- **One sign alone misses much.** Of those with a link, 38 of 50 had another branch name. Of those with the branch name, 48 of 50 had no link in the text.

## What follows

- **The newest commit's message is read too.** It takes the branch sample from 2 links to 32, and costs no other request on GitHub.
- **Both signs stay,** and each is said as what it is: "A link says Claude", "The branch says Claude".

## What this doesn't say

- **Not how many pull requests from Claude's cloud have either.** Nothing outside of these two signs says which ones are from there, and a branch called `claude/…` can also be made on a computer. So the numbers are about the signs together, not about the cloud.
- The samples are the newest of one moment, within one day.
- Forgejo wasn't looked at.

## Repeat it

Ask GitHub's GraphQL search for `is:pr is:public head:claude/`, and for the words of a session's address `in:body`, both `sort:created-desc`, with `headRefName`, `isCrossRepository`, `body`, `author { __typename }` and the message of `commits(last: 1)`. Count, and keep nothing else.

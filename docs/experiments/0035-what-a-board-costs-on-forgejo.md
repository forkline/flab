# 35. How many requests does a board need on Forgejo?

24 December 2026 · codeberg.org, without a sign-in, `curl` 8.24 and `jq` 1.8 · Belongs to [0070](../decisions/0070-providers-and-connections.md)

## Question

GitHub gives 50 tickets with their pull requests, reviews and checks in one request. Forgejo has no such question. How many requests does a board of 50 tickets need there, how long do they take, and how often may Lab ask?

## Setup

Single requests to public repositories, with a second between them, and then one run of the provider against a repository with 67 open issues. Everything only read. Each number was measured once or a few times, so the times say how big something is, and not more.

## Result

**The server allows 2,000 requests in 10 minutes.** Its answers say so, in the header `ratelimit-policy`.

| Request | Time | Size |
| --- | --- | --- |
| 50 issues of a repository, which is the most for one page | 0.6 to 1.4 s, once 19 s | 180 KB |
| The issues of one owner, with `/repos/issues/search` | 0.4 s | |
| The same without an owner | 21 s, or a mistake | |
| The history of one issue | 0.2 s | 0 to 7 KB |
| The reviews of a pull request | 0.2 to 0.3 s | |
| The checks of a pull request | 0.4 to 0.7 s | |
| One pull request | 0.6 to 1 s | |
| 50 open pull requests at once | 24 s | 745 KB |

**A board of 50 tickets needs 51 requests, and two more for each open pull request that closes one.** With 15 of those it's 81.

**One run with 67 tickets** took 71 requests and 26 seconds. 19 of them were the first page. The 67 histories took 4 seconds, four at a time.

**What we didn't expect:**

- The checks can be read with `refs/pull/<number>/head` in place of the commit. So the pull request itself isn't needed, which saves one of three requests.
- An unknown label is ignored, and the answer has all issues.
- An issue without a history has `null` and not an empty list. The history has no pages: `limit` changes nothing.
- When a team is asked for a review, there is no user in the entry.

## What follows

| Tickets | Requests, with an open pull request for every third | Every minute for each 100 tickets | As it's built |
| --- | --- | --- | --- |
| 50 | 1 + 50 + 34 = 85 | 850 in 10 minutes | 170 in 10 minutes |
| 100 | 2 + 100 + 66 = 168 | 1,680 | 336 |
| 500 | 10 + 500 + 334 = 844 | 1,688 | 352 |

- The usual minute would use most of what the server allows, and a second connection would go over it. So the provider says `minutes: 5`.
- It reads the history of the first 100 tickets only. For the others, the pull requests aren't known, and a line below the board says why.
- It asks at most four things at once.
- With a label in the connection, a ticket that has none of them is left out, and Lab says that Forgejo may not know the label.
- Forgejo can't find the issues of one person for a whole owner, so the provider says that it needs a repository for this.

**Not tested:** a server of one's own, where the limits and times are others, a private repository, and a real token.

## Repeat it

In a folder with the two files of `connectors/forgejo`:

```sh
bash tickets.sh server=https://codeberg.org from=<owner>/<repository> state=open labels= person= token= |
  lab check --output lab/ticket
```

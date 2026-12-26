# 60. Does who wrote last say whose turn it is?

24 December 2026 · GitHub, public repositories, read only · For [0089](../decisions/0089-dashboards-are-configured.md)

## Question

A board of what others ask of you needs columns for what is new, what you have to answer and what waits for them. Does the last comment's author say which?

## Setup

13 open issues that people from outside had opened. For each, the last 10 comments with their author and the author's association with the repository. The column that this gives was compared with what there really was left to do.

## Result

- At least 4 of 13 land in the wrong column.
  - Twice a maintainer had answered "we'd like to do this". It "waits for them", though the work is the maintainer's.
  - Twice the last word from outside was "that fixed it", or that it is another project's bug. It "waits for you", though only closing is left.
- 4 had never been answered by a person. These matter most. In one, only a bot that closes old issues had written, and in another only an agent that had opened a pull request.
- The last 10 comments with author and association cost 2 points for 50 tickets, of 5,000 an hour, in a question without the pull requests that would close an issue.
- **Measured on 25 December 2026** with the question of the connector, on the first 50 open issues of a large public repository: with the pull requests it costs 12 points, both with and without the comments. It names 17,550 nodes with them and 17,050 without.

## What follows

Who wrote last is a fact worth having, and no answer to whose turn it is. Lab and the connectors give facts, you say what they mean in your columns, and you can correct a single ticket.

## Repeat it

Ask GitHub's GraphQL search for open issues, and of each `comments(last: 10)` with `author`, `authorAssociation` and `createdAt`, and `rateLimit { cost }`.

Not tested: pull requests as tickets, Forgejo's columns, and issues with more than 10 comments as a group of their own.

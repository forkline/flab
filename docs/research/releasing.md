# Releasing from GitHub to npm

Read on 28 December 2026 · Led to [0107](../decisions/0107-distribution-name-and-licence.md) · Tested in [88](../experiments/0088-releasing-after-the-checks.md)

## What it means for Flab

- A release can be a pull request: a script writes the version and the changelog, and a merge does the rest.
- The tag can come last, made by the workflow with its own token. Then GitHub needs no secret, and a tag that exists means that the release happened.
- Who may publish is decided by the branches that may use the environment which npm trusts, not by who may push a tag.

## Two projects of Flab's author

[Kaniop](https://github.com/pando85/kaniop) and [Passless](https://github.com/pando85/passless) release this way: a script makes a branch `release/vX` with the version and the changelog, its pull request is merged after green checks, a workflow "Auto tag" makes the tag of a version that has none, and the tag starts building and publishing. Kaniop tags only after the checks of that exact commit on the main branch passed, and only if the branch hasn't moved on.

Flab takes the pull request and the rule about the exact commit. It differs where those use a personal token and a signing key in GitHub, and where they make the changelog from commit messages with git-cliff.

## npm

- A [trusted publisher](https://docs.npmjs.com/trusted-publishers) names a repository, a workflow file and, if wanted, an environment. Publishing with it needs npm 11.5.1 and Node 22.14.0, and makes the provenance by itself.
- Since 30 September 2026 it can also [manage dist-tags](https://github.blog/changelog/2026-09-30-opt-in-dist-tag-permissions-for-npm-trusted-publishing/), with the permission "Allow npm dist-tag", which is off unless switched on. It needs npm 11.21.0, or 12.2.0 in the 12 line. The command is the usual `npm dist-tag add`.
- A new trusted publisher that doesn't publish within 2 days expires.
- The documentation says nothing about which events a workflow may start from.

## GitHub

- A run that [`workflow_run`](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#workflow_run) starts has the head of the default branch as `GITHUB_SHA` and that branch as `GITHUB_REF`, not the commit of the run that it follows.
- The workflow's own token can't [create a release](https://docs.github.com/en/rest/releases/releases#create-a-release), and with it a tag, at a commit that changes workflows compared with the default branch.
- A [concurrency group](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/control-workflow-concurrency) keeps one pending run, and a newer one replaces it.

**Not read:** what npm's registry checks of a provenance, and release-please or changesets, since Flab's changelog is written by hand.

# Releasing

One command makes a release. Once its pull request is merged and the checks of `main` passed, [the release workflow](../.github/workflows/release.yml) builds, tries and publishes Flab, and only then makes the tag. Why it is so is in [decision 0107](decisions/0107-distribution-name-and-licence.md).

## Make a release

1. Have what changed in [CHANGELOG.md](../CHANGELOG.md), merged into `main`, under a heading `## 0.2.0`. Candidates such as `0.2.0-rc.1` share it.
2. On an up-to-date `main`, run this. It needs Git, Node, cargo and [gh](https://cli.github.com), signed in:

   ```sh
   just release 0.2.0-rc.1
   ```

It makes the branch `release/v0.2.0-rc.1` with one commit: the version in `Cargo.toml` and `Cargo.lock`, and in the changelog which candidate is the newest, or the day of the release. It pushes it, opens a pull request with that part of the changelog as its text, and turns on auto-merge. It refuses a tree with changes, another commit than `origin/main`, a version that isn't newer or has a tag, and a changelog that says nothing about it. With `--dry-run` it stops after the commit and pushes nothing.

The rest happens by itself: "Check" on the pull request, the merge, "Check" on `main`, then "Release". It builds on x86-64 and arm64, packs, runs the install test on both, publishes the two packages with the program and then `@forkline/flab`, moves `latest`, and last makes the tag `v<version>` and the release on GitHub with the archives and `SHA256SUMS`. It takes about three quarters of an hour from the command.

**Every commit on `main` whose version has no tag is released** once its checks pass. So the version in `Cargo.toml` changes only in a release.

A version such as `0.2.0-rc.1` goes to the npm tag `next`, any other to `latest`. Until there is a stable version, `latest` also moves to the newest candidate, so that `npm install -g @forkline/flab` gives it. `latest` never goes back to an older version.

## If something fails

| What you see | What to do |
| --- | --- |
| A check of the pull request failed | Fix it on the release branch, or close the pull request, remove the branch and fix it on `main` first |
| "Check" failed on `main` | Choose "Re-run failed jobs", or merge a fix. Either way the release starts when `main` is green, of its newest commit |
| Something was merged while the checks ran | Nothing. The newer commit's checks start the release, of that commit |
| "Release" failed | Choose "Re-run failed jobs". What is on npm is left, `latest` only moves up, and a tag or release of the same commit is finished |
| It failed before anything was published, and needs a change | Merge the fix. The next green `main` releases that version |
| Some of it is on npm, and it needs a change | The version is used up: release the next one. Until then, "Release" fails after each merge and says so |
| `latest` failed: "Allow npm dist-tag" | Switch it on ([below](#once-set-up-npm-and-github)), and choose "Re-run failed jobs" |
| GitHub didn't make the tag | It doesn't let a workflow make a tag at a commit whose workflows differ from those of `main`, which then changed in between. Push the tag yourself, as the job says, and choose "Re-run failed jobs" |

"Re-run failed jobs" builds the commit of that run again, wherever `main` is by then. GitHub offers it for 30 days.

**To try it without publishing,** run the workflow by hand, from any branch: Actions, Release, Run workflow. The packed packages are its artifact `npm-packages`.

## The checks

The workflow ["Check"](../.github/workflows/check.yml) runs for every pull request, for a merge queue and for every push to `main`. The ruleset of `main` requires one of its checks, `All checks`.

A push to `main` and a merge queue run everything. A pull request always runs `lint`, and of the slow jobs those that its change needs:

| What changed | `rust` | `window` | `ui` | `webkit` |
| --- | --- | --- | --- | --- |
| Only documents | no | no | no | no |
| Rust (`crates/`, `Cargo.toml`, `Cargo.lock`) | yes | yes | yes | no |
| `ui/tests/`, `ui/bench/`, `ui/shell/src/` | no | no | yes | yes |
| Anything else | yes | yes | yes | yes |

Documents beside one of these change nothing, and a change of several kinds needs what each of them needs.

- **Documents** are Markdown and pictures below `docs/`, and Markdown files at the root. The tests or the release read some of them, so these need everything: `docs/blocks-in-answers.md`, `docs/connectors.md`, `docs/design/README.md`, `docs/extensions.md` and `CHANGELOG.md`. Markdown in other folders counts as what its folder is.
- **WebKit is left to `main` for a change of Rust.** The page is the same, and Chromium tries it with the change. What only WebKit finds shows after the merge, as a failed "Check" on `main`.
- **The three folders of the page** are read by no Rust test, build script or `include_*`, only by the tests of the links, which `lint` runs for every change. Rust reads other parts of `ui/`, so the rest of it needs everything.

[`needed-checks.sh`](../.github/needed-checks.sh) sorts the files, and whatever comes to read one of them changes it there. [Its tests](../.github/needed-checks-test.sh), which `lint` runs, also fail if Rust names one of the three folders in a path.

`All checks` fails if a job failed or was cancelled. One of the four slow jobs may be skipped, but only if the files were sorted and the answer for that job was `not-needed`.

A new commit on a pull request stops the run of the one before. On `main` a run that is going on finishes, and of those that wait only the newest is kept. So **a release is only made of a commit that passed everything:** it starts from "Check" of a push to `main`, which leaves nothing out.

**On GitHub, a page test that fails is tried once more.** If it passes then, the job doesn't fail, but the run gets a warning, the job's summary names the test with its file and line, and what the first try saw is kept as an artifact.

## Updates of dependencies

[Renovate](https://docs.renovatebot.com) opens pull requests for new versions, as [renovate.json5](../renovate.json5) says. Patch and minor updates merge by themselves once `All checks` passed, so they are in the next release. That includes Rust: a new lint of clippy fails the checks.

These wait for a person:

- major updates, and every update of a 0.x version,
- versions that are fixed with `=` in a `Cargo.toml`, because each was fixed for a reason. Of Wasmtime, only the versions with [two years of repairs](decisions/0075-where-typescript-runs.md#webassembly-two-locks-and-no-cache) are offered,
- rolldown, because [`vendor/rolldown_common`](../vendor/README.md) is a changed copy of one version,
- what changes the sources of the `main.wasm` that a new connector in Rust gets, such as wasm-tools: a test fails until it is built again, and says how,
- a new commit behind the same tag of a GitHub action.

Renovate leaves the Ubuntu 22.04 that the window is built on, and the distributions of the install test, which are chosen. It offers an npm version once it is three days old, because pnpm refuses a lock file with one that is less than a day old.

The checks of a pull request run `packaging/licences.mjs` for both processors, so an update that brings a licence that nobody has looked at doesn't merge. They don't build the programs as a release does, so a release can still fail after they passed, before anything is published. Nothing checks the oldest Rust that "Build it yourself" names.

## Build it yourself

You need [Rust](https://rustup.rs) 1.98 or later, [Node](https://nodejs.org), [pnpm](https://pnpm.io) and [just](https://just.systems). For Flab's own window also WebKitGTK 4.1, 2.42 or later, with its headers: `libwebkit2gtk-4.1-dev` on Debian and Ubuntu, `webkit2gtk4.1-devel` on Fedora, `webkit2gtk-4.1` on Arch.

```sh
git clone https://github.com/forkline/flab
cd flab
just build
./target/release/flab
```

`target/release/flab` is all that Flab needs: put it wherever you like. `target/release/flab-app` is its window, and `flab` finds it in the same folder or in `PATH`. Without WebKitGTK, `just build` leaves it out and says so, and Flab opens in your browser.

For an entry in your applications menu, run `./target/release/flab desktop`. The entry names that file, so run it again if you move it.

## Try the packages on your computer

It needs Node, pnpm, Docker, `pip install cargo-zigbuild==0.25.1 ziglang==0.17.1` in a virtual environment, and for the window Ubuntu 22.04 with Rust, a compiler and `libwebkit2gtk-4.1-dev`. On another system, run `packaging/build-app.sh` in a container of it. It stops if the program that it built needs a newer glibc than that system has.

```sh
pnpm --dir ui install --frozen-lockfile && pnpm --dir ui build
sh packaging/build.sh x86_64
sh packaging/build-app.sh x86_64   # on Ubuntu 22.04
node packaging/licences.mjs x86_64-unknown-linux-gnu target/npm-licences.txt
node packaging/pack.mjs --out target/npm x64=target/x86_64-unknown-linux-gnu/release/flab:target/x86_64-unknown-linux-gnu/release/flab-app:target/npm-licences.txt
sh packaging/install-test/run.sh target/npm
```

The test installs the packed files as people do, from a registry of its own inside each container. Most containers have no libraries of the window, so there `flab` says so and opens a browser. Others have them and a screen that nobody sees, and `flab` opens its window there. For those, Docker lifts its system call filter, its AppArmor profile and what it hides of `/proc`, because WebKit's sandbox makes namespaces of its own; `packaging/install-test/run.sh` says why. On Ubuntu 23.10 and later the computer also has to allow these: `sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0`, which lasts until the next start. For arm64 on an x86-64 computer with emulation, run `rustup target add aarch64-unknown-linux-gnu`, build with `aarch64` (the window in an arm64 container, or across with the arm64 headers of WebKitGTK), give `arm64=...` to `pack.mjs`, and set `FLAB_PLATFORM=linux/arm64`. An emulated processor can't have the lock of an extension, so those checks are left out, and so is the window.

## Once: set up npm and GitHub

No secret is kept in GitHub. npm trusts the workflow `release.yml` in the environment `npm`, which only `main` may use, so only what is reviewed and merged can publish, whoever can push branches or tags.

On GitHub, in the repository's settings:

1. The environment `npm`: under deployment branches, allow only the branch `main`. Name a required reviewer if each publish should wait; `latest` then waits too.
2. Under General, "Allow auto-merge".
3. A branch ruleset for `main`, with a bypass for admins only, for a change whose checks passed on their own computer: require a pull request, with no approvals needed, require the status check `All checks`, block force pushes and restrict deletions.
4. A tag ruleset "Release tags stay" for `v*`: restrict updates and deletions, with a bypass for admins only. No rule restricts who creates them, because the workflow does.

On npmjs.com, for each of the three packages, under Settings, Trusted publishing, the GitHub Actions publisher:

| Field | Value |
| --- | --- |
| Organization or user | `forkline` |
| Repository | `flab` |
| Workflow filename | `release.yml` |
| Environment name | `npm` |
| Allowed actions | `npm publish`, and for `@forkline/flab` also "Allow npm dist-tag" |

Then, under Publishing access, choose "Require two-factor authentication and disallow tokens".

### A new package

npm can only trust a workflow for a package that [exists already](https://docs.npmjs.com/cli/v12/commands/npm-trust), so publish its first version by hand. As checked on 26 December 2026.

1. Run "Release" by hand, and download its artifact `npm-packages`, the packages that CI built and tried.
2. With an account that may publish in the `@forkline` organisation and has two-factor authentication, run `npm login`, then `npm publish ./<file>.tgz --access public --tag next`. The first version also gets `latest`, and has no provenance.
3. Add its trusted publisher as above, and **within 2 days publish a next version** with a release. A new trusted publisher expires without one, and then can't be edited: delete it and add it again.

The workflow refuses to add to a version of which a package was published by hand, so release a newer one.

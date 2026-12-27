# Releasing

A tag `v<version>` builds, tries and publishes Flab with [the release workflow](../.github/workflows/release.yml). Why it is so is in [decision 0107](decisions/0107-distribution-name-and-licence.md).

## Make a release

1. Set `version` under `[workspace.package]` in `Cargo.toml`, and run `cargo update --workspace`. All packages get this version.
2. Say in [CHANGELOG.md](../CHANGELOG.md) what changed. Commit and merge it.
3. Tag that commit on `main` and push the tag: `git tag v0.1.0 && git push origin v0.1.0`.

A version such as `0.2.0-rc.1` goes to the npm tag `next`, so only who asks for it gets it: `npm install -g @forkline/flab@next`. Any other version goes to `latest`.

The workflow stops if the tag and `Cargo.toml` differ. It builds on x86-64 and arm64, `flab` with zig and its window `flab-app` on Ubuntu 22.04 (`packaging/build-app.sh`), packs, runs the install test on both, publishes the two packages with the program and then `@forkline/flab`, and makes the release on GitHub with the archives and `SHA256SUMS`.

**If it stops half-way,** choose "Re-run failed jobs". A package that is there already is left. A version that is on npm can't be published again, so a mistake in one needs the next version.

**To try it without publishing,** run the workflow by hand: Actions, Release, Run workflow. The packed packages are its artifact `npm-packages`.

## Build it yourself

You need [Rust](https://rustup.rs) 1.98 or later, [Node](https://nodejs.org), [pnpm](https://pnpm.io) and [just](https://just.systems). For Flab's own window also WebKitGTK 4.1, 2.42 or later, with its headers: `libwebkit2gtk-4.1-dev` on Debian and Ubuntu, `webkit2gtk4.1-devel` on Fedora, `webkit2gtk-4.1` on Arch.

```sh
git clone https://github.com/forkline/flab
cd flab
just build
./target/release/flab
```

`target/release/flab` is all that Flab needs: put it wherever you like. `target/release/flab-app` is its window, and `flab` finds it in the same folder or in `PATH`. Without WebKitGTK, `just build` leaves it out and says so, and Flab opens in your browser.

For an icon among your programs, copy `crates/flab-app/desktop/flab-app.desktop` to `~/.local/share/applications/`, without another name, and `flab.svg` beside it to `~/.local/share/icons/hicolor/scalable/apps/`. `flab` then has to be in `PATH`.

## Try the packages on your computer

It needs Node, pnpm, Docker, `pip install cargo-zigbuild==0.24.0 ziglang==0.17.1` in a virtual environment, and for the window Ubuntu 22.04 with Rust, a compiler and `libwebkit2gtk-4.1-dev`. On another system, run `packaging/build-app.sh` in a container of it. It stops if the program that it built needs a newer glibc than that system has.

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

npm can only trust a workflow for a package that [exists already](https://docs.npmjs.com/cli/v12/commands/npm-trust), so the first version of each of the three packages is published by hand. As checked on 26 December 2026.

1. Merge the workflows. Run "Release" by hand, and download its artifact `npm-packages`: the packages that CI built and tried, of version `0.1.0-rc.1`.
2. With an account that may publish in the `@forkline` organisation and has two-factor authentication, publish them, the two with the program first:

   ```sh
   npm login
   npm publish ./forkline-flab-linux-x64-gnu-0.1.0-rc.1.tgz --access public --tag next
   npm publish ./forkline-flab-linux-arm64-gnu-0.1.0-rc.1.tgz --access public --tag next
   npm publish ./forkline-flab-0.1.0-rc.1.tgz --access public --tag next
   ```

   These have no provenance. npm also gives the first version of a new package the tag `latest`.
3. On GitHub, in the repository's settings, make the environment `npm`. Let only tags `v*` deploy to it, and name yourself as a required reviewer if each publish should wait for you. Add a ruleset that lets only maintainers make tags `v*`.
4. On npmjs.com, for each of the three packages, under Settings, Trusted publishing, add GitHub Actions:

   | Field | Value |
   | --- | --- |
   | Organization or user | `forkline` |
   | Repository | `flab` |
   | Workflow filename | `release.yml` |
   | Environment name | `npm` |
   | Allowed actions | `npm publish`, beside `npm stage publish`, which is always allowed |

5. **Within 2 days, publish a next version with a tag**, such as `0.1.0-rc.2`. A new trusted publisher expires without a successful publish, and can't be changed: then delete it and add it again.
6. Then give that version the tag `latest` too, after `npm login`:

   ```sh
   npm dist-tag add @forkline/flab@0.1.0-rc.2 latest
   ```

   npm gave `latest` to `0.1.0-rc.1`, as the first version, and a release candidate only goes to `next`. So a plain `npm install -g @forkline/flab` would keep giving `rc.1`, but until `0.1.0` is there, everyone should get the newest candidate. Do the same for each later one. The two packages with the program need no such step, because `@forkline/flab` names their exact version.
7. After that worked, under Settings, Publishing access of each package, choose "Require two-factor authentication and disallow tokens".

No secret is needed in GitHub.

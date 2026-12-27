# 0107. Flab is under the MIT licence and comes through npm as `@forkline/flab`

**Accepted** on 26 December 2026

## Context

[Step 20](../plans/wave-5-living-in-it.md#step-20-first-start) starts with installing Flab, which needs a name, a licence, a place to publish and a build for each system. Flab is one program with the page, the tools and the connectors inside. The people who use it run agents, and most of them have Node and npm already.

## Decision

**Name.** Flab, which is short for factory lab. The command is `flab`, the package `@forkline/flab`, and the source `github.com/forkline/flab`.

**Licence.** MIT, for the program and the packages. What is inside of the program keeps its own licence. A file with all of them, for `flab` and its window, is made at build time and shipped with them, and the build fails at a licence that nobody has looked at. The libraries of the system, such as WebKitGTK, don't come with Flab. One crate in the window, `option-ext`, is under the MPL-2.0, which is about its own files: they stay under it, and the file says where their source is. The check takes that licence for this crate alone. The fonts of the page are under the SIL Open Font License, which lets them come with a program.

**npm.** `@forkline/flab` has only a small launcher. The programs are in one package for each system, `@forkline/flab-linux-x64-gnu` and `@forkline/flab-linux-arm64-gnu`, which the first one names as optional dependencies of its own version. npm takes the one that fits by `os`, `cpu` and `libc`. No package has an install script, which npm, pnpm and Bun don't run by default.

**The window comes with it.** Each of those packages has `flab` and, beside it, `flab-app`, [its window](0108-the-desktop-app.md), where `flab` looks for it. The window is how Flab is usually used, so whoever installs Flab gets it. A package of its own would give nobody a better choice: npm picks by `os`, `cpu` and `libc`, not by whether a system has WebKitGTK or how new its glibc is. It would be two more packages to publish and to trust. A server gets about 2.4 MB that it doesn't use. Nothing runs while installing and `flab` doesn't link to the window, so a system without its libraries installs and uses Flab all the same.

**The launcher becomes the program.** It replaces itself with `flab` (`process.execve`), so signals, the terminal and the exit code are those of `flab`, and no second process stays. It needs Node 22.15 or newer.

**Linux with glibc first.** `flab` is linked against glibc 2.28, the oldest that Node runs on. A static build with musl would also run on Alpine, but there `raise` and `abort` use a system call that [the lock](0075-where-typescript-runs.md) of an extension refuses. A limit then ends the process without its reason, and four tests of the lock fail ([experiment 78](../experiments/0078-flab-linked-statically-with-musl.md)). macOS and Windows come later. On Windows, WSL works as Linux does.

**The window is built on Ubuntu 22.04,** the oldest Ubuntu with the WebKitGTK that it links to, which zig can't stand in for. It needs glibc 2.34 or newer, and the build fails if it needs more than the 2.35 of that system ([experiment 86](../experiments/0086-does-the-window-come-with-npm-install.md)).

**Publishing.** GitHub Actions builds each processor on its own machine, installs the packed packages in clean containers and uses them, and only then publishes, from a tag `v<version>`. It signs in to npm with [trusted publishing](https://docs.npmjs.com/trusted-publishers), so there is no token, and npm records where each package was built. A GitHub release has the programs as archives, with checksums. The version is in one place, the Cargo workspace. A prerelease goes to the npm tag `next`, any other version to `latest`.

**No notice of new versions.** `flab` asks nobody by itself. npm says what is outdated.

## Alternatives

| Option | Why not |
| --- | --- |
| Download the program in an install script | npm, pnpm and Bun block them, and the download has no checksum of the registry |
| A package of its own for the window | It can't be picked by what matters, see above |
| One package with the programs of all systems | Everybody would download every program, about 33 MB for each |
| A launcher that starts `flab` and waits | It has to pass on every signal and the exit code, and a Ctrl+C reaches `flab` twice if it does |
| Static build with musl | Changes to the lock only for one C library, see above. It can come later, as a package of its own |
| A token for npm in GitHub | It can be stolen, and lasts until somebody takes it back |

## Consequences

`npm install -g @forkline/flab` and `npx @forkline/flab` work on Linux. Alpine and other systems with musl get a message, not a program. A program that manages Flab, such as systemd, has to start `flab` and not `npx`, which doesn't pass a signal through to it.

Still open: Alpine, macOS and Windows, packages of Linux distributions, and signatures for the archives on GitHub.

## See also

[Releasing](../releasing.md)

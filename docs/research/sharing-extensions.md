# How others share extensions

Read on 24 December 2026 · Led to [0072](../decisions/0072-what-an-extension-is-made-of.md#adding)

## What it means for Lab

- **Git is enough for the code.** Claude Code, Zed, Raycast, Homebrew and the Open Factory Spec all start from it.
- **What makes people add and publish is one step:** one command or click, and a list with pictures. Raycast opens the pull request for you.
- **Safety is mostly the work of the list, and not of each person who installs.** npm checks new versions before others get them, and many people wait a few days for new versions.
- **A good name isn't enough.** Authors who were known for years had their keys stolen. So a list also needs a way to take a version back on every computer.

## What there is

| | Where the code is | How a version is fixed | Watch out |
| --- | --- | --- | --- |
| [Claude Code](https://code.claude.com/docs/en/plugins/marketplace-reference) | Git repositories. A "marketplace" is a file with a list. | A full commit in `sha`, a branch or tag in `ref`. With both, the commit counts. | Without a commit, it follows a branch |
| [Zed](https://zed.dev/docs/extensions/publishing/publishing-guide) | Each one in its own Git repository. A central repository has them as submodules, and adding one is a pull request. | The submodule's commit, and a version | One queue for everybody. Code is Rust, compiled to WebAssembly. |
| [Raycast](https://developers.raycast.com/basics/prepare-an-extension-for-store) | One public repository for all, under the MIT licence | `npm run publish` opens the pull request. After the review it is in the store. | People review one after the other, so authors wait. Companies can have a private store. |
| [Homebrew](https://docs.brew.sh/Taps) | Anyone's Git repository can be a "tap" | The formula in the tap | Follows the tap when you update |
| [Open Factory Spec](https://github.com/warpdotdev/open-factory-spec/blob/main/SPEC.md) 0.2.0 | `imports/<alias>.yaml` with an owner and repository. Or `warp/<name>@^1`, which only Warp hosts. | A commit, a tag or a branch. Without one, it follows the default branch. | We found no lock file, digest or signature |

**The Open Factory Spec** also separates a shared part from the right to run it: using one "does not grant access to repositories, credentials, or integrations". A factory can change some fields of a shared worker and still get its updates. Warp described this on [16](https://www.warp.dev/blog/package-management-for-factory-components) and [22 December 2026](https://www.warp.dev/blog/shared-factory-components).

**Compiled programs:** the GitHub command line finds the right file in a release [by the end of its name](https://docs.github.com/en/github-cli/github-cli/creating-github-cli-extensions), such as `linux-amd64`. An extension can also be a script. GitHub has an [action](https://deepwiki.com/cli/gh-extension-precompile) that builds and uploads all systems.

**WebAssembly:** Zed's extensions are Rust, compiled for `wasm32-wasip2`, so one file works on every system. For JavaScript inside WebAssembly, others report [about 8 MB for each](https://github.com/bytecodealliance/componentizejs) with one engine and [about 1.9 MB](https://github.com/bytecodealliance/ComponentizeJS/issues/291) with QuickJS. Not measured by us yet.

## What went wrong elsewhere

Open VSX is the open list of extensions for editors like VS Code. In 2026:

| What happened | What a list can do |
| --- | --- |
| Known extensions of a real author [got malicious versions](https://thehackernews.com/2026/02/open-vsx-supply-chain-attack-used.html), probably with a stolen key | Check each version, and wait a little before others get it |
| Harmless extensions [named malicious ones as something they need](https://www.infoworld.com/article/4145589/open-vsx-extensions-hijacked-glassworm-malware-spreads-via-dependency-abuse-2.html), and the editor installed those too | Show everything that comes along, and check it the same way |
| [77 extensions](https://thehackernews.com/2026/08/open-vsx-removes-77-malicious-evil-twin.html) pretended to be known ones | Names belong to accounts, and names that look alike are refused |
| Taking them off the list didn't remove them from computers | Lab has to ask the list, and turn it off |

**npm's answer in 2026:** a new version can wait for its author's second yes, and that isn't possible [until a scan has ended](https://hidekazu-konishi.com/entry/publishing_npm_and_pypi_packages_without_long_lived_tokens.html). People can also set [a minimum age](https://cooldowns.dev/) for what they install, often 3 to 7 days. A proof of where a package was built doesn't say that it's harmless.

## From the earlier design

| Idea | Now |
| --- | --- |
| Exact release, origin and digest. Opening something installs nothing. | Kept |
| Never update silently | Changed: the list checks versions, and updates come by themselves |
| Trusting a program, a folder and an account are different decisions | Simplified: one yes for each extension, none for trusted authors |
| Follow the updates of a team, or make your own copy | Kept, in a simple form |
| A shared format can exist without the tool that invented it. Anyone publishes, some recommend, you decide. | Taken up again |
| Send only what was chosen, from an empty folder, never your own history | Taken up again |
| A verified, private copy for each system, without changing the computer | Kept for programs. WebAssembly makes it one file. |
| Extensions without code | Kept for panels, not for connectors |
| A solver for versions, a lock for every platform, checking what a system has installed | Left out. An extension can name others, without ranges of versions. |
| Merging a newer base with personal changes | Left out. [0015](../decisions/0015-three-ways-to-make-a-tool.md#your-copy-of-a-flab-tool-is-your-tool-and-takes-the-place-of-the-original) decided against it, and Git can do it. |

Not read: the schemas of the Open Factory Spec, how Claude Code decides about updates, and the original reports about Open VSX. The news, npm and Raycast are from summaries of a search.

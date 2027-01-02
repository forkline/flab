default:
    @just --list

# What `flab-app`, the program of Flab's window, is built with. Everything else builds without it.
webkit := `pkg-config --atleast-version=2.42 webkit2gtk-4.1 2>/dev/null && echo here || echo missing`
no_webkit := "WebKitGTK 4.1, 2.42 or later, isn't here, so flab-app is left out: Flab without its own window"

# What a window does at a limit, with one that is lower than in a build for others. The usual build
# comes after it and takes its place.
limits := "cargo test --package flab-app --features automation --test window -- too_much_memory another_name"

# Run all tests. `args` go to `cargo test`, such as `--no-fail-fast`
test *args:
    cargo test --workspace --exclude flab-app {{ args }}
    @{{ if webkit == "here" { limits + " && cargo test --package flab-app" } else { "echo " + quote(no_webkit) } }}

# Record again what the real OpenCode and Claude Code say, which the tests play. Needs both programs,
# and no account (docs/experiments/0166-recordings-of-the-real-engines.md)
record-engines:
    cargo build --package flab --example tape
    cargo test --package flab --test recordings record -- --ignored --nocapture

# Check the formatting before each commit and merge, with `.githooks`. It counts for all worktrees
hooks:
    git config core.hooksPath .githooks

# Check formatting and lints
lint: old-name
    cargo fmt --all --check
    cargo clippy --workspace --exclude flab-app --all-targets -- -D warnings
    @{{ if webkit == "here" { "cargo clippy --package flab-app --all-targets -- -D warnings && cargo clippy --package flab-app --all-targets --features automation -- -D warnings" } else { "echo " + quote(no_webkit) } }}

# The name before Flab doesn't come back into tracked files. These may still have it:
# - docs/experiments, docs/research and docs/design/prototypes, which say what was true then,
#   and paths that lead to one of their files
# - licences, which name others
# - "factory lab", which Flab is short for, and the first sentence of the README, which plays with it
# - hashes of npm packages, which are random letters
# - words that only look like it, such as GitLab, OKLab, label and collaborate
old-name:
    @! { git ls-files -- {{ today }}; git grep -nIP '{{ old }}' -- {{ today }}; } | sed -E '{{ kept }}' | grep -P '{{ old }}'

# Written as `l[a]b`, so that the check doesn't find itself.
old := '(?<![A-Za-z])l[a]b(?=s?(?![a-z]))|(?<![A-Z])(?<!Git)(?<!Jupyter)L[a]b(?=s?(?![a-z]))|(?<![A-Z])L[A]B(?=S?(?![A-Z]))|\\[ntr]l[a]b(?![a-z])'
today := "':!docs/experiments' ':!docs/research' ':!docs/design/prototypes' ':!*LICENSE*'"
kept := 's~(experiments|research|prototypes)/[A-Za-z0-9._#-]*~~g; s~[Ff]actory l[a]b~~g; s~the l[a]b where you build~~g; s~integrity: sha[0-9]+-[^}]*~~g'

# Build `flab` with the page and the tools inside, and `flab-app`, its window. Needs Node and pnpm
build:
    pnpm --dir ui install --frozen-lockfile
    pnpm --dir ui build
    FLAB_REQUIRE_PAGE=1 cargo build --release --package flab
    @{{ if webkit == "here" { "cargo build --release --package flab-app" } else { "echo " + quote(no_webkit) } }}

# Serve Flab with the page and the tools from the `ui` folder, which has to be built first
serve *args:
    cargo run --package flab -- serve --ui ui {{ args }}

# Release `version`: a branch `release/v<version>`, its pull request and auto-merge (docs/releasing.md)
release *args:
    node packaging/release.mjs {{ args }}

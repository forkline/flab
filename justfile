default:
    @just --list

# Run all tests
test:
    cargo test --workspace

# Check formatting and lints
lint: old-name
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings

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

# Build `flab` with the page and the tools inside. Needs Node and pnpm
build:
    pnpm --dir ui install --frozen-lockfile
    pnpm --dir ui build
    FLAB_REQUIRE_PAGE=1 cargo build --release --package flab

# Serve Flab with the page and the tools from the `ui` folder, which has to be built first
serve *args:
    cargo run --package flab -- serve --ui ui {{ args }}

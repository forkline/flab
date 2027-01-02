#!/bin/bash
# The tests of needed-checks.sh, and of what check.yml does with its answers. Needs Git and jq.
#
#   bash .github/needed-checks-test.sh
set -euo pipefail
cd "$(dirname "$0")/.."
sort=$PWD/.github/needed-checks.sh
workflow=.github/workflows/check.yml
failed=0

wrong() {
  printf 'wrong: %s\n' "$*" >&2
  failed=1
}

# The jobs that are needed, in one line, or `none`.
needed() {
  local answers job said=''
  answers=$(bash "$sort")
  for job in rust window ui webkit; do
    case $(grep "^$job=" <<<"$answers") in
    "$job=not-needed") ;;
    "$job=needed") said+="$job " ;;
    *) said+="no-answer-for-$job " ;;
    esac
  done
  said=${said% }
  echo "${said:-none}"
}

# expect <jobs> <changed path>...
expect() {
  local want=$1 got
  shift
  got=$({ [ $# -eq 0 ] || printf '%s\0' "$@"; } | needed)
  [ "$got" = "$want" ] || wrong "$(printf '%q ' "$@")needs '$want', got '$got'"
}

all='rust window ui webkit'
rust='rust window ui'
page='ui webkit'

# Documents.
expect none docs/plan.md README.md AGENTS.md docs/decisions/0001-flab-runs-factories.md
expect none docs/media/flab.gif docs/media/social.png docs/a.jpg docs/a.jpeg docs/a.svg docs/a.webp
for file in CHANGELOG.md docs/blocks-in-answers.md docs/connectors.md docs/design/README.md \
  docs/extensions.md docs/design/prototypes/live-queue.html README.MD; do
  expect "$all" "$file"
done

# Rust, and no change of the page.
expect "$rust" crates/flab/src/main.rs
expect "$rust" Cargo.toml Cargo.lock
expect "$rust" crates/flab-core/src/blocks/few.md docs/plan.md

# What of the page no Rust reads.
expect "$page" ui/tests/core/talk.spec.ts
expect "$page" ui/bench/bench.ts
expect "$page" ui/shell/src/App.svelte docs/plan.md
expect "$all" ui/shell/src/App.svelte crates/flab/src/main.rs

# The rest of the page.
for file in ui/tool/src/index.ts ui/tools/runs/src/main.ts ui/shell/server/first.js \
  ui/shell/package.json ui/package.json ui/pnpm-lock.yaml ui/playwright.config.ts \
  ui/themes/paper.yaml ui/README.md; do
  expect "$all" "$file"
done

# Everything else, known or not.
for file in .github/workflows/check.yml .github/needed-checks.sh .github/x.md packaging/release.mjs \
  packaging/npm/README.md connectors/github/main.ts examples/factories/feature/factory.yaml \
  vendor/README.md justfile LICENSE renovate.json5 .gitignore something/new mydocs/a.md; do
  expect "$all" "$file"
  expect "$all" docs/plan.md "$file"
done

# A file that is called like a known folder, and a folder like a known file.
for file in crates docs ui ui/tests ui/bench ui/shell/src Cargo.toml/x docs.md/x.rs; do
  expect "$all" "$file"
done

# No files.
expect "$all"
expect "$all" ''

# Odd names: they are data, whatever is in them.
odd=$'docs/a b\n$(exit 1) `exit 1`; "q".md'
expect none "$odd" '*.md' '-n.md' $'docs/new\nline.md'
expect "$all" "$odd" $'docs/x.md\nui/tests/y.ts'
expect "$rust" $'crates/new\nline.rs'
expect "$all" $'crates\n/x.rs'
expect "$all" $'docs/plan.md\n'
[ "$(printf 'docs/a.md\0crates/x.rs' | needed)" = "$rust" ] || wrong 'a last name without a NUL'

# Renamed and deleted files, as the workflow asks Git for them.
repo=$(mktemp -d)
trap 'rm -rf "$repo"' EXIT
(
  cd "$repo"
  git init -q
  mkdir -p crates docs ui/tests ui/tool
  for file in crates/a.md crates/b.rs docs/c.md ui/tool/d.ts ui/tests/e.ts; do
    echo "$file" >"$file"
  done
)
commit() {
  git -C "$repo" add -A
  git -C "$repo" -c user.name=test -c user.email=test@test -c commit.gpgsign=false commit -qm "$1"
}
changed() { # <jobs> <what was done>
  commit "$2"
  local got
  got=$(git -C "$repo" diff --name-only --no-renames --ignore-submodules=none -z 'HEAD^1' HEAD | needed)
  [ "$got" = "$1" ] || wrong "$2 needs '$1', got '$got'"
}
commit start
git -C "$repo" mv crates/a.md docs/a.md
changed "$rust" 'a file moved out of crates/'
git -C "$repo" mv ui/tool/d.ts ui/tests/d.ts
changed "$all" 'a file moved out of ui/tool/'
git -C "$repo" rm -q docs/c.md
changed none 'a deleted document'
git -C "$repo" rm -q ui/tests/e.ts
changed "$page" 'a deleted test of the page'
git -C "$repo" rm -q crates/b.rs
changed "$rust" 'a deleted file of Rust'

# The folders that leave Rust out: no Rust names them in a path.
if git grep -nE '"[^"]*ui/(tests|bench|shell/src)' -- '*.rs'; then
  wrong 'Rust reads a folder that needed-checks.sh leaves it out for'
fi

# The condition of each job.
for job in rust window ui webkit; do
  condition="if: \${{ !cancelled() && needs.changes.outputs.$job != 'not-needed' }}"
  grep -qF "$condition" <<<"$(sed -n "/^  $job:\$/,/runs-on:/p" "$workflow")" ||
    wrong "the job $job doesn't ask whether it is needed"
done

# The condition of "All checks", as it is in the workflow.
condition=$(sed -n "/^ *jq -e '\$/,/^ *' <<<\"\$NEEDS\"/p" "$workflow" | sed '1d;$d')
[ -n "$condition" ] || wrong "the condition of All checks isn't where it was"

# all_checks <pass|fail> <what> <jq filter that changes the answers of a run that needed everything>
all_checks() {
  local got=pass
  jq -n '
    {changes: {result: "success", outputs: {rust: "needed", window: "needed", ui: "needed", webkit: "needed"}},
     lint: {result: "success"}, rust: {result: "success"}, window: {result: "success"},
     ui: {result: "success"}, webkit: {result: "success"}}' |
    jq "$3" | jq -e "$condition" >/dev/null || got=fail
  [ "$got" = "$1" ] || wrong "All checks: $2 has to $1"
}
skip() { # <job>
  echo ".changes.outputs.$1 = \"not-needed\" | .$1.result = \"skipped\""
}

all_checks pass 'everything ran' .
all_checks pass 'a push, with no answers' '.changes.outputs = {}'
all_checks pass 'only lint ran' "$(skip rust) | $(skip window) | $(skip ui) | $(skip webkit)"
all_checks pass 'WebKit was left out' "$(skip webkit)"
all_checks pass 'a job ran that did not have to' '.changes.outputs.rust = "not-needed"'
for job in rust window ui webkit; do
  all_checks fail "$job skipped without permission" ".$job.result = \"skipped\""
  all_checks fail "$job skipped, another one not needed" \
    "$(skip rust) | $(skip webkit) | .$job.result = \"skipped\" | .changes.outputs.$job = \"needed\""
  all_checks fail "$job skipped with an empty answer" ".$job.result = \"skipped\" | .changes.outputs.$job = \"\""
  all_checks fail "$job skipped with another word" ".$job.result = \"skipped\" | .changes.outputs.$job = \"false\""
  all_checks fail "$job failed though not needed" "$(skip "$job") | .$job.result = \"failure\""
  all_checks fail "$job cancelled though not needed" "$(skip "$job") | .$job.result = \"cancelled\""
  for result in failure cancelled skipped; do
    all_checks fail "changes $result and $job skipped" "$(skip "$job") | .changes.result = \"$result\""
  done
done
all_checks fail 'changes failed and everything ran' '.changes.result = "failure"'
all_checks fail 'no answers and a job skipped' '.changes.outputs = {} | .ui.result = "skipped"'
all_checks fail 'lint skipped' '.lint.result = "skipped" | .changes.outputs.lint = "not-needed"'
all_checks fail 'lint failed' '.lint.result = "failure"'

[ "$failed" = 0 ] && echo 'needed-checks: all tests passed'
exit "$failed"

#!/bin/bash
# Says which of the slow jobs of "Check" a pull request needs, one answer in a line, such as
# `webkit=not-needed`. Any other answer than `not-needed` runs the job. It reads the changed paths
# from its input, each ended by a NUL:
#
#   git diff --name-only --no-renames -z main... | bash .github/needed-checks.sh
#
# Without renames, a file that moved is one that went and one that came, and both count. A path that
# isn't known here needs everything, and so does an empty list. See docs/releasing.md, and
# needed-checks-test.sh beside this.
set -eu

# Each is set by its name, and read by it at the end.
# shellcheck disable=SC2034
rust='' window='' ui='' webkit='' any=''

need() {
  local job
  for job; do printf -v "$job" needed; done
}

while IFS= read -r -d '' file || [ -n "$file" ]; do
  any=yes
  case $file in
  # Documents that tests or the release read. One that something comes to read belongs here.
  CHANGELOG.md | docs/blocks-in-answers.md | docs/connectors.md | docs/design/README.md | \
    docs/extensions.md) need rust window ui webkit ;;
  # The documents: Markdown and pictures below docs/. They need none of the four.
  docs/*.md | docs/*.gif | docs/*.jpg | docs/*.jpeg | docs/*.png | docs/*.svg | docs/*.webp) ;;
  # What no Rust test, build script or `include_*` reads. The tests of the links walk all of ui/,
  # and `lint` runs them for every change.
  ui/tests/* | ui/bench/* | ui/shell/src/*) need ui webkit ;;
  # Rust. WebKit is left to main: the page is the same, and Chromium tries it with the change.
  crates/* | Cargo.toml | Cargo.lock) need rust window ui ;;
  # Whatever else is in a folder, the rest of ui/ too.
  */*) need rust window ui webkit ;;
  # Markdown at the root is a document.
  *.md) ;;
  *) need rust window ui webkit ;;
  esac
done

[ -n "$any" ] || need rust window ui webkit
for job in rust window ui webkit; do
  echo "$job=${!job:-not-needed}"
done

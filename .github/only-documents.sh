#!/bin/bash
# Says whether a list of changed files has nothing but documents in it: `true` or `false`. A pull
# request that does leaves out the slow checks, see docs/releasing.md. It reads the paths from its
# input, each ended by a NUL:
#
#   git diff --name-only --no-renames -z main... | bash .github/only-documents.sh
#
# Without renames, a file that moved is one that went and one that came, and both count. An empty list
# is `false`, and when in doubt a file is code.
set -eu
only=
while IFS= read -r -d '' file || [ -n "$file" ]; do
  case $file in
  # The tests or the release read these. A document that something comes to read belongs here.
  CHANGELOG.md | docs/blocks-in-answers.md | docs/connectors.md | docs/design/README.md | \
    docs/extensions.md) only=false ;;
  # Below docs/: Markdown and pictures.
  docs/*.md | docs/*.gif | docs/*.jpg | docs/*.jpeg | docs/*.png | docs/*.svg | docs/*.webp)
    only=${only:-true}
    ;;
  # Whatever else is in a folder, Markdown too.
  */*) only=false ;;
  # At the root: Markdown.
  *.md) only=${only:-true} ;;
  *) only=false ;;
  esac
done
echo "${only:-false}"

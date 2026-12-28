#!/bin/sh
# Says what a run of the release workflow does, as outputs of its first job: whether it builds, and
# whether it publishes. It publishes after the checks of a push to `main` passed, if the version of
# Cargo.toml has no tag yet. A run by hand only tries. See docs/releasing.md.
#
# From the event: GITHUB_EVENT_NAME, GITHUB_SHA, the commit that this run is of and that its
# provenance names, and CHECKED_SHA, the commit whose checks passed.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
version=$(node "$here/version.mjs")
out=${GITHUB_OUTPUT:-/dev/stdout}

plan() { # <build> <publish> <why>
  echo "::notice::$3"
  printf 'build=%s\npublish=%s\nversion=%s\n' "$1" "$2" "$version" >>"$out"
  exit 0
}

case $GITHUB_EVENT_NAME in
workflow_dispatch)
  plan true false "a trial of $version, which publishes nothing"
  ;;
workflow_run) ;;
*)
  echo "nothing releases on $GITHUB_EVENT_NAME" >&2
  exit 1
  ;;
esac

# The provenance of the packages names GITHUB_SHA, the head of main when this run started. So only
# that commit is released, and the checks of a newer one start their own run.
if [ "$CHECKED_SHA" != "$GITHUB_SHA" ]; then
  plan false false "main has moved on from $CHECKED_SHA to $GITHUB_SHA, whose own checks decide"
fi
tag=$(git -C "$here/.." ls-remote origin "refs/tags/v$version")
if [ -n "$tag" ]; then
  plan false false "v$version is released already: nothing to do"
fi
node "$here/registry.mjs" same-commit "$GITHUB_SHA"
plan true true "releasing $version from $GITHUB_SHA"

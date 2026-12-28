#!/bin/sh
# Makes the tag `v<version>` and the release on GitHub with the archives, or finishes one that stopped
# half-way. The tag is at GITHUB_SHA: one that is at another commit is an error. Only the release
# workflow runs it.
#
#   sh packaging/github-release.sh <folder with the .tar.gz files>
set -eu
here=$(cd "$(dirname "$0")" && pwd)
version=$(node "$here/version.mjs")
tag=v$version
found=$(git -C "$here/.." ls-remote origin "refs/tags/$tag" "refs/tags/$tag^{}")
# The commit that the tag is at: for a tag with a message, the line with ^{}.
at=$(printf '%s\n' "$found" | awk '$2 ~ /\^\{\}$/ { peeled = $1 } { last = $1 } END { print peeled ? peeled : last }')
if [ -n "$at" ] && [ "$at" != "$GITHUB_SHA" ]; then
  echo "the tag $tag is at $at and this release is of $GITHUB_SHA: it isn't moved" >&2
  exit 1
fi

cd "$1"
sha256sum -- *.tar.gz >SHA256SUMS
prerelease=
case $version in *-*) prerelease=--prerelease ;; esac

# Makes the release, and with `--target` its tag.
create() {
  gh release create "$tag" --title "Flab $version" \
    --notes "What changed: https://github.com/$GH_REPO/blob/$tag/CHANGELOG.md" $prerelease "$@"
}

if ! gh release view "$tag" >/dev/null 2>&1; then
  if [ -n "$at" ]; then
    create --verify-tag
  else
    create --target "$GITHUB_SHA" || {
      echo "GitHub didn't make the release. The packages are on npm." >&2
      echo "It doesn't let a workflow make a tag at a commit whose workflows differ from those of main." >&2
      echo "Then push the tag yourself, and choose \"Re-run failed jobs\":" >&2
      echo "  git fetch origin && git tag $tag $GITHUB_SHA && git push origin $tag" >&2
      exit 1
    }
  fi
fi
gh release upload "$tag" --clobber -- *.tar.gz SHA256SUMS

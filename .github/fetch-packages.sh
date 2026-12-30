#!/bin/bash
# Downloads packages of Ubuntu into apt's cache on a runner of GitHub, so that the install that follows
# finds them there. The runner's mirror sometimes gives them at a crawl, which apt takes for working,
# so each try has a limit, and the tries after the first are from Ubuntu's own servers. See
# docs/experiments/0102-what-holds-up-installing-the-browser-on-github.md.
#
#   bash .github/fetch-packages.sh <package>...
#   bash .github/fetch-packages.sh --browser <browser>    what Playwright lacks for it
set -euo pipefail

# Ends only apt-get, its own child, and only while it gets lists or packages: nothing is installed
# here, so a try that is cut off leaves no lock and nothing half done, and the next goes on from what
# it got. Without --foreground, `timeout` would signal the whole process group.
limited() {
  sudo timeout --foreground --kill-after=10 "$@"
}

# The names of the packages that are asked for, one in a line.
wanted() {
  if [ "$1" != --browser ]; then
    printf '%s\n' "$@"
    return
  fi
  # It ends with 0 if nothing is missing, and with 1 if something is, or if it failed.
  local said names
  said=$(pnpm --dir ui exec playwright install-deps --dry-run "$2" 2>&1) && return
  names=$(sed -n '/^Missing system dependencies/,$s/^  \([a-z0-9][a-z0-9.+-]*\)$/\1/p' <<<"$said")
  if [ -z "$names" ]; then
    echo "$said" >&2
    return 1
  fi
  echo "$names"
}

fetch() {
  local names
  limited 120 apt-get update -qq || return
  names=$(wanted "$@") || return
  # One word each, and none if nothing is missing.
  # shellcheck disable=SC2086
  limited 300 apt-get install -qq -y --no-install-recommends --download-only $names
}

[ $# -gt 0 ] || {
  echo "usage: fetch-packages.sh <package>... | --browser <browser>" >&2
  exit 2
}
for try in 1 2 3; do
  if fetch "$@"; then exit 0; fi
  echo "::warning::try $try of 3 to download the packages failed or took too long"
  # The list of mirrors has the runner's own first.
  if [ -f /etc/apt/apt-mirrors.txt ]; then
    sudo sed -i '/azure\.archive\.ubuntu\.com/d' /etc/apt/apt-mirrors.txt
  fi
done
echo "::error::the packages couldn't be downloaded" >&2
exit 1

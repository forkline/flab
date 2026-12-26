#!/bin/sh
# Publishes the packed packages of a folder to npm: those with the program first, and `@forkline/flab`,
# which names them, last. A version that is there already is left, so this can run again after it
# stopped half-way. Only the release workflow runs it.
#
#   sh packaging/publish.sh <folder with the .tgz files>
set -eu
folder=$(cd "$1" && pwd)
version=$(node "$(dirname "$0")/version.mjs")
# A version such as 1.0.0-rc.1 is not what somebody gets who asks for no version.
case $version in
*-*) tag=next ;;
*) tag=latest ;;
esac

published() {
  [ "$(npm view "@forkline/$1@$version" version 2>/dev/null)" = "$version" ]
}

# Everything that is going to be published is there, before anything is.
for name in flab-linux-x64-gnu flab-linux-arm64-gnu flab; do
  [ -f "$folder/forkline-$name-$version.tgz" ] || {
    echo "there is no $folder/forkline-$name-$version.tgz" >&2
    exit 1
  }
done

for name in flab-linux-x64-gnu flab-linux-arm64-gnu flab; do
  if [ "$name" = flab ]; then
    # npm would install it without the program, if it can't be seen yet.
    for program in flab-linux-x64-gnu flab-linux-arm64-gnu; do
      tries=0
      until published "$program"; do
        tries=$((tries + 1))
        [ "$tries" -le 30 ] || {
          echo "@forkline/$program@$version can't be seen on npm" >&2
          exit 1
        }
        sleep 10
      done
    done
  fi
  if published "$name"; then
    echo "@forkline/$name@$version is there already"
  else
    npm publish "$folder/forkline-$name-$version.tgz" --access public --tag "$tag" --provenance
  fi
done

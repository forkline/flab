#!/bin/sh
# Installs the packed packages of a folder in clean containers, and uses them. By hand and in CI:
#
#   sh packaging/install-test/run.sh <folder with the .tgz files> [case ...]
#
# It needs Docker. FLAB_PLATFORM=linux/arm64 tries another processor with emulation, without what an
# emulated one can't do. It removes the images that it builds.
set -eu
packages=$(cd "$1" && pwd)
shift
here=$(cd "$(dirname "$0")" && pwd)
examples=$(cd "$here/../../examples" && pwd)
platform=${FLAB_PLATFORM:-}
cases=${*:-debian ubuntu alpine fedora oldest pnpm bun node22}

failed=
for name in $cases; do
  target=npm manager=npm node=node:lts-trixie-slim
  case $name in
    debian) base=$node ;;
    ubuntu) base=ubuntu:latest ;;
    alpine) node=node:lts-alpine base=$node ;;
    fedora) base=fedora:latest ;;
    # glibc 2.28, the oldest that the program is built for.
    oldest) base=almalinux:8 ;;
    pnpm) target=pnpm manager=pnpm base=$node ;;
    bun) target=with-bun manager=bun base=$node ;;
    # The oldest Node that the launcher takes.
    node22) node=node:22-trixie-slim base=$node ;;
    *) echo "no case $name" >&2 && exit 1 ;;
  esac
  image=flab-install-test:$name-$$
  echo "== $name ($base, $manager) $platform"
  if docker build --quiet ${platform:+--platform "$platform"} --target "$target" \
    --build-arg BASE="$base" --build-arg NODE="$node" --tag "$image" - <"$here/Dockerfile" >/dev/null &&
    docker run --rm ${platform:+--platform "$platform" --env FLAB_EMULATED=1} \
      --volume "$packages:/pkgs:ro" --volume "$here:/test:ro" --volume "$examples:/examples:ro" \
      "$image" timeout 900 node /test/check.mjs "$manager"; then
    :
  else
    failed="$failed $name"
  fi
  docker image rm "$image" >/dev/null 2>&1 || true
done
if [ -n "$failed" ]; then
  echo "failed:$failed" >&2
  exit 1
fi
echo "all passed"

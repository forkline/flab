#!/bin/sh
# Installs the packed packages of a folder in clean containers, and uses them. By hand and in CI:
#
#   sh packaging/install-test/run.sh <folder with the .tgz files> [case ...]
#
# It needs Docker. FLAB_PLATFORM=linux/arm64 tries another processor with emulation, without what an
# emulated one can't do, such as the window. FLAB_DOCKER_OPTS adds options to each `docker run`, such
# as limits. It removes the images that it builds.
#
# The cases without "window" in their name have none of the libraries of Flab's window, so there `flab`
# says why and opens the browser. Those with it have them, and a screen that nobody sees.
#
# WebKit's sandbox, without which Flab opens no window, makes namespaces of its own with `bwrap`. A
# container of Docker doesn't allow that: its system call filter refuses new namespaces and mounts, its
# AppArmor profile refuses mounts, and it hides parts of /proc, over which the kernel mounts no new one.
# The window cases lift these three for their own container, which holds nothing but the test and is
# removed after it. Never `--privileged`: it gets no capability and no device. On Ubuntu 23.10 and
# later, the computer that runs Docker also has to allow user namespaces, see the workflows.
set -eu
packages=$(cd "$1" && pwd)
shift
here=$(cd "$(dirname "$0")" && pwd)
examples=$(cd "$here/../../examples" && pwd)
platform=${FLAB_PLATFORM:-}
cases=${*:-debian ubuntu alpine fedora oldest pnpm bun node22}
if [ $# = 0 ] && [ -z "$platform" ]; then
  cases="$cases window window-oldest window-fedora no-sandbox"
fi

failed=
for name in $cases; do
  target=npm manager=npm node=node:lts-trixie-slim security=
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
    window) target=window manager=window base=$node ;;
    # The oldest system that the window is built for.
    window-oldest) target=window manager=window base=ubuntu:22.04 ;;
    window-fedora) target=window manager=window base=fedora:latest ;;
    # As `window`, in a container as Docker makes it, in which the sandbox can't start.
    no-sandbox) target=window manager=no-sandbox base=$node ;;
    *) echo "no case $name" >&2 && exit 1 ;;
  esac
  if [ "$manager" = window ]; then
    security='--security-opt seccomp=unconfined --security-opt apparmor=unconfined
      --security-opt systempaths=unconfined'
  fi
  image=flab-install-test:$name-$$
  echo "== $name ($base, $manager) $platform"
  if docker build --quiet ${platform:+--platform "$platform"} --target "$target" \
    --build-arg BASE="$base" --build-arg NODE="$node" --tag "$image" - <"$here/Dockerfile" >/dev/null &&
    docker run --rm ${platform:+--platform "$platform" --env FLAB_EMULATED=1} \
      $security ${FLAB_DOCKER_OPTS:-} \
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

#!/bin/sh
# Builds the `flab-app` that is shipped, Flab's own window. It links to the WebKitGTK of the system, so
# it can't be built like `flab`, against an old glibc with zig. Run this on Ubuntu 22.04, the oldest
# distribution that the window is for, or in a container of it, on the processor that it is for.
# Needs libwebkit2gtk-4.1-dev. See docs/decisions.
#
#   sh packaging/build-app.sh x86_64|aarch64
set -eu
cd "$(dirname "$0")/.."
cargo build --release --locked --package flab-app --target "$1-unknown-linux-gnu"
program=${CARGO_TARGET_DIR:-target}/$1-unknown-linux-gnu/release/flab-app
# Ubuntu 22.04 has glibc 2.35. A program that was built on a newer system would not start there.
symbols=$(objdump -T "$program")
needs=$(echo "$symbols" | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -n 1)
if [ "$(printf '%s\nGLIBC_2.35\n' "$needs" | sort -V | tail -n 1)" != GLIBC_2.35 ]; then
  echo "$program needs $needs, and Ubuntu 22.04 has GLIBC_2.35" >&2
  exit 1
fi
echo "$program needs $needs"

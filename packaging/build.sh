#!/bin/sh
# Builds the `flab` that is shipped: against glibc 2.28, the oldest that Node runs on. Not with musl,
# whose way of ending a process the lock of an extension refuses. See docs/decisions.
# The page has to be built. Needs cargo-zigbuild and zig.
#
#   sh packaging/build.sh x86_64|aarch64
set -eu
cd "$(dirname "$0")/.."
FLAB_REQUIRE_PAGE=1 cargo zigbuild --release --locked --package flab --target "$1-unknown-linux-gnu.2.28"

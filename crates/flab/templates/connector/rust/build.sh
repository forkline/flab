# Builds `main.wasm` from the code here. Run it with `sh` and its path, from anywhere, such as
# `sh connectors/tasks/build.sh` in your Flab repository.
#
# It needs Rust from https://rustup.rs, and once:
#
#   rustup target add wasm32-unknown-unknown
#   cargo install wasm-tools --version 1.264.0 --locked
#
# `wasm32-unknown-unknown` and not a target of WASI, because Flab gives nothing of WASI.
set -eu
cd "$(dirname "$0")"
# Keeps the folders of your computer out of `main.wasm`.
RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$(pwd)=/connector" \
  cargo build --release --target wasm32-unknown-unknown --target-dir .target
wasm-tools component new .target/wasm32-unknown-unknown/release/connector.wasm -o main.wasm
# What it was built from, so that `flab check` can tell when the code has changed since.
find Cargo.toml src flab-connector -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum > built-from.sha256
echo "Built main.wasm. Check it with: flab check $(pwd)"

#!/bin/bash
set -e

cd "$(dirname "$0")"

. "$HOME/.cargo/env"

export RUST_LOG=info

cargo build --release

./target/release/ai00-salvo

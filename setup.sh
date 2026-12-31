#!/bin/sh
set -eu
cd "$(dirname "$0")"
if ! command -v cargo >/dev/null 2>&1; then
    echo 'Install Rust from https://rustup.rs and run this script again.' >&2
    exit 1
fi
cargo run --locked -p accord-protocol --example channel

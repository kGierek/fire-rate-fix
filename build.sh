#!/bin/sh
# Rust and mingw-w64 on Linux: target/x86_64-pc-windows-gnu/release/FireRateFix.dll is the .asi.
cd "$(dirname "$0")" && RUSTC_BOOTSTRAP=1 RUSTFLAGS=-Clink-arg=-static exec cargo build --release --target x86_64-pc-windows-gnu -Zbuild-std=std,panic_unwind "$@"

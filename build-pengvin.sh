#!/bin/sh
set -eu
sdk=${1:?Pass the path to the PengVIn crates/pengvin-mod directory}
sdk=$(cd "$sdk" && pwd)
cd "$(dirname "$0")"
out=target/pengvin
mkdir -p "$out/fire-rate-fix"

# The SDK has no third-party dependencies. Keep the Windows Cargo build separate.
rustc --edition=2024 -O --crate-type=rlib --crate-name=pengvin_mod \
    "$sdk/src/lib.rs" -o "$out/libpengvin_mod.rlib"
build() {
    rustc --edition=2024 --crate-name=fire_rate_fix pengvin/lib.rs \
        --extern "pengvin_mod=$out/libpengvin_mod.rlib" "$@"
}
build --test -o "$out/tests"
"$out/tests"
build -O --crate-type=cdylib -o "$out/fire-rate-fix/fire.so"
cp pengvin/mod.toml "$out/fire-rate-fix/"

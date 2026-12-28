#!/bin/sh
set -eu
sdk=${1:?Pass the path to the PengVIn crates/pengvin-mod directory}
sdk=$(cd "$sdk" && pwd)
cd "$(dirname "$0")"
out=target/pengvin
mkdir -p "$out/fire-rate-fix"

# The SDK has no third-party dependencies. Keep the Windows Cargo build separate.
# The remapped prefixes keep local paths out of the library.
rust() {
    rustc --edition=2024 --remap-path-prefix="$sdk=pengvin-mod" \
        --remap-path-prefix="$(rustc --print sysroot)/lib/rustlib/src/rust=rust" "$@"
}
rust -O --crate-type=rlib --crate-name=pengvin_mod \
    "$sdk/src/lib.rs" -o "$out/libpengvin_mod.rlib"
build() {
    rust --crate-name=fire_rate_fix pengvin/lib.rs \
        --extern "pengvin_mod=$out/libpengvin_mod.rlib" "$@"
}
build --test -o "$out/tests"
"$out/tests"
build -O -C strip=symbols --crate-type=cdylib -o "$out/fire-rate-fix/fire.so"
cp pengvin/mod.toml pengvin/README.md LICENSE "$out/fire-rate-fix/"
cp "$sdk/LICENSE" "$out/fire-rate-fix/LICENSE-pengvin-mod"

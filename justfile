check: fmt clippy wasm test web features doc

fmt:
    cargo fmt --all --check

clippy:
    cargo clippy --workspace --all-targets --features web -- -D warnings

wasm:
    cargo clippy -p df-aster-core --no-default-features --features sign,web --target wasm32-unknown-unknown -- -D warnings

# Unit, conformance and mocked suites; the live suite is skipped here.
test:
    cargo test --workspace
    cargo test -p df-aster-core --features offline --lib -- offline

# Against Aster, read only: every public read and market stream, each held against its
# recording. Run by hand.
live:
    cargo test -p df-aster-core --test live -- --ignored --test-threads 1

# Line coverage of the unit, conformance and mocked suites.
cover:
    cargo llvm-cov -p df-aster-core --summary-only

# The browser transport, run as wasm in Node through wasm-bindgen's test runner.
web:
    cargo test -p df-aster-core --no-default-features --features sign,web --target wasm32-unknown-unknown --lib

# Without `sign`, nothing pulls in the curve.
features:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo clippy -p df-aster-core --no-default-features -- -D warnings
    cargo clippy -p df-aster-core --no-default-features --target wasm32-unknown-unknown -- -D warnings
    if cargo tree -p df-aster-core --no-default-features -e no-dev --target all | grep -q ' k256 v'; then
        echo "df-aster-core pulls in k256 without sign" >&2
        exit 1
    fi

doc:
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features

# The copied utils (decimals, hex, address, keccak) against df-hyperliquid-core and the other copy, at
# main on GitHub. Needs the network; run by CI on every push and once a day.
drift:
    python3 drift/check.py

# Store the current differences as the accepted ones, after a difference is made on purpose.
drift-accept:
    python3 drift/check.py --update

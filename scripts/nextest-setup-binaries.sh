#!/bin/bash
# Nextest setup script (wired in .config/nextest.toml): build the
# ashworks-compat multicall binary for tests that spawn another
# package's binary at run time (ash-compiler watch tests,
# golden-harness fabricated parity, ash-transplant e2e). A scoped
# `cargo nextest run -p ash-compiler` builds only that package's
# test binaries, so the spawned binary is absent on a cold target
# unless it is built here, before any test runs.
#
# `--profile test` matches the profile nextest builds test
# binaries (and their dependencies) with, so their artifacts are
# reused and the binary lands in the same debug/ output dir; the
# cargo invocation is a fast no-op when the binary is fresh.
# Honors CARGO_TARGET_DIR / CARGO_INCREMENTAL from the caller
# environment (cargo metadata resolves the effective target dir).
set -u
cargo_bin="${CARGO:-cargo}"
"$cargo_bin" build --profile test -p ashworks-compat --bin ashworks-compat || exit 1
target_dir="$("$cargo_bin" metadata --format-version 1 --no-deps | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')"
if [ -z "$target_dir" ]; then
    echo "nextest-setup-binaries: cargo metadata gave no target_directory" >&2
    exit 1
fi
bin="$target_dir/debug/ashworks-compat"
if [ ! -x "$bin" ]; then
    echo "nextest-setup-binaries: ashworks-compat not found at $bin after build" >&2
    exit 1
fi
# Expose the built path to the tests this script runs for.
# Explicit caller overrides win (same precedence the test-side
# lookups already give ASH_CLASSIC_BIN / CARGO_BIN_EXE_*).
if [ -n "${NEXTEST_ENV:-}" ]; then
    if [ -z "${CARGO_BIN_EXE_ashworks-compat:-}" ]; then
        echo "CARGO_BIN_EXE_ashworks-compat=$bin" >> "$NEXTEST_ENV"
    fi
    if [ -z "${ASH_CLASSIC_BIN:-}" ]; then
        echo "ASH_CLASSIC_BIN=$bin" >> "$NEXTEST_ENV"
    fi
fi

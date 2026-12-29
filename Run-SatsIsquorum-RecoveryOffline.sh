#!/usr/bin/env bash
# The new B6/F1 checkpoints only, never the older AllOffline suite or payments.
set -euo pipefail
ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
TOOLCHAIN=1.100.1
export RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true CARGO_TERM_COLOR=never
TOOLCHAIN_CMD=()
if command -v rustup >/dev/null 2>&1; then
    TOOLCHAIN_CMD=(rustup run "$TOOLCHAIN")
fi

usage() {
    printf '%s\n' 'Run-SatsIsquorum-RecoveryOffline.sh [--check | --guided | --help]' \
        '  --check   Report required tools only; do not run tests.' \
        '  --guided  Check prerequisites, allow one manual recheck, confirm before running.' \
        '  No options: run only the new B6/F1 offline checkpoints.' \
        'No Docker, network-dependent runners, historical suites, payments or automatic installs.'
}
manual_setup() {
    printf '%s\n' 'MISSING: Rust 1.100.1 with cargo, rustfmt and clippy.' \
        'Official installer: https://rustup.rs/' \
        'From a connected terminal, install manually:' \
        'rustup toolchain install 1.100.1 --profile minimal --component rustfmt --component clippy' \
        'If linking fails, install your distribution native compiler/linker manually.' >&2
}
required_check() {
    local cv rv
    if ! cv="$("${TOOLCHAIN_CMD[@]}" cargo --version)" ||
        ! rv="$("${TOOLCHAIN_CMD[@]}" rustc --version)" ||
        [[ "$cv" != "cargo $TOOLCHAIN "* && "$cv" != "cargo $TOOLCHAIN" ]] ||
        [[ "$rv" != "rustc $TOOLCHAIN "* && "$rv" != "rustc $TOOLCHAIN" ]]; then
        manual_setup
        return 1
    fi
    printf '%s\n' "$cv" "$rv"
    if ! "${TOOLCHAIN_CMD[@]}" cargo fmt --version || ! "${TOOLCHAIN_CMD[@]}" cargo clippy --version; then
        manual_setup
        return 1
    fi
    local suite
    for suite in satsisquorum-fair-queue satsisquorum-payment-observation satsisquorum-recovery-runner; do
        if [[ ! -f "$ROOT/experiments/$suite/Cargo.toml" || ! -f "$ROOT/experiments/$suite/Cargo.lock" ]]; then
            printf '%s\n' "MISSING: complete candidate checkout ($suite)" >&2
            return 1
        fi
    done
    printf '%s\n' 'PASS: required tools and manifests. The compiler/linker will be verified by the offline suite.'
}
if [[ "$#" -gt 1 ]]; then usage >&2; exit 2; fi
case "${1:-}" in
    --help) usage; exit 0 ;;
    --check) required_check; exit $? ;;
    --guided)
        [[ -t 0 ]] || { printf '%s\n' '--guided requires interactive input; use --check otherwise.' >&2; exit 2; }
        if ! required_check; then
            printf '%s\n' 'No install will be performed. Complete setup in another terminal. Reopen this terminal if PATH changes.'
            read -r -p 'Press Enter to recheck once (Ctrl+C to stop): ' _ || exit 1
            required_check
        fi
        printf '%s\n' 'Only B6/F1; no payments. Old reports are not modified.'
        read -r -p 'Press Enter to run (Ctrl+C to stop): ' _ || exit 1
        ;;
    '') required_check ;;
    *) usage >&2; exit 2 ;;
esac
exec "${TOOLCHAIN_CMD[@]}" cargo run --locked --offline --quiet --manifest-path "$ROOT/experiments/satsisquorum-recovery-runner/Cargo.toml"

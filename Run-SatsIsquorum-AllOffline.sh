#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
if [[ "${1:-}" == "--help" ]]; then
    printf '%s\n' 'Run-SatsIsquorum-AllOffline.sh [--repo-root PATH] [--output-root PATH]' \
      '  --check   Report installed prerequisites; do not run tests.' \
      '  --guided  Interactive prerequisite check with one manual recheck.' \
      'Strict locked/offline suite only. No Docker, GitHub Actions, real funds or relays.'
    exit 0
fi
export RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true
required_check() {
    if ! command -v rustup >/dev/null || ! command -v cargo >/dev/null; then
        printf '%s\n' 'MISSING: Rustup/Cargo. Official installer: https://rustup.rs/' >&2
        return 1
    fi
    if ! rustup run 1.100.1 cargo --version || ! rustup run 1.100.1 cargo fmt --version || ! rustup run 1.100.1 cargo clippy --version; then
        printf '%s\n' 'MISSING: pinned Rust 1.100.1 or rustfmt/clippy. Install manually from a connected terminal:' \
          'rustup toolchain install 1.100.1 --profile minimal --component rustfmt --component clippy' >&2
        return 1
    fi
    printf '%s\n' 'PASS: required Rust tools installed. Dependency cache and native compiler are checked when the offline suite runs.'
}
optional_check() {
    printf '%s\n' 'Optional/historical paths only (do not block the common Rust offline suite):'
    if command -v python3 >/dev/null; then
        python3 --version || true
        python3 -m pip --version || printf '%s\n' 'OPTIONAL: pip missing. https://pip.pypa.io/en/stable/installation/'
    else
        printf '%s\n' 'OPTIONAL: Python absent. https://www.python.org/downloads/'
    fi
    if command -v docker >/dev/null; then
        printf '%s\n' 'OPTIONAL: Docker CLI present; daemon not contacted.'
    else
        printf '%s\n' 'OPTIONAL: Docker absent. https://docs.docker.com/get-docker/'
    fi
    if [[ -n "${WSL_DISTRO_NAME:-}" ]]; then
        printf '%s\n' 'OPTIONAL: WSL environment indicated by environment variable.'
    else
        printf '%s\n' 'OPTIONAL: no WSL environment indicated; native Linux does not need WSL.'
    fi
    printf '%s\n' 'C compiler check (native Rust dependency builds):'
    if command -v cc >/dev/null; then printf '%s\n' 'cc command present; build is the definitive check.'
    else printf '%s\n' 'cc not found. If native compilation fails, install the distribution-provided compiler and linker manually.'; fi
}
case "${1:-}" in
    --check)
        [[ "$#" -eq 1 ]] || { printf '%s\n' 'Invalid options.' >&2; exit 2; }
        optional_check
        required_check
        exit $?
        ;;
    --guided)
        [[ "$#" -eq 1 ]] || { printf '%s\n' 'Invalid options.' >&2; exit 2; }
        [[ -t 0 ]] || { printf '%s\n' '--guided requires an interactive terminal; use --check otherwise.' >&2; exit 2; }
        optional_check
        if ! required_check; then
            printf '%s\n' 'No install will be performed. Complete the manual setup in another terminal. If PATH changes, reopen this terminal.'
            read -r -p 'Press Enter to recheck once (Ctrl+C to stop): ' _ || exit 1
            optional_check
            required_check
        fi
        printf '%s\n' 'Ready to run the same locked/offline suite. Missing dependency cache will stop with no download.'
        read -r -p 'Press Enter to run offline tests (Ctrl+C to stop): ' _ || exit 1
        shift

        ;;
esac
required_check
exec rustup run 1.100.1 cargo run --locked --offline --quiet --manifest-path "$ROOT/experiments/satsisquorum-offline-runner/Cargo.toml" -- "$@"

#!/usr/bin/env bash
# Common entry point for this project (adapted from the gizlet-dev
# skill's rust-dev.sh). Native build details stay behind this script.
set -euo pipefail

cd "$(dirname "$0")/.."
mode=${1:-}
if [[ $# -gt 0 ]]; then
    shift
fi

case "$mode" in
    run) exec cargo run --locked -p gizlet-poker "$@" ;;
    build) exec cargo build --locked -p gizlet-poker "$@" ;;
    # The poker-core tests need no raylib and no display, so they run
    # anywhere; the app crate is a thin shell over poker-core.
    test) exec cargo test --locked -p poker-core "$@" ;;
    package) exec bash scripts/package.sh "$@" ;;
    *)
        printf '%s\n' 'Usage: scripts/dev.sh {run|build|test|package} [arguments]' >&2
        exit 2
        ;;
esac

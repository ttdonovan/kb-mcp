#!/usr/bin/env bash
# The lint gate shared by `just ci` and CI: fmt, clippy, tests, shellcheck, advisories, dependency age.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."

cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
shellcheck scripts/ci/*.sh scripts/evals/*.sh plugins/*/scripts/*.sh
shellcheck -x -P SCRIPTDIR evals/*/_fixture/*.sh evals/*/*/seed.sh
cargo audit
scripts/ci/audit-review.sh .cargo/audit.toml
scripts/ci/crate-age.sh

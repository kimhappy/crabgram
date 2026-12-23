#!/usr/bin/env bash
# Generates projects from the template and checks them against the crates of this checkout.
# Runs in the dev shell, with `copier` in the path.

set -euo pipefail

crabgram="$(cd "$(dirname "$0")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$work/target}"

{
  echo '[patch."https://github.com/kimhappy/crabgram"]'

  for crate in "$crabgram"/crates/*/; do
    echo "$(basename "$crate") = { path = \"${crate%/}\" }"
  done
} > "$work/patch.toml"

check_project() {
  local project="$work/$1"
  shift

  copier copy --quiet --defaults --vcs-ref HEAD "$@" "$crabgram" "$project"

  (
    cd "$project"
    cargo fmt --all --check
    cargo clippy --config "$work/patch.toml" --workspace --all-targets -- -D warnings
    cargo test --config "$work/patch.toml" --workspace
  )
}

check_project plain
check_project styled --data styling=true --data channels=2

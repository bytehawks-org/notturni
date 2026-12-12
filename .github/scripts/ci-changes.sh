#!/usr/bin/env bash
# Decides which CI jobs a push needs. Prints one `name=true|false` line per area and, under GitHub
# Actions, appends them to $GITHUB_OUTPUT.
#
#   ci-changes.sh <base> <head>     compare two commits (the push range)
#   ci-changes.sh --all             everything true, full matrix included (release, weekly)
#   ci-changes.sh --all-areas       every area, PostgreSQL 16 only (manual run)
#
# Areas:
#   rust      Rust sources, manifests, migrations, Cargo files, the backend Dockerfile, the CI itself
#   frontend  frontend/
#   helm      helm/ and the chart tests
#   deps      lockfiles and supply-chain policy (cargo-deny)
#   versions  a COMPONENT version changed: Rust toolchain, Node/Next/React, PostgreSQL, NATS, Redis,
#             Garage, the database/bus/cache client crates, or the CI matrix. Turns on the full test
#             matrix (PostgreSQL 16, 17, 18). A plain version bump of Notturni does not count.
set -euo pipefail

emit() {
  echo "$1=$2"
  if [ -n "${GITHUB_OUTPUT:-}" ]; then echo "$1=$2" >> "$GITHUB_OUTPUT"; fi
}

if [ "${1:-}" = "--all" ] || [ "${1:-}" = "--all-areas" ]; then
  for area in rust frontend helm deps; do emit "$area" true; done
  emit versions "$([ "$1" = "--all" ] && echo true || echo false)"
  exit 0
fi

base=${1:?base commit}
head=${2:?head commit}
files=$(git diff --name-only "$base" "$head")

has() { grep -qE "$1" <<<"$files" && echo true || echo false; }

emit rust "$(has '^(crates|bins|modules)/|^Cargo\.(toml|lock)$|^\.cargo/|^deny\.toml$|^Dockerfile$|^\.github/(workflows/ci\.yml|scripts/)')"
emit frontend "$(has '^frontend/|^\.github/workflows/ci\.yml$')"
emit helm "$(has '^helm/|^bins/noct-api/tests/helm_chart\.rs$|^\.github/workflows/ci\.yml$')"
emit deps "$(has '^Cargo\.(toml|lock)$|^deny\.toml$|^\.cargo/audit\.toml$|^frontend/package(-lock)?\.json$')"

# Component versions: only the changed lines that name a component, never the Notturni images or the
# project version (bumped at every block).
version_lines=$(git diff --unified=0 "$base" "$head" -- \
    Dockerfile frontend/Dockerfile moderation/Dockerfile rust-toolchain.toml \
    'compose*.yaml' helm/notturni/values.yaml 'k8s/*.yaml' \
    frontend/package.json Cargo.toml .github/workflows/ci.yml \
  | grep -E '^[+-][^+-]' \
  | grep -vE '^[+-]\s*#' \
  | grep -viE 'notturni-(backend|frontend|moderation)|^[+-]\s*"?version"?\s*[:=]' \
  | grep -E 'RUST_VERSION|channel|^[+-]FROM |node:|node-version|"(next|react|react-dom|typescript)"|postgres|nats|redis|garage|sqlx|async-nats|aws-sdk-s3|pg:|full_matrix' \
  || true)
if [ -n "$version_lines" ]; then
  echo "component version lines changed:" >&2
  echo "$version_lines" >&2
  emit versions true
else
  emit versions false
fi

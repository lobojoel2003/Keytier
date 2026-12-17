#!/usr/bin/env bash
# Keytier version tool.
#   scripts/version.sh                 print the version
#   scripts/version.sh check [vX.Y.Z]  verify every manifest (and a tag) agree
#   scripts/version.sh bump X.Y.Z      set the version everywhere
#
# Sources of truth kept in step: Cargo.toml [workspace.package], the
# keytier-core workspace dependency, app/package.json and package-lock.json.
# app/src-tauri/tauri.conf.json reads its version from app/package.json.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo_version() { sed -n '/^\[workspace.package\]/,/^\[/{s/^version = "\(.*\)"/\1/p}' Cargo.toml; }
npm_version() { node -p "require('./app/package.json').version"; }
lock_version() { node -p "require('./app/package-lock.json').version"; }
dep_version() { sed -n 's/^keytier-core = .*version = "\([^"]*\)".*/\1/p' Cargo.toml; }

cmd="${1:-print}"
case "$cmd" in
  print)
    cargo_version
    ;;
  check)
    v="$(cargo_version)"
    fail=0
    for pair in "app/package.json:$(npm_version)" "app/package-lock.json:$(lock_version)" "keytier-core dependency:$(dep_version)"; do
      if [[ "${pair##*:}" != "$v" ]]; then
        echo "::error::${pair%%:*} has version ${pair##*:}, Cargo.toml has $v"
        fail=1
      fi
    done
    if ! grep -q '"version": "../package.json"' app/src-tauri/tauri.conf.json; then
      echo "::error::tauri.conf.json must read its version from ../package.json"
      fail=1
    fi
    if [[ $# -ge 2 ]]; then
      tag="${2#refs/tags/}"
      if [[ "$tag" != "v$v" ]]; then
        echo "::error::tag $tag does not match version v$v"
        fail=1
      fi
      if ! grep -q "^## \[$v\]" CHANGELOG.md; then
        echo "::error::CHANGELOG.md has no section for [$v]"
        fail=1
      fi
    fi
    [[ $fail -eq 0 ]] && echo "version $v is consistent"
    exit $fail
    ;;
  bump)
    new="${2:?usage: scripts/version.sh bump X.Y.Z}"
    [[ "$new" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]] || { echo "not a semantic version: $new" >&2; exit 1; }
    old="$(cargo_version)"
    sed -i.bak "/^\[workspace.package\]/,/^\[/s/^version = \"$old\"/version = \"$new\"/" Cargo.toml
    sed -i.bak "s/^\(keytier-core = .*version = \"\)$old\"/\1$new\"/" Cargo.toml
    rm -f Cargo.toml.bak
    (cd app && npm version "$new" --no-git-tag-version --allow-same-version >/dev/null)
    cargo update --workspace --offline >/dev/null 2>&1 || cargo update --workspace >/dev/null
    echo "bumped $old -> $new; add a [${new}] section to CHANGELOG.md, then commit and tag v$new"
    ;;
  notes)
    # Print the CHANGELOG section for a version (default: current).
    v="${2:-$(cargo_version)}"
    v="${v#v}"
    awk -v ver="$v" '
      $0 ~ "^## \\[" ver "\\]" { on = 1; next }
      on && /^## \[/ { exit }
      on && /^\[[^]]+\]: / { exit }
      on { print }
    ' CHANGELOG.md
    ;;
  *)
    echo "usage: scripts/version.sh [print|check [tag]|bump X.Y.Z|notes [X.Y.Z]]" >&2
    exit 2
    ;;
esac

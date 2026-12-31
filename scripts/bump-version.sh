#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 1 ]]; then
    echo "Usage: $0 <new-version>" >&2
    exit 1
fi

NEW_VERSION="$1"
if [[ ! "$NEW_VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+([-+][0-9A-Za-z.+-]+)?$ ]]; then
    echo "Invalid version: $NEW_VERSION (expected semver like 1.2.3)" >&2
    exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
cd "$ROOT_DIR"

CURRENT_VERSION=$(awk -F'"' '
    /^\[package\]$/ { in_package = 1; next }
    /^\[/ { in_package = 0 }
    in_package && /^version = "/ { print $2; exit }
' Cargo.toml)

if [[ -z "$CURRENT_VERSION" ]]; then
    echo "Failed to read current version from Cargo.toml" >&2
    exit 1
fi

if [[ "$CURRENT_VERSION" == "$NEW_VERSION" ]]; then
    echo "Version is already $NEW_VERSION" >&2
    exit 1
fi

TMP_FILE=""
cleanup() {
    if [[ -n "$TMP_FILE" && -f "$TMP_FILE" ]]; then
        rm -f "$TMP_FILE"
    fi
}
trap cleanup EXIT

TMP_FILE=$(mktemp)
awk -v version="$NEW_VERSION" '
    BEGIN { in_package = 0; updated = 0 }
    /^\[package\]$/ { in_package = 1; print; next }
    /^\[/ { in_package = 0 }
    in_package && !updated && /^version = "/ {
        print "version = \"" version "\""
        updated = 1
        next
    }
    { print }
    END { if (updated != 1) exit 1 }
' Cargo.toml > "$TMP_FILE"
cat "$TMP_FILE" > Cargo.toml
rm -f "$TMP_FILE"
TMP_FILE=""

TMP_FILE=$(mktemp)
awk -v version="$NEW_VERSION" '
    BEGIN { in_package = 0; updated = 0 }
    /^\[\[package\]\]$/ { in_package = 0 }
    /^name = "vortex-dl"$/ { in_package = 1; print; next }
    in_package && !updated && /^version = "/ {
        print "version = \"" version "\""
        updated = 1
        in_package = 0
        next
    }
    { print }
    END { if (updated != 1) exit 1 }
' Cargo.lock > "$TMP_FILE"
cat "$TMP_FILE" > Cargo.lock
rm -f "$TMP_FILE"
TMP_FILE=""

TMP_FILE=$(mktemp)
awk -v version="$NEW_VERSION" '
    BEGIN { updated = 0 }
    !updated && /^[[:space:]]*"version": "[^"]*",?$/ {
        match($0, /^[[:space:]]*/)
        indent = substr($0, 1, RLENGTH)
        print indent "\"version\": \"" version "\","
        updated = 1
        next
    }
    { print }
    END { if (updated != 1) exit 1 }
' frontend/package.json > "$TMP_FILE"
cat "$TMP_FILE" > frontend/package.json
rm -f "$TMP_FILE"
TMP_FILE=""

echo "Bumped project version: $CURRENT_VERSION -> $NEW_VERSION"
echo "Updated Cargo.toml, Cargo.lock and frontend/package.json"

#!/usr/bin/env bash
set -euo pipefail

if [[ $# -lt 1 || $# -gt 2 ]]; then
    echo "Usage: $0 <release-tag> [binary-path]" >&2
    exit 1
fi

RELEASE_TAG="$1"
BINARY_PATH="${2:-target/release/vortex-dl}"
VERSION="${RELEASE_TAG#v}"

if [[ ! "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+([-+][0-9A-Za-z.+-]+)?$ ]]; then
    echo "Invalid release tag: $RELEASE_TAG" >&2
    exit 1
fi

if [[ "$BINARY_PATH" != /* ]]; then
    BINARY_PATH="$(pwd)/$BINARY_PATH"
fi
if [[ ! -f "$BINARY_PATH" ]]; then
    echo "Binary not found: $BINARY_PATH" >&2
    exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
cd "$ROOT_DIR"

HASH=$(openssl dgst -sha256 -binary "$BINARY_PATH" | openssl base64 -A)
SRI_HASH="sha256-$HASH"

git fetch origin main
git checkout -B main origin/main

sed -i -E "s|^(  version = )\"[^\"]*\";|\1\"$VERSION\";|" nix/package.nix
sed -i -E "s|^(    hash = )\"[^\"]*\";|\1\"$SRI_HASH\";|" nix/package.nix

if ! grep -q "version = \"$VERSION\";" nix/package.nix || ! grep -q "hash = \"$SRI_HASH\";" nix/package.nix; then
    echo "Failed to update nix/package.nix" >&2
    exit 1
fi

if git diff --quiet -- nix/package.nix; then
    echo "nix/package.nix is already up to date"
    exit 0
fi

git add nix/package.nix
git commit -m "chore: release v$VERSION (update nix package)"
git pull --rebase origin main

if git push origin main; then
    echo "Successfully updated nix/package.nix on main"
    exit 0
fi

echo "Direct push to main failed (branch protection?). Creating pull request..."
BRANCH="update-nix-v$VERSION"
git checkout -B "$BRANCH"
git push -u origin "$BRANCH" --force

OPEN_PR_COUNT=$(gh pr list --head "$BRANCH" --state open --json number --jq 'length')
if [[ "$OPEN_PR_COUNT" == "0" ]]; then
    gh pr create \
        --title "chore: release v$VERSION (update nix package)" \
        --body "Automated update of \`nix/package.nix\` for release v$VERSION." \
        --base main \
        --head "$BRANCH"
else
    echo "Pull request for branch $BRANCH already exists"
fi

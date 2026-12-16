#!/usr/bin/env bash
# Prepare a new version: write it in Cargo.toml, commit, and make the tag.
#
# Usage: scripts/release.sh <version>      for example: scripts/release.sh 0.2.0
#
# The script does not push. This push starts the release on GitHub:
#   git push origin main v<version>
# See .github/workflows/release.yml.
set -euo pipefail

cd "$(dirname "$0")/.."

version="${1:-}"
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "Usage: scripts/release.sh <version>, with a version such as 0.2.0" >&2
  exit 1
fi
tag="v$version"

if [[ "$(git branch --show-current)" != main ]]; then
  echo "A release is made from the main branch." >&2
  exit 1
fi
if [[ -n "$(git status --porcelain)" ]]; then
  echo "Commit or discard the changes first: the release commit has the version and nothing more." >&2
  exit 1
fi
if git rev-parse --quiet --verify "refs/tags/$tag" >/dev/null; then
  echo "The tag $tag exists already." >&2
  exit 1
fi

# The first version in the file is the one of [workspace.package]. All
# packages of the workspace take their version from it.
current=$(grep -m1 '^version = ' Cargo.toml | cut -d'"' -f2)
if [[ "$current" != "$version" ]]; then
  sed -i "0,/^version = \"$current\"/s//version = \"$version\"/" Cargo.toml
  # Write the new version of the workspace packages in Cargo.lock.
  cargo update --workspace --quiet
  git commit --quiet --message "chore: release $tag" Cargo.toml Cargo.lock
  echo "Version $current -> $version, in a new commit."
fi

git tag --sign --message "lkterm $version" "$tag"

echo "The tag $tag is ready. Publish it with:"
echo "  git push origin main $tag"

#!/bin/bash
# Publishes the packages in out/rpms: every installed Ween OS finds them within a few hours.
# The packages go to a GitHub release, the signed index to the branch "repo".   publish.sh TAG
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
tag=$1
slug=greggiee/weenos
key=${WEEN_KEY:-$HOME/.local/share/ween-signing}
index=$(mktemp -d)
trap 'rm -rf "$index"' EXIT
gh release view "$tag" -R $slug > /dev/null 2>&1 || gh release create "$tag" -R $slug --title "Ween OS ${tag#v}" --notes-file docs/release.md --target "$(git rev-parse HEAD)"
gh release upload "$tag" -R $slug --clobber out/rpms/*.rpm

if git ls-remote --exit-code origin refs/heads/repo > /dev/null; then
    git clone -q --depth 1 -b repo "$(git remote get-url origin)" "$index/r"
else
    git init -q -b repo "$index/r"
    git -C "$index/r" remote add origin "$(git remote get-url origin)"
fi
mkdir -p "$index/r/45/x86_64"
podman run --rm --security-opt label=disable -v "$PWD/out/rpms:/rpms:ro" -v "$index/r:/r" -v "$key:/k" ween-builder bash -c "
    createrepo_c -q --baseurl https://github.com/$slug/releases/download/$tag/ -o /r/45/x86_64 /rpms
    rm -f /r/45/x86_64/repodata/repomd.xml.asc
    GNUPGHOME=/k gpg --batch --detach-sign --armor /r/45/x86_64/repodata/repomd.xml" < /dev/null
git -C "$index/r" add -A
git -C "$index/r" -c user.name="$(git config user.name)" -c user.email="$(git config user.email)" commit -qm "Packages of $tag"
git -C "$index/r" push -q origin repo
echo "Published $tag"

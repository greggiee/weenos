#!/bin/bash
# Publish a signed Fedora 45 repository only after every release asset is present.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
tag=${1:?Usage: os/publish.sh vX.Y.Z}
slug=greggiee/weenos
key=${WEEN_KEY:-$HOME/.local/share/ween-signing}
packages=${WEEN_RPMS:-$PWD/out/rpms}
commit=${WEEN_TARGET:-$(git rev-parse HEAD)}
[[ "$tag" == "v$(sed -n 's/^%global ween //p' os/ween.spec)" && "$commit" =~ ^[0-9a-f]{40}$ ]]
[[ -s "$key/public.asc" ]] || exit 1
index=$(mktemp -d)
trap 'rm -rf "$index"' EXIT
git_gh() { git -c credential.helper= -c 'credential.helper=!gh auth git-credential' "$@"; }
git_gh clone -q --depth 1 -b repo "https://github.com/$slug.git" "$index/r"
mkdir -p "$index/r/45/x86_64"
podman run --rm --security-opt label=disable -v "$packages:/rpms:ro" -v "$index/r:/r" -v "$key:/k" \
    -e "VERSION=${tag#v}" -e "BASE=https://github.com/$slug/releases/download/$tag/" ween-builder bash -euc '
    export GNUPGHOME=/k LC_ALL=C
    pub=DAD7EECFA50278A9A5F8200942E6EB91E494B36D
    rpmkeys --import /k/public.asc
    cd /rpms
    for name in ween-os cosmic-{comp,panel,files,store,greeter,term} prizma xdg-desktop-portal-cosmic; do
        [[ $(rpm -qp --qf "%{NAME}" "$name"-*.rpm) == "$name" ]]
    done
    [[ $(rpm -qp --qf "%{VERSION}" ween-os-*.rpm) == "$VERSION" ]]
    [[ $(ls *.rpm | wc -l) == 9 ]]
    rpmkeys --checksig -D "_pkgverify_level all" *.rpm
    out=/r/45/x86_64
    meta=$out/repodata/repomd.xml
    gpg --batch --verify "$meta.asc" "$meta"
    createrepo_c -q --baseurl "$BASE" -o "$out" /rpms
    gpg --batch --yes --local-user "$pub" --detach-sign --armor "$meta"
    gpg --batch --verify "$meta.asc" "$meta"
' </dev/null
# The previous ISO is still the latest installation image. This is an update.
if ! gh release view "$tag" -R "$slug" > /dev/null 2>&1; then
    gh release create "$tag" -R "$slug" --draft --target "$commit" \
        --title "Ween OS ${tag#v}" --notes-file docs/release.md
fi
if [[ $(gh release view "$tag" -R "$slug" --json isDraft --jq .isDraft) == true ]]; then
    [[ $(gh release view "$tag" -R "$slug" --json targetCommitish --jq .targetCommitish) == "$commit" ]]
    gh release upload "$tag" -R "$slug" --clobber "$packages"/*.rpm
fi
# Verify while the release is still a draft, and again if retrying a failed push.
release_id=$(gh release view "$tag" -R "$slug" --json databaseId --jq .databaseId)
gh api "repos/$slug/releases/$release_id" --jq '.assets[] | [.name,.digest] | @tsv' > "$index/assets"
for file in "$packages"/*.rpm; do
    sha=$(sha256sum < "$file" | cut -d' ' -f1)
    grep -Fxq "$(printf '%s\tsha256:%s' "${file##*/}" "$sha")" "$index/assets" || {
        echo "Release checksum mismatch: ${file##*/}" >&2
        exit 1
    }
done
if [[ $(gh release view "$tag" -R "$slug" --json isDraft --jq .isDraft) == true ]]; then
    gh release edit "$tag" -R "$slug" --draft=false --latest=false
fi
git -C "$index/r" add -A
git -C "$index/r" -c user.name="Ween OS" -c user.email="greggiee@users.noreply.github.com" commit -qm "Packages of $tag"
git_gh -C "$index/r" push -q origin HEAD:repo
echo "Megjelent a Ween OS ${tag#v}. Ween Center → Frissítések."

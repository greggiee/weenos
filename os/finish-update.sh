#!/bin/bash
# Finish a locally prepared update with the original Ween OS signing key.
# No root access, no changes to any installed system.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
version=$(sed -n 's/^%global ween //p' os/ween.spec)
ready=$PWD/out/updates/v$version
key=${WEEN_KEY:-$HOME/.local/share/ween-signing}
slug=greggiee/weenos
if [[ ! -s "$ready/SHA256SUMS" || ! -s "$key/public.asc" ]]; then
    echo "Hiányzik az előkészített frissítés vagy az eredeti Ween OS kiadói kulcs." >&2
    exit 1
fi
cd "$ready"
manifest=9769ede849b289683268f6a96f066101543b082cfb4275a8d6019fc4d9406ec0
echo "$manifest  SHA256SUMS" | sha256sum --strict -c -
sha256sum --strict -c SHA256SUMS
cd - >/dev/null
# Require the exact source tree that produced these packages, even when the
# local and published commits have different author timestamps.
if ! gh api "repos/$slug" --jq .permissions.push | grep -qx true; then
    echo "Nem érem el a GitHub tárolót írási joggal. Ellenőrizd a kapcsolatot és a gh auth status kimenetét." >&2
    exit 1
fi
read -r commit tree < <(gh api "repos/$slug/commits/ween-1.0" --jq '[.sha,.commit.tree.sha] | @tsv')
[[ "$tree" == "$(cat "$ready/source.tree")" ]] || {
    echo "A GitHubon már más forrás van. A kiadás leállt." >&2
    exit 1
}
# On retry, keep the exact signatures already used for the release assets.
signed="$ready/signed-$manifest"
if [[ -d "$signed" ]]; then
    WEEN_RPMS="$signed" WEEN_TARGET="$commit" exec bash os/publish.sh "v$version"
fi
job=$(mktemp -d "$ready/.sign.XXXXXX")
trap 'rm -rf "$job"' EXIT
mkdir "$job/rpms"
while read -r hash file; do
    [[ "$file" == packages/*.rpm && "$file" != */*/* ]] || continue
    cp "$ready/$file" "$job/rpms/"
done < "$ready/SHA256SUMS"
# Only the four changed packages need a fresh signature. The others retain
# their original 1.1 signatures and versions.
podman run --rm --security-opt label=disable -v "$job/rpms:/rpms" -v "$key:/k" ween-builder bash -euc '
    export GNUPGHOME=/k
    pub=DAD7EECFA50278A9A5F8200942E6EB91E494B36D
    [[ $(gpg --batch --show-keys --with-colons /k/public.asc | awk -F: "/^fpr:/{print \$10;exit}") == "$pub" ]]
    cd /rpms
    rpmsign --addsign -D "_gpg_name $pub" ween-os-*.rpm cosmic-{comp,panel,store}-*.rpm
' </dev/null
mv -T "$job/rpms" "$signed"
WEEN_RPMS="$signed" WEEN_TARGET="$commit" bash os/publish.sh "v$version"

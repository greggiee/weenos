#!/bin/bash
# Saves the changes made in checked-out sources as patches: export.sh SOURCES_DIR
set -eu
here=$(dirname "$(readlink -f "$0")")
while read -r name repo commit _; do
    cd "$1/$name"
    git add -N .
    git diff "$commit" -- . ':!rust-toolchain.toml' ':!rust-toolchain' > "$here/$name.patch"
    wc -l "$here/$name.patch"
done < "$here/sources"

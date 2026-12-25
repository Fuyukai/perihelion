#!/usr/bin/env bash
# Tells whether another version of the program behaves as this one does.
#
# Usage: compare.sh REVISION ROM SAVE
set -euo pipefail

revision=$1 rom=$(realpath "$2") save=$(realpath "$3")
here=$(realpath "$(dirname "$0")")
cp "$here/../../../Cargo.lock" "$here/Cargo.lock"
root=$(git -C "$here" rev-parse --show-toplevel)
place=$(mktemp -d)
trap 'git -C "$root" worktree remove --force "$place/other"; rm -r "$place"' EXIT

git -C "$root" worktree add --quiet --detach "$place/other" "$revision"
mkdir -p "$place/other/autodocs/tools"
rm -rf "$place/other/autodocs/tools/digest"
mkdir "$place/other/autodocs/tools/digest"
cp -r "$here"/{Cargo.toml,Cargo.lock,src} "$place/other/autodocs/tools/digest"

run() {
    (cd "$1/autodocs/tools/digest" && CARGO_TARGET_DIR="$here/target/$2" cargo build --quiet --release --bin digest)
    "$here/target/$2/release/digest" "$rom" "$save" > "$place/$2"
}
run "$place/other" old
run "$root" new

# Times differ from run to run, and are only printed.
paste -d '|' "$place/old" <(cut -d '|' -f 2 "$place/new")
diff <(cut -d '|' -f 1 "$place/old") <(cut -d '|' -f 1 "$place/new") && echo "No differences."

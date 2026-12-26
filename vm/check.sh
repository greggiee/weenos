#!/usr/bin/env bash
# No network, no host desktop settings changed. Test the notification path against fixtures.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo test --locked --offline --all-features
cargo build --locked --offline --release --features desktop
mkdir -p out
tmp=$(mktemp -d "$PWD/out/check.XXXXXX")
trap 'rm -rf -- "$tmp"' EXIT
export HOME=$tmp
export XDG_CONFIG_HOME=$tmp/.config XDG_CACHE_HOME=$tmp/.cache
export SDL_VIDEODRIVER=dummy SDL_RENDER_DRIVER=software
target/release/ween --smoke
target/release/ween --settings --smoke
target/release/ween --fortnite --smoke
target/release/ween --game --smoke
cat > "$tmp/curl" <<'STUB'
#!/usr/bin/env bash
echo "{\"tag_name\":\"$TAG\"}"
STUB
cat > "$tmp/notify-send" <<'STUB'
#!/usr/bin/env bash
echo "$*" >> "$HOME/notifications"
STUB
chmod +x "$tmp/curl" "$tmp/notify-send"
export PATH="$tmp:$PATH"
for tag in v0.1.0 v0.0.9 v0.2.0-rc.1 v0.2.0 v0.2.0; do TAG=$tag target/release/ween --check-updates; done
test "$(wc -l < "$tmp/notifications")" = 1
grep 'v0.2.0' "$tmp/notifications"
for script in vm/*.sh vm/init distro/*.sh; do bash -n "$script"; done
desktop-file-validate distro/apps/*.desktop
mkdir "$tmp/schemas"
cp /usr/share/glib-2.0/schemas/*.xml distro/*.gschema.override "$tmp/schemas"
glib-compile-schemas --strict "$tmp/schemas"
echo "PASS • Desktop startup, settings, game, Epic view, notifications and desktop files"

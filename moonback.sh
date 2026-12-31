#!/bin/sh
# Compatibility launcher for existing folder-based startup entries.
set -eu
here=$(CDPATH= cd -P "$(dirname "$0")" && pwd)
for app in "$here/moonback" "$HOME/.local/bin/moonback" "$here/dist/moon-phase-background/moonback" "$here/target/release/moonback"; do
    if [ -x "$app" ]; then exec "$app" "$@"; fi
done
if command -v moonback >/dev/null 2>&1; then exec moonback "$@"; fi
echo 'Install Moonback first using the one-line command in the README.' >&2
exit 1

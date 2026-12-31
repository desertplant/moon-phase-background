#!/bin/sh
# Release template. The build pins the version and hashes before publication.
install_moonback() (
    set -eu
    umask 077
    case "$(uname -s):$(uname -m)" in
        Linux:x86_64)          platform=linux-x86_64; digest='@linux-x86_64@' ;;
        Linux:aarch64|Linux:arm64) platform=linux-arm64; digest='@linux-arm64@' ;;
        Darwin:x86_64)         platform=macos-x86_64; digest='@macos-x86_64@' ;;
        Darwin:arm64)          platform=macos-arm64; digest='@macos-arm64@' ;;
        *) echo "No Moonback build for $(uname -s) $(uname -m)." >&2; exit 1 ;;
    esac
    [ "${#digest}" -eq 64 ] || { echo "No release for $platform." >&2; exit 1; }
    temp=$(mktemp -d "${TMPDIR:-/tmp}/moonback.XXXXXXXX")
    trap 'rm -rf "$temp"' EXIT
    trap 'exit 1' INT TERM HUP
    echo "Installing Moonback @version@ for $platform..."
    url="https://github.com/desertplant/moon-phase-background/releases/download/v@version@"
    curl --proto '=https' --proto-redir '=https' --tlsv1.2 -fsSL --retry 2 -o "$temp/app.tar.gz" \
        "$url/moon-phase-background-@version@-$platform.tar.gz"
    if command -v sha256sum >/dev/null 2>&1; then
        actual=$(sha256sum < "$temp/app.tar.gz")
    else
        actual=$(shasum -a 256 < "$temp/app.tar.gz")
    fi
    [ "${actual%% *}" = "$digest" ] || { echo "Moonback checksum mismatch. Nothing installed." >&2; exit 1; }
    tar -xzf "$temp/app.tar.gz" -C "$temp"
    "$temp/moon-phase-background/moonback" install
)

install_moonback

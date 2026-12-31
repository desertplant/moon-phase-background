#!/usr/bin/env bash
set -euo pipefail

# Set to true for the larger wallpaper.
isbig=false

# Startup Applications and cron may run us from a different folder.
unset CDPATH
cd -- "$(dirname -- "${BASH_SOURCE[0]}")"
if [[ $isbig == true ]]; then
    background=best.tif
    size=(8192 5461)
else
    background=best_small.tif
    size=(5461 3640)
fi

if command -v magick >/dev/null; then
    im=magick
elif command -v convert >/dev/null; then
    im=convert
else
    echo "Install ImageMagick first: sudo apt install imagemagick" >&2
    exit 1
fi

# The original Classic bundle kept its renderer beside this script. In a source
# checkout, reuse Moonback's renderer or a standalone installation instead.
if [[ -x ./moon-phase-render ]]; then
    renderer=./moon-phase-render
elif [[ -x "$HOME/.local/share/moonback/moon-phase-render-rs" ]]; then
    renderer="$HOME/.local/share/moonback/moon-phase-render-rs"
elif command -v moon-phase-render >/dev/null; then
    renderer=moon-phase-render
else
    echo "Install Moonback or place the moon-phase-render executable beside this script." >&2
    exit 1
fi

# Use the bundled Moon maps even if a separate renderer installation is configured.
tmp=$(mktemp -d .moonback.XXXXXXXX)
trap 'rm -rf -- "$tmp"' EXIT
XDG_CONFIG_HOME="$PWD/$tmp" MOON_PHASE_RENDER_ASSETS_DIR= \
    "$renderer" scene --offline --map-size 2k --sky black \
    --size "${size[@]}" --quiet --output "$tmp/moon.png"

# Overlay the Moon and phase/age caption on the original stars.
# Only replace the previous wallpaper once the new TIFF is complete.
"$im" "$background" \( "$tmp/moon.png" -transparent black \) \
    -gravity center -composite -compress Zip "$tmp/back.tif"
mv -f -- "$tmp/back.tif" back.tif

# Let GIO escape spaces and special characters in the folder name.
uri=$(LC_ALL=C gio info -a standard::name back.tif | sed -n 's/^uri: //p')
[[ $uri == file://* ]] || { echo "Could not locate back.tif" >&2; exit 1; }

# Force Cinnamon to reload the image when the filename hasn't changed.
schema=org.cinnamon.desktop.background
if [[ $(gsettings get "$schema" picture-uri) == "'$uri'" ]]; then
    gsettings set "$schema" picture-uri ""
fi
gsettings set "$schema" picture-uri "$uri"
echo "Wallpaper updated: $PWD/back.tif"

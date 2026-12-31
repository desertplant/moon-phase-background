#!/bin/sh
# Exercise real Linux tools only on a private X server, bus and settings store.
set -eu
app=$(realpath "${1:-target/debug/moonback}")
here=$(dirname "$(realpath "$0")")
home=$(mktemp -d)
trap 'rm -rf "$home"' EXIT

env -i HOME="$home" PATH=/usr/bin:/bin LANG=C.UTF-8 XDG_RUNTIME_DIR="$home" \
    XDG_CONFIG_HOME="$home/config" GSETTINGS_BACKEND=keyfile GIO_USE_VFS=local \
    xvfb-run -a -s '-screen 0 640x480x24 -noreset -nolisten tcp' \
    dbus-run-session -- sh -eu -s -- "$app" "$here" <<'SESSION'
app=$1
export FIXTURES="$2/fixtures"
cd "$HOME"
cat >renderer <<'RENDER'
#!/bin/sh
while [ "$1" != --output ]; do shift; done
cp "$FIXTURES/pixel.png" "$2"
RENDER
chmod +x renderer
export MOON_PHASE_BACKGROUND_RENDERER="$HOME/renderer"
export MOON_PHASE_BACKGROUND_CACHE_DIR="$HOME/wallpaper cache"

XDG_CURRENT_DESKTOP=i3 "$app" --size 640 480
xprop -root _XROOTPMAP_ID | grep 'pixmap id #'
XDG_CURRENT_DESKTOP=ubuntu:GNOME "$app" --size 640 480
for key in picture-uri picture-uri-dark; do
    test "$(gsettings get org.gnome.desktop.background "$key")" = "'file://$HOME/wallpaper%20cache/moon-1.png'"
done

# Supply a private portal that accepts one request and cancels the next.
export XDG_SESSION_TYPE=wayland WAYLAND_DISPLAY=wayland-test
gjs "$FIXTURES/portal.js" &
portal=$!
gdbus wait --session --timeout 5 org.freedesktop.portal.Desktop
"$app" --size 640 480
if "$app" --size 640 480 2>error; then exit 1; fi
grep 'Wallpaper request cancelled' error
test "$(cat "$MOON_PHASE_BACKGROUND_CACHE_DIR/.current")" = moon-0.png
wait "$portal"
SESSION

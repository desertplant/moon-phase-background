# Options and cache

[Back to the README](README.md). `moonback --help` lists all wrapper options.

| Option | Effect |
| --- | --- |
| `--renderer PATH` | Override the included renderer (optional). |
| `--map-size 2k`, `4k` or `8k` | Override surface detail, including a custom design. 4K is the default without a design. |
| `--config PATH` | Pass the renderer's TOML scene design unchanged. |
| `--size auto` | Match the primary display's pixel dimensions (default). |
| `--size WIDTH HEIGHT` | Use a fixed canvas, with each dimension between 160 and 8192 pixels. |
| `--size config` | Use dimensions from the TOML design or renderer defaults. |
| `--output PATH.png` | Export a PNG without changing the wallpaper or wallpaper cache. |
| `--date TIMESTAMP` | Override the current UTC time; validation belongs to the renderer. |
| `--offline` | Prevent renderer asset downloads for this run. |
| `--quiet` | Hide progress; errors remain visible. |
| `--check` | Check the renderer interface and config readability; report the detected wallpaper backend without changing the desktop. |
| `--cache-dir PATH` | Override the wallpaper cache directory. |
| `--cache-info` | Show the cache location, image count, bytes and current image. |
| `--clear-cache` | Remove inactive cached wallpapers and legacy JSON sidecars. |

## Wallpaper support

Run `moonback --check` from your graphical session. It reports the selected
tool or what is missing. This is a read-only check, not proof of permission
or a visible change. Its exit status still checks the renderer and config,
so you can verify a headless installation for use with `--output`.

| Desktop | How the image is applied |
| --- | --- |
| Windows | Built-in Windows wallpaper API. |
| macOS | `osascript` controls System Events. Allow Automation if prompted. |
| GNOME, Unity, Budgie, Pantheon | `gsettings` with the GNOME background schema, including the dark picture key when present. |
| Cinnamon, MATE | `gsettings` with the desktop's own schema. |
| XFCE | `xfconf-query` updates existing `last-image` properties. |
| KDE Plasma | `plasma-apply-wallpaperimage`, or `qdbus6` / `qdbus`. |
| LXDE, LXQt | `pcmanfm` or `pcmanfm-qt`, respectively, managing the desktop. |
| Deepin | `gdbus` with the DDE Appearance1 service, for the current workspace. |
| Other X11 sessions | `feh` on the X root window. Never used under XWayland. |
| Other Wayland sessions | An existing `awww` or `swww` daemon, queried through its matching client. |
| Sway without those daemons | `swaymsg` tells Sway to update all outputs using its configured background helper (normally `swaybg`). |
| Hyprland without those daemons | A running hyprpaper with IPC enabled and `hyprctl hyprpaper wallpaper` support. |

Linux checks `XDG_CURRENT_DESKTOP`, then `XDG_SESSION_DESKTOP` or
`DESKTOP_SESSION` if unset. Desktop tools are not bundled. On Wayland, start
your preferred wallpaper service once with the compositor. Moonback never
starts a standalone background daemon or kills existing ones. For Sway, avoid
command and shell metacharacters in `--cache-dir`; for hyprpaper, avoid commas.

If no suitable tool is available, the app can use the XDG Wallpaper portal
through `gjs` (optional). This requires a portal provider that implements
Wallpaper. The portal may ask for confirmation, so test before scheduling
unattended updates. Moonback requests the background only, not the lock screen,
and waits up to a minute for the decision. Cancelling leaves the previous
cache marker intact. If no backend is available, use `--output preview.png`.

## Quality and dimensions

The default chart has faint, unlabeled constellation lines and the phase/age
caption. Extra details, constellation highlighting and crater labels are off.
Both supplied designs pin this appearance; a custom design can change it.

**4K lunar maps are the default.** Without a design, the app explicitly requests
4K maps. [examples/moon.toml](examples/moon.toml) also selects them. A custom design
can select another map resolution. The map detail is independent of PNG size:
a 2560 × 1440 monitor gets a 2560 × 1440 wallpaper rendered using the 4K maps.

The 4K profile needs approximately **128 MB (122 MiB)** of downloaded maps and
cache storage on first use, including the elevation map used for wallpaper
scenes. Later runs reuse the same files. Larger maps need
more rendering memory and work; choosing a smaller PNG does not reduce the map
download. Run once online before scheduling with `--offline`. Missing offline
maps produce an error; quality is never silently downgraded.

`examples/offline.toml` is an optional 2K design using bundled maps, with no
initial map download. Moon, sky, stars, observer location, captions, fonts and
map detail remain owned by **moon-phase-render**.

`--size auto` queries the display every run, including exports and scheduled
updates. It uses primary-display physical pixels, accounting for HiDPI scaling
and rotation where the OS reports them. On desktops without a primary display
it uses the first active output. All desktops still receive the same image.

| System | Detection |
| --- | --- |
| Windows | Native screen metrics with DPI awareness. |
| macOS | CoreGraphics current display mode in pixels, including Retina detail. |
| Linux X11 | `xrandr --current`. |
| GNOME Wayland | Read-only Mutter display state via `gdbus`. |
| KDE Wayland | `kscreen-doctor -o`. |
| wlroots Wayland | `wlr-randr`. |

Linux tools are queried only if available; the app installs none of them.
Queries are bounded so an unresponsive tool does not stall the update. If no
usable display is available, the app reports a **1920 × 1080** fallback (hidden
with `--quiet`). Displays exceeding the renderer's 8192-pixel limit are scaled
to fit. An export on a headless machine should use an explicit size.

Auto sizing overrides any `[scene] width` and `height` values in a design.
Use `--size config` to preserve an authored canvas, or specify dimensions:

```sh
moonback --config moon.toml --size 3840 2160
moonback --config moon.toml --size config
```

## Renderer config

Start with [moon.toml](examples/moon.toml), or use `moon-phase-render-rs scene --write-config moon.toml` in the renderer directory.
Relative paths inside it are interpreted by the renderer relative to that file.
This app does not parse or rewrite the design. Explicit renderer flags override
its date and, unless `--size config` is selected, its canvas dimensions.

The command contract is:

```text
EXECUTABLE scene [DESIGN_OPTIONS] [--size WIDTH HEIGHT] --date UTC_TIMESTAMP --output STAGED_PNG [--offline] [--quiet]
```

`DESIGN_OPTIONS` is `--config ABSOLUTE_PATH` for a custom design. Without a
design, it is `--map-size 4k --sky constellations --no-highlight --no-features`.
An explicit `--map-size` overrides either choice. The renderer's normal phase/age caption remains enabled; no `--details` flag is
passed. The supplied designs also explicitly select `[caption] mode = "phase"`.

The wrapper always passes a date: the current time, unless `--date` was explicitly
supplied. A fixed date inside a design cannot freeze scheduled wallpapers.
Schedules save the size mode, not a detected size, so automatic updates adapt
to a changed monitor on the next run.

The included renderer is found beside `moonback` automatically, even when the
application folder is not on PATH. Developer installations can also find
`moon-phase-render-rs`, then `moon-phase-render`, on PATH.
The installed renderer is in `~/.local/share/moonback` or `%LOCALAPPDATA%\Moonback`.
An explicit `--renderer` overrides `MOON_PHASE_BACKGROUND_RENDERER`, which
overrides discovery. An incompatible selected build produces an error; run
`--check` before scheduling. There is no automatic switch to a different build
when a selected renderer fails.

## Cache

The default directory is `moon-phase-background` under:

| System | Cache root |
| --- | --- |
| Linux | `$XDG_CACHE_HOME`, otherwise `~/.cache` |
| macOS | `~/Library/Caches` |
| Windows | `%LOCALAPPDATA%`, otherwise `~/AppData/Local` |

`--cache-dir` overrides `MOON_PHASE_BACKGROUND_CACHE_DIR`, which overrides this
default. The directory is outside the installation, so app updates keep it.

Updates alternate `moon-0.png` and `moon-1.png`. A small `.current` marker records
the last successfully applied file; an OS lock prevents overlapping updates in
this cache. Render failures keep the previous file. Failed desktop updates
leave the active image intact. A new picture is rendered on every run.

The renderer writes into a temporary directory on the destination filesystem.
Only a successful PNG replaces the destination; sidecars and temporary files
are discarded. The renderer is responsible for full image validation.

`--clear-cache` preserves the active wallpaper and unrelated files. To remove
everything, first choose another wallpaper and remove all update schedules,
then delete the directory. Separate caches have separate locks; use the same
cache for all scheduled and manual updates of the same desktop.

Downloaded maps and other rendering assets belong to **moon-phase-render**.
Use its `assets-info`, `setup-assets` and `clear-assets` commands to manage them.
This app does not download, validate or delete maps or star catalogs. Renderer
settings and terminal-only environment variables must also be available to
scheduled runs; prefer the renderer's saved settings for custom map locations.

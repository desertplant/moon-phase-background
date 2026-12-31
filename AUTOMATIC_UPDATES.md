# Automatic updates

[Back to the README](README.md) · [Manual setup for each OS](MANUAL_SCHEDULING.md)

`moonback schedule` saves a per-user job using XDG autostart/systemd on Linux,
launchd on macOS, or Task Scheduler on Windows. It needs no administrator
privileges or resident process. Windows setup uses the built-in PowerShell
Task Scheduler interface. Ordinary wallpaper runs do not create schedules.

Use the command shown by the [installer](README.md#install) in place of `moonback` if it is not on PATH.

First run the wallpaper command in your desktop session to check the design,
desktop tools and any required downloads:

```sh
moonback
```

For a custom design, start with the supplied `examples/moon.toml`, copied to a permanent location.
It selects 4K maps; the first render downloads about 128 MB. Run it once online
before adding `--offline` to a schedule. Subsequent runs reuse the renderer's map
cache. `examples/offline.toml` is the optional lower-detail, bundled-map design.

The renderer is included and found automatically. No configuration is required.

## Setup

```sh
moonback schedule startup
moonback schedule daily --at 09:00
moonback schedule hourly
moonback schedule 6h
moonback schedule 30m
```

Daily times use the local clock. Intervals run after login and then repeat.
Append wallpaper options after `--`:

```sh
moonback schedule 6h -- --config /absolute/path/to/moon.toml --offline
```

Setup prints the job and saves it, replacing its previous managed entry.
Preview without checking executables, rendering, writing settings or starting
jobs:

```sh
moonback schedule hourly --dry-run -- --config moon.toml
```

Linux/macOS previews print the generated entry. Dry runs work before the
renderer is installed. Actual setup checks the scene CLI and config readability;
run the wallpaper once beforehand to validate the design itself.

Saved commands use absolute paths for this binary, the renderer, config and
wallpaper cache. They run from any working directory and read config edits on
each run. Auto sizing stays automatic: display dimensions are detected when the
job runs, so changing monitors does not require reinstalling the schedule. A
fixed `--size WIDTH HEIGHT` or `--size config` is saved when explicitly supplied.
Do not schedule `--output`, `--date`, cache actions or `--check`.
Rendering assets stay with the renderer. Terminal-only environment settings
may not be present at login; use saved renderer settings where possible.

**Sign out and back in to start a newly saved schedule.** Saving a job does not
render or start a job in the current session. Changing a helper schedule replaces
its old entry; any old repeating timer is stopped. Keep only one wallpaper
schedule enabled, including any manually created jobs.

## Status and removal

```sh
moonback schedule status
moonback schedule remove
```

The helper manages only its own marked entry, including jobs from the previous
Python helper. Manually created schedules must be disabled or removed separately.
Remove schedules before uninstalling or moving the app. Your last wallpaper stays.

| System | Helper job |
| --- | --- |
| Linux | `$XDG_CONFIG_HOME/autostart/io.github.desertplant.moonback.desktop` (default `~/.config`) |
| macOS | `~/Library/LaunchAgents/io.github.desertplant.moonback.plist` |
| Windows | Task Scheduler: **Moon Phase Background -** followed by your user SID |

Linux repeating/daily updates need `systemd-run`. Login-only updates need only
XDG autostart. On Sway and Hyprland, make sure your session runs XDG
autostart entries or use the compositor's startup configuration instead.
Set up the [wallpaper tools](OPTIONS.md#wallpaper-support) first. Repeating
jobs forward the session's Wayland and compositor variables when present
during setup. Rerun setup after switching desktops.

After the next login, inspect a repeating job with:

```sh
systemctl --user list-timers moonback-auto.timer
journalctl --user -u moonback-auto.service -n 30
```

## Resource use and troubleshooting

There is no app daemon: only the OS timer remains between runs. Each update
launches the renderer and writes one PNG. Choose daily or six-hourly updates
for less rendering work. The helper does not request waking a sleeping machine;
Windows jobs allow battery operation. Manual Task Scheduler setup can select
AC-only operation. Overlapping wallpaper runs sharing a cache are skipped.

If no update appears, run the exact saved command from a desktop terminal.
Check the renderer path, scene support, config and offline assets first.
Linux errors appear in the journal command above; macOS jobs can need permission
to control System Events under Privacy & Security → Automation. On Windows,
inspect **Last Run Result** in Task Scheduler.

Rerun setup after moving either executable. If an old job stays active after
removal, sign out and back in. The helper does not change desktop permissions
or existing manual schedules.

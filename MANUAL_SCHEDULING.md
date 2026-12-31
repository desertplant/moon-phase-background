# Manual scheduling

[Back to the README](README.md) · [Built-in automatic setup](AUTOMATIC_UPDATES.md)

You can schedule the native binary yourself on every supported OS. These examples
use the separate name **Moon Phase Background (manual)**; the built-in helper
will not manage them. Keep only one update job enabled.

## Prepare

[Install Moonback](README.md#install) and run it in your desktop session first. Download any optional renderer maps
before using `--offline`. Copy [examples/moon.toml](examples/moon.toml) to a
permanent location and render once online: the 4K default downloads about
128 MB, then reuses that cache. The optional [offline design](examples/offline.toml)
uses the bundled lower-detail maps without downloads.

Scheduled jobs need the absolute path to `moonback` in the installation
folder and the absolute path to your design. The included renderer is found
beside it automatically; no PATH setup or separate installation is needed.

Use your own paths in every example. Leave out `--date` and `--output`: live
updates use the current time and set the desktop. Config edits apply on the next
run. Size detection runs on each update by default. Add `--size WIDTH HEIGHT`
for a fixed canvas or `--size config` to use the dimensions from the design.

## Linux: login only

In Cinnamon, open **System Settings → Startup Applications**, add a custom
command named **Moon Phase Background (manual)**, and use:

```text
/home/YOU/.local/bin/moonback --config /home/YOU/moon.toml --offline
```

Other XDG desktops have similar startup settings. Quote paths containing spaces.
Enable the entry and sign out and back in to check it. Disable or remove this
entry to stop login updates.

## Linux: repeating or daily updates

This uses XDG autostart and a systemd user timer, with no administrator access
or resident app process. Create `~/.config/autostart` (or use `$XDG_CONFIG_HOME`),
then save `io.github.desertplant.moonback.manual.desktop` there:

```ini
[Desktop Entry]
Type=Application
Name=Moon Phase Background (manual)
Comment=Update the Moon wallpaper at login and every six hours
Terminal=false
Exec=systemd-run --user --unit=moonback-manual --setenv=XDG_CURRENT_DESKTOP --setenv=DISPLAY --on-active=10s --on-unit-active=6h --timer-property=WakeSystem=false --timer-property=AccuracySec=1min -- /home/YOU/.local/bin/moonback --config /home/YOU/moon.toml --offline
```

Keep `Exec=` on one line. Desktop entries do not expand `~`, `$HOME` or shell
commands. Double-quote paths containing spaces. For paths with literal `%`, `$`,
backticks or backslashes, use the built-in helper to generate correct escaping:

```sh
./moonback schedule 6h --dry-run -- --config /absolute/path/to/moon.toml
```

Sign out and back in to start the timer. `--setenv=XDG_CURRENT_DESKTOP` preserves
the desktop identity for wallpaper application; `DISPLAY` lets X11 size
detection use the logged-in display. For Wayland, also pass
`--setenv=WAYLAND_DISPLAY --setenv=XDG_SESSION_TYPE`. Add `--setenv=SWAYSOCK`
on Sway or `--setenv=HYPRLAND_INSTANCE_SIGNATURE` on Hyprland. The built-in
helper includes available session variables automatically. To start the manual
timer now, run the same `systemd-run` command from a desktop terminal:

```sh
systemd-run --user --unit=moonback-manual --setenv=XDG_CURRENT_DESKTOP --setenv=DISPLAY \
  --on-active=10s --on-unit-active=6h \
  --timer-property=WakeSystem=false --timer-property=AccuracySec=1min \
  -- /home/YOU/.local/bin/moonback \
  --config /home/YOU/moon.toml --offline
```

Run it only once if the timer is already active. The first update is due after
10 seconds, with up to roughly a minute of timer coalescing. For hourly updates,
use `--on-unit-active=1h`. For daily updates at 09:00 local time, replace **both**
`--on-active=10s` and `--on-unit-active=6h` with `--on-calendar=09:00`.
The timer does not request waking a suspended machine.

Inspect timing and errors:

```sh
systemctl --user list-timers moonback-manual.timer
journalctl --user -u moonback-manual.service -n 30
```

To edit the schedule, stop the timer, edit the desktop entry, then sign out and
back in or run the updated command. To remove it, delete the manual desktop
entry and stop the timer and any render still in progress:

```sh
systemctl --user stop moonback-manual.timer moonback-manual.service
```

## macOS: launchd

Create `~/Library/LaunchAgents` if needed. Save this as
`~/Library/LaunchAgents/io.github.desertplant.moonback.manual.plist`:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>io.github.desertplant.moonback.manual</string>
    <key>ProgramArguments</key>
    <array>
        <string>/Users/YOU/.local/bin/moonback</string>
        <string>--config</string>
        <string>/Users/YOU/moon.toml</string>
        <string>--offline</string>
    </array>
    <key>RunAtLoad</key><true/>
    <key>StartInterval</key><integer>21600</integer>
</dict>
</plist>
```

Each argument has its own string. Paths must be absolute; launchd does not
expand `~` or shell variables. Spaces need no extra quotes, but XML characters
must be escaped (for example `&` becomes `&amp;`).

This runs when loaded and every six hours (`21600` seconds). For login-only,
remove `StartInterval` and its integer. For daily updates at 09:00 local time,
replace both `RunAtLoad` and `StartInterval`, with their values, with:

```xml
    <key>StartCalendarInterval</key>
    <dict>
        <key>Hour</key><integer>9</integer>
        <key>Minute</key><integer>0</integer>
    </dict>
```

Validate and load it into the current GUI session:

```sh
plutil -lint "$HOME/Library/LaunchAgents/io.github.desertplant.moonback.manual.plist"
launchctl bootstrap "gui/$(id -u)" "$HOME/Library/LaunchAgents/io.github.desertplant.moonback.manual.plist"
```

`RunAtLoad` starts an update immediately. Allow control of System Events under
**System Settings → Privacy & Security → Automation** if macOS asks. Run the
wallpaper command manually first if permissions prevent scheduled updates.

Inspect the job or request an update:

```sh
launchctl print "gui/$(id -u)/io.github.desertplant.moonback.manual"
launchctl kickstart "gui/$(id -u)/io.github.desertplant.moonback.manual"
```

To change it, unload it, edit/validate the plist, then bootstrap it again.
To remove it, unload it and delete that manual plist:

```sh
launchctl bootout "gui/$(id -u)/io.github.desertplant.moonback.manual"
```

## Windows: Task Scheduler

Use the full path to `moonback.exe` in the installation folder, for
example `C:\Users\YOU\AppData\Local\Moonback\moonback.exe`.

Open **Task Scheduler → Create Task**:

1. **General:** name it **Moon Phase Background (manual)**. Select your account
   and **Run only when user is logged on**. Leave **Run with highest privileges**
   unchecked so it runs in your desktop session.
2. **Triggers:** add **At log on**, limited to your user. For repeating updates,
   select **Repeat task every: 1 hour** and **for a duration of: Indefinitely**.
   For daily updates instead, use a **Daily** trigger at your local time.
   For login-only, omit repetition.
3. **Actions → Start a program:** set **Program/script** to the full `moonback.exe`
   path. Set **Add arguments** to
   `--config "C:\Users\YOU\moon.toml" --offline`.
   Keep the executable and arguments in their separate fields. With absolute
   paths, **Start in** can remain empty.
4. **Conditions:** leave **Wake the computer to run this task** unchecked.
   To skip updates on battery, select **Start the task only if the computer is
   on AC power**. Stopping a task when switching to battery can interrupt a render.
5. **Settings:** for **If the task is already running**, choose **Do not start a
   new instance**. Save, then right-click the task and choose **Run** to check it.

Inspect **Last Run Result** and, if enabled, **History**. Run the same command
in PowerShell to see errors. To stop updates, disable or delete the task; use
**End** as well if a render is still running. The built-in helper manages a
separate task and explicitly allows battery operation.

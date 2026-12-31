# Moon Phase Background

![Example Moon wallpaper](data/preview.jpg)

Run `moonback` to put the current Moon, stars, phase and age on your desktop.
It renders locally, changes the wallpaper once and exits. No account, background
app, or annual NASA link changes.

## Install

Paste **one command** into a terminal. The installer picks your platform, checks
the download and installs both Rust programs for your user. No manual extraction,
administrator rights, Rust toolchain or separate renderer setup.

**Linux or macOS**

```sh
curl --proto '=https' --tlsv1.2 -fsSL https://github.com/desertplant/moon-phase-background/releases/latest/download/moonback-installer.sh | sh
```

**Windows PowerShell**

```powershell
irm https://github.com/desertplant/moon-phase-background/releases/latest/download/moonback-installer.ps1 | iex
```

## Set your wallpaper

```sh
moonback
```

That's it. **4K Moon maps are the default** (~128 MB once, then reused).
The wallpaper matches your screen. For no map download, use `moonback --map-size 2k`.

If `moonback` isn't on your PATH, use `~/.local/bin/moonback` on Linux/macOS or
`& "$env:LOCALAPPDATA\Moonback\moonback.exe"` in PowerShell. The installer prints
the command and doesn't edit your shell profile. Already using `./moonback.sh`?
Keep your existing startup entry with the [compatibility launcher](moonback.sh)
from this checkout after installing.

## Optional

| What you want | Command |
| --- | --- |
| Update at login | `moonback schedule startup` |
| At login and every six hours | `moonback schedule 6h` |
| Stop automatic updates | `moonback schedule remove` |
| Save a picture without changing the desktop | `moonback --output preview.png` |
| Force a 4K wallpaper | `moonback --size 3840 2160` |
| Check your desktop and renderer | `moonback --check` |
| Remove the installation and its schedule | `moonback uninstall` |

Sign out and back in to start a new schedule. If you already use Startup
Applications or cron, keep that job **or** use the built-in scheduler, not both.
Run the installer again to update. Uninstall keeps your wallpaper, maps and own files.

### Compatibility

- **Linux:** x86-64 or ARM64 with glibc. Cinnamon, GNOME, Plasma, XFCE, MATE,
  and other [supported desktop sessions](OPTIONS.md#wallpaper-support). Wallpaper
  support depends on your desktop, not just your distro. Some Wayland sessions
  need a wallpaper service or portal.
- **macOS:** Intel and Apple Silicon. Allow System Events automation if prompted.
- **Windows:** 64-bit x86 Windows 10/11 with PowerShell and `tar.exe`.

For custom designs, save [moon.toml](examples/moon.toml), edit it, and run
`moonback --config moon.toml`. See [settings and cache](OPTIONS.md),
[automatic updates](AUTOMATIC_UPDATES.md), or [manual scheduling](MANUAL_SCHEDULING.md).

Moon maps: NASA/GSFC Scientific Visualization Studio. Star data and rendering
credits: [moon-phase-render](https://github.com/desertplant/moon-phase-render).
[MIT license](LICENSE) · [Development](DEVELOPMENT.md) · [Releases](DISTRIBUTION.md)

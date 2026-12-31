# Moon Phase Background — Classic

This is the legacy Linux Mint Cinnamon experiment, kept separate from the
[cross-platform Rust app](../../README.md). Moonback does not install or run this script.

The script uses [moon-phase-render](https://github.com/desertplant/moon-phase-render), a lightweight Rust application that draws the Moon for the current date and time. The script places the Moon against a background of stars and sets the result as your desktop wallpaper. The caption shows how much of the Moon's visible face is illuminated (**Phase**) and how many days have passed since the last new moon (**Days**).

The renderer includes 2K lunar maps, so Classic works offline once the renderer is installed. You don't need to install Rust or update the script every year.

![Example wallpaper showing the Moon against a background of stars, with the phase and age in the lower right](preview.jpg)

## Requirements:

- Linux Mint Cinnamon with `gio` and `gsettings`
- Bash
- ImageMagick

These tools are usually pre-installed on Linux Mint Cinnamon. If ImageMagick is missing, you can install it with `sudo apt install imagemagick`.

## Installation:

1. Use the [Moonback installer](../../README.md#install) or install [moon-phase-render](https://github.com/desertplant/moon-phase-render) with the `scene` command (tested with 0.6.0). The script checks for `moon-phase-render` beside it, then Moonback's installed renderer, then `moon-phase-render` on PATH.
2. Open this folder in a terminal. You can also copy the entire `moon-phase-background-classic` folder somewhere writable, such as `~/Pictures`.
3. Run the script:

   ```bash
   ./moonback.sh
   ```

If the script isn't executable, run `chmod u+x moonback.sh` and try again.

The file `back.tif` in the same folder is now your desktop background. Each time you run the script, it replaces this file and deletes the temporary files so they don't pile up.

## Automatic Updates:

The script runs once and exits. You can have it run at login, at regular intervals, or both. Keep the folder in the same place after setting this up. Don't schedule both Classic and Moonback for the same desktop.

### At login

1. Open **Startup Applications** from the Linux Mint menu.
2. Click **+** and choose **Custom command**.
3. Enter `Moon Phase Background` as the name. Next to **Command**, click **Browse** and select `moonback.sh` in this folder.
4. Click **Add** and make sure the entry is enabled.

Your wallpaper will now update each time you log in.

### Every hour

If you leave your computer running for several days, you can also set up a cron job. Open a terminal and run `crontab -e` as your normal user, without `sudo`.

Add the following as a single line, then save and close the editor. This example assumes you copied the folder into `Pictures`. If you put it elsewhere, change the path at the end of the line.

```cron
0 * * * * bus="/run/user/$(id -u)/bus"; [ -S "$bus" ] && DBUS_SESSION_BUS_ADDRESS="unix:path=$bus" "$HOME/Pictures/moon-phase-background-classic/moonback.sh"
```

The script will run on the hour when your desktop session bus is available. To update every six hours instead, change `0 * * * *` to `0 */6 * * *`.

## Configuration:

- **Resolution:** The default is 5461 × 3640. For 8192 × 5461, change `isbig=false` to `isbig=true` near the top of `moonback.sh`.
- **Background Image:** The script uses `best_small.tif` by default and `best.tif` for `isbig=true`. You can replace either one with your own TIFF image of the same dimensions.

## Uninstall

Remove any cron jobs or Startup Applications entries you created. Choose another desktop background and delete the generated `back.tif` or your standalone copy of the Classic folder. This does not uninstall Moonback.

## Image Credits:

Thank you to NASA's Scientific Visualization Studio for making the lunar maps available to the public. You can find out more about the maps in the [NASA CGI Moon Kit](https://science.nasa.gov/svs/cgi-moon-kit/).

See the [image and font credits](renderer-licenses/README.md), [renderer license](renderer-licenses/LICENSE) and [script license](LICENSE).

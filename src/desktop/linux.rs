use super::{Path, Result};
use crate::util::{available, checked, query};
use std::{env, process::Command};

enum Backend {
    Cinnamon,
    Gnome,
    Mate,
    Xfce,
    Plasma,
    PlasmaDbus(&'static str),
    Pcmanfm(&'static str),
    Deepin,
    WaylandDaemon(&'static str),
    Sway,
    Hyprpaper,
    Feh,
    Portal,
}

impl Backend {
    fn program(&self) -> &'static str {
        match self {
            Self::Cinnamon | Self::Gnome | Self::Mate => "gsettings",
            Self::Xfce => "xfconf-query",
            Self::Plasma => "plasma-apply-wallpaperimage",
            Self::PlasmaDbus(tool) | Self::Pcmanfm(tool) | Self::WaylandDaemon(tool) => tool,
            Self::Deepin => "gdbus",
            Self::Sway => "swaymsg",
            Self::Hyprpaper => "hyprctl",
            Self::Feh => "feh",
            Self::Portal => "gjs",
        }
    }
}

fn present(name: &str) -> bool {
    env::var_os(name).is_some_and(|s| !s.is_empty())
}

fn native(desktop: &str) -> Option<Backend> {
    // XDG_CURRENT_DESKTOP can contain multiple names, e.g. ubuntu:GNOME.
    for name in desktop.split(':').map(str::trim) {
        let backend = match name {
            _ if name.contains("cinnamon") => Backend::Cinnamon,
            _ if name.contains("mate") => Backend::Mate,
            _ if name.contains("xfce") || name == "xubuntu" => Backend::Xfce,
            "lxde" | "lxde-pi" => Backend::Pcmanfm("pcmanfm"),
            "lxqt" => Backend::Pcmanfm("pcmanfm-qt"),
            "deepin" | "dde" => Backend::Deepin,
            _ if name.contains("kde") || name.starts_with("plasma") => {
                if available("plasma-apply-wallpaperimage") {
                    Backend::Plasma
                } else if available("qdbus6") {
                    Backend::PlasmaDbus("qdbus6")
                } else {
                    Backend::PlasmaDbus("qdbus")
                }
            }
            "pantheon" | "budgie" | "budgie-desktop" | "ubuntu" | "ubuntu-xorg" => Backend::Gnome,
            _ if name.contains("gnome") || name.contains("unity") => Backend::Gnome,
            _ => continue,
        };
        return Some(backend);
    }
    None
}

const PORTAL: &str = include_str!("portal.js");

fn portal_available() -> bool {
    query("gjs", &["-c", PORTAL]).is_some()
}

fn detect() -> Result<Backend> {
    let desktop = [
        "XDG_CURRENT_DESKTOP",
        "XDG_SESSION_DESKTOP",
        "DESKTOP_SESSION",
    ]
    .into_iter()
    .filter_map(|name| env::var(name).ok())
    .find(|name| !name.trim().is_empty())
    .unwrap_or_default()
    .to_ascii_lowercase();
    let sway = present("SWAYSOCK") || desktop.split(':').any(|name| name == "sway");
    let hyprland = present("HYPRLAND_INSTANCE_SIGNATURE") || desktop.contains("hyprland");
    let wayland = sway
        || hyprland
        || present("WAYLAND_DISPLAY")
        || env::var("XDG_SESSION_TYPE").is_ok_and(|s| s.eq_ignore_ascii_case("wayland"));

    if let Some(backend) = native(&desktop) {
        if available(backend.program()) {
            return Ok(backend);
        }
        if (wayland || present("DISPLAY")) && portal_available() {
            return Ok(Backend::Portal);
        }
        let needed = match backend {
            Backend::PlasmaDbus(_) => "plasma-apply-wallpaperimage, qdbus6 or qdbus",
            _ => backend.program(),
        };
        return Err(format!("{desktop} requires {needed} on PATH").into());
    }
    if wayland {
        // Use the user's running service. Never spawn or kill a wallpaper daemon.
        for client in ["awww", "swww"] {
            if query(client, &["query"]).is_some() {
                return Ok(Backend::WaylandDaemon(client));
            }
        }
        if sway && available("swaymsg") {
            return Ok(Backend::Sway);
        }
        if hyprland && query("hyprctl", &["hyprpaper", "listactive"]).is_some() {
            return Ok(Backend::Hyprpaper);
        }
    } else if present("DISPLAY") && available("feh") {
        // DISPLAY can also point to XWayland. Its root window isn't the desktop.
        return Ok(Backend::Feh);
    }
    if (wayland || present("DISPLAY")) && portal_available() {
        return Ok(Backend::Portal);
    }
    if wayland {
        Err("No Wayland wallpaper backend. Use a running awww/swww daemon, Sway with swaymsg, Hyprland with hyprpaper IPC, or the XDG Wallpaper portal with gjs.".into())
    } else {
        Err("No supported desktop detected. Run inside your graphical session, install feh for X11, or use --output PATH.png.".into())
    }
}

pub fn backend() -> Result<&'static str> {
    let backend = detect()?;
    Ok(match backend {
        Backend::Portal => "XDG Wallpaper portal (gjs)",
        Backend::Deepin => "Deepin Appearance (gdbus)",
        Backend::Hyprpaper => "hyprpaper (hyprctl)",
        _ => backend.program(),
    })
}

pub fn apply(path: &Path) -> Result<()> {
    let backend = detect()?;
    let tool = backend.program();
    let mut cmd = Command::new(tool);
    match backend {
        Backend::Cinnamon => checked(cmd.args([
            "set",
            "org.cinnamon.desktop.background",
            "picture-uri",
            &file_uri(path),
        ])),
        Backend::Gnome => {
            let schema = "org.gnome.desktop.background";
            let uri = file_uri(path);
            let keys = output(cmd.args(["list-keys", schema]))?;
            checked(Command::new(tool).args(["set", schema, "picture-uri", &uri]))?;
            if keys.lines().any(|key| key == "picture-uri-dark") {
                checked(Command::new(tool).args(["set", schema, "picture-uri-dark", &uri]))?;
            }
            Ok(())
        }
        Backend::Mate => checked(
            cmd.args(["set", "org.mate.background", "picture-filename"])
                .arg(path),
        ),
        Backend::Xfce => {
            let keys = output(cmd.args(["-c", "xfce4-desktop", "-l"]))?;
            let mut keys = keys
                .lines()
                .filter(|key| key.ends_with("/last-image"))
                .peekable();
            if keys.peek().is_none() {
                return Err("No XFCE wallpaper properties found".into());
            }
            for key in keys {
                checked(
                    Command::new(tool)
                        .args(["-c", "xfce4-desktop", "-p", key, "-s"])
                        .arg(path),
                )?;
            }
            Ok(())
        }
        Backend::Plasma => checked(cmd.arg(path)),
        Backend::PlasmaDbus(_) => {
            let script = format!("desktops().forEach(function(d) {{ d.wallpaperPlugin = 'org.kde.image'; d.currentConfigGroup = ['Wallpaper','org.kde.image','General']; d.writeConfig('Image', '{}'); }});", file_uri(path));
            checked(cmd.args([
                "org.kde.plasmashell",
                "/PlasmaShell",
                "org.kde.PlasmaShell.evaluateScript",
                &script,
            ]))
        }
        Backend::Pcmanfm(_) => checked(cmd.arg("--set-wallpaper").arg(path)),
        Backend::Deepin => output(cmd.args([
            "call",
            "--session",
            "--dest",
            "org.deepin.dde.Appearance1",
            "--object-path",
            "/org/deepin/dde/Appearance1",
            "--method",
            "org.deepin.dde.Appearance1.SetCurrentWorkspaceBackground",
            &file_uri(path),
        ]))
        .map(|_| ()),
        Backend::WaylandDaemon(_) => checked(cmd.arg("img").arg(path)),
        Backend::Sway => {
            // swaymsg joins its arguments into a command; Sway then expands paths.
            let name = path.to_str().ok_or("Sway needs a UTF-8 cache path")?;
            if name
                .chars()
                .any(|c| c.is_control() || r#""'\$`;,[]*?{}|&<>()"#.contains(c))
            {
                return Err(
                    "Sway cannot safely interpret this path; use a simpler --cache-dir".into(),
                );
            }
            checked(cmd.arg(format!(r#"output * bg "{name}" fill"#)))
        }
        Backend::Hyprpaper => hyprpaper(path),
        Backend::Feh => checked(cmd.arg("--bg-scale").arg(path)),
        Backend::Portal => checked(cmd.args(["-c", PORTAL]).arg(path)),
    }
}

fn hyprpaper(path: &Path) -> Result<()> {
    let name = path.to_str().ok_or("hyprpaper needs a UTF-8 cache path")?;
    if name.contains(',') || name.chars().any(char::is_control) {
        return Err("hyprpaper needs a --cache-dir without commas or control characters".into());
    }
    // A blank output is only a fallback in modern hyprpaper. Target each monitor.
    let monitors = output(Command::new("hyprctl").arg("monitors"))?;
    let mut outputs = monitors
        .lines()
        .filter_map(|line| line.strip_prefix("Monitor ")?.split_whitespace().next())
        .peekable();
    if outputs.peek().is_none() {
        return Err("hyprctl reported no active monitors".into());
    }
    for monitor in outputs {
        let reply = output(Command::new("hyprctl").args([
            "hyprpaper",
            "wallpaper",
            &format!("{monitor},{name}"),
        ]))?;
        // hyprctl can exit successfully with an IPC error message.
        if !matches!(reply.trim(), "" | "ok") {
            return Err(format!("hyprpaper on {monitor}: {}", reply.trim()).into());
        }
    }
    Ok(())
}

fn output(command: &mut Command) -> Result<String> {
    let result = command.output()?;
    if !result.status.success() {
        return Err(format!(
            "{}: {}",
            command.get_program().to_string_lossy(),
            String::from_utf8_lossy(&result.stderr).trim()
        )
        .into());
    }
    Ok(String::from_utf8(result.stdout)?)
}

fn file_uri(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut uri = String::from("file://");
    for &byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            uri.push(byte as char);
        } else {
            use std::fmt::Write;
            write!(uri, "%{byte:02X}").unwrap();
        }
    }
    uri
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wallpaper_uris_escape_spaces_quotes_percent_and_unicode() {
        assert_eq!(
            file_uri(Path::new("/tmp/a '100%'/月.png")),
            "file:///tmp/a%20%27100%25%27/%E6%9C%88.png"
        );
    }
}

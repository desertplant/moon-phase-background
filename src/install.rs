//! Per-user install from a verified release bundle. No elevated privileges or
//! shell profile changes. Never recursively delete an installation directory.
use crate::{schedule, util, Result};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

const STAMP: &str = ".moonback-managed";
const OWNER: &str = "moon-phase-background/v1";
const APP: &str = if cfg!(windows) {
    "moonback.exe"
} else {
    "moonback"
};
const RENDERER: &str = if cfg!(windows) {
    "moon-phase-render-rs.exe"
} else {
    "moon-phase-render-rs"
};
const FILES: [&str; 5] = [APP, RENDERER, "LICENSE", "THIRD_PARTY.txt", "bundle.json"];

fn directory() -> Result<PathBuf> {
    #[cfg(windows)]
    let path =
        PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("Missing LOCALAPPDATA")?).join("Moonback");
    #[cfg(unix)]
    let path = util::home()?.join(".local/share/moonback");
    if !path.is_absolute() {
        return Err("Installation requires an absolute home directory".into());
    }
    Ok(path)
}

fn managed(dir: &Path) -> bool {
    !dir.is_symlink() && fs::read_to_string(dir.join(STAMP)).is_ok_and(|s| s == OWNER)
}

#[cfg(unix)]
fn launcher() -> Result<PathBuf> {
    Ok(util::home()?.join(".local/bin/moonback"))
}

pub fn install() -> Result<()> {
    let dir = directory()?;
    let source = env::current_exe()?;
    let bundle = source.parent().ok_or("Cannot find release directory")?;
    if dir.symlink_metadata().is_ok() && !managed(&dir) {
        return Err(format!("Refusing to overwrite {}", dir.display()).into());
    }
    #[cfg(unix)]
    let link = launcher()?;
    #[cfg(unix)]
    {
        if link.symlink_metadata().is_ok() && fs::read_link(&link).ok() != Some(dir.join(APP)) {
            return Err(format!("Another command already exists at {}", link.display()).into());
        }
        fs::create_dir_all(link.parent().unwrap())?;
    }

    // Stage everything on the destination filesystem. Test both executables
    // together before touching an existing installation or its schedule.
    let stage = util::TempDir::new(dir.parent().unwrap())?;
    for name in FILES {
        fs::copy(bundle.join(name), stage.0.join(name))
            .map_err(|e| format!("Missing or unreadable release file {name}: {e}"))?;
    }
    fs::write(stage.0.join(STAMP), OWNER)?;
    util::checked(
        Command::new(stage.0.join(APP))
            .args(["--check", "--quiet", "--renderer"])
            .arg(stage.0.join(RENDERER))
            .env_remove("MOON_PHASE_BACKGROUND_CACHE_DIR"),
    )?;
    if !dir.try_exists()? {
        fs::rename(&stage.0, &dir)?;
    } else {
        if !managed(&dir) {
            return Err("Installation changed; try again".into());
        }
        for name in FILES {
            fs::rename(stage.0.join(name), dir.join(name))?;
        }
    }

    #[cfg(unix)]
    {
        if !link.is_symlink() {
            std::os::unix::fs::symlink(dir.join(APP), &link)?;
        }
        let on_path =
            env::var_os("PATH").is_some_and(|p| env::split_paths(&p).any(|p| p.join(APP) == link));
        let run = if on_path {
            "moonback"
        } else {
            "~/.local/bin/moonback"
        };
        println!("Installed. Set your wallpaper: {run}");
        println!("Optional login updates: {run} schedule startup");
    }
    #[cfg(windows)]
    println!(r#"Installed. Set your wallpaper: & "$env:LOCALAPPDATA\Moonback\moonback.exe""#);
    Ok(())
}

pub fn uninstall() -> Result<()> {
    let dir = directory()?;
    if !managed(&dir) || env::current_exe()?.canonicalize()? != dir.join(APP).canonicalize()? {
        return Err("Run uninstall from an installer-managed copy of moonback".into());
    }
    schedule::run(&["remove".into()])?;
    #[cfg(unix)]
    {
        let link = launcher()?;
        if fs::read_link(&link).ok() == Some(dir.join(APP)) {
            fs::remove_file(link)?;
        }
    }
    for name in FILES.into_iter().skip(1).chain([STAMP]) {
        let file = dir.join(name);
        if file.try_exists()? {
            fs::remove_file(file)?;
        }
    }
    #[cfg(unix)]
    {
        fs::remove_file(dir.join(APP))?;
        let _ = fs::remove_dir(dir); // Keep personal files, if any.
    }
    #[cfg(windows)]
    {
        // Windows holds the executable open until this process terminates.
        // Wait for this PID only, then delete the exact file, never a tree.
        let _cleanup = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command",
                r#"Wait-Process -Id $env:MB_PID -ErrorAction SilentlyContinue
                   [IO.File]::Delete($env:MB_EXE)
                   $dir = [IO.Path]::GetDirectoryName($env:MB_EXE)
                   if (![IO.Directory]::GetFileSystemEntries($dir).Length) { [IO.Directory]::Delete($dir) }"#])
            .env("MB_PID", std::process::id().to_string())
            .env("MB_EXE", dir.join(APP))
            .spawn()?;
    }
    println!("Moonback removed. Kept wallpapers, maps and personal files.");
    Ok(())
}

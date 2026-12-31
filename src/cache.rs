use crate::{util, Result};
use std::{
    env,
    fs::{self, File, OpenOptions, TryLockError},
    path::{Path, PathBuf},
    time::SystemTime,
};

const NAMES: [&str; 2] = ["moon-0.png", "moon-1.png"];

pub fn directory(override_dir: Option<&Path>) -> Result<PathBuf> {
    if let Some(path) = override_dir {
        return util::absolute(path);
    }
    let root = if cfg!(windows) {
        match env::var_os("LOCALAPPDATA").filter(|s| !s.is_empty()) {
            Some(path) => PathBuf::from(path),
            None => util::home()?.join("AppData/Local"),
        }
    } else if cfg!(target_os = "macos") {
        util::home()?.join("Library/Caches")
    } else {
        match env::var_os("XDG_CACHE_HOME").filter(|s| !s.is_empty()) {
            Some(path) => PathBuf::from(path),
            None => util::home()?.join(".cache"),
        }
    };
    util::absolute(root.join("moon-phase-background"))
}

pub fn lock(folder: &Path) -> Result<Option<File>> {
    fs::create_dir_all(folder)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(folder.join(".lock"))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}

pub fn current(folder: &Path) -> Result<Option<PathBuf>> {
    match fs::read_to_string(folder.join(".current")) {
        Ok(name) if NAMES.contains(&name.trim()) && folder.join(name.trim()).is_file() => {
            return Ok(Some(folder.join(name.trim())))
        }
        Ok(name) if name.trim() == "none" => return Ok(None),
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
        _ => {}
    }
    // Support caches from the previous version, which had no marker.
    let mut latest: Option<(SystemTime, PathBuf)> = None;
    for path in NAMES
        .map(|name| folder.join(name))
        .into_iter()
        .filter(|p| p.is_file())
    {
        let modified = path.metadata()?.modified()?;
        if latest.as_ref().is_none_or(|(time, _)| modified > *time) {
            latest = Some((modified, path));
        }
    }
    Ok(latest.map(|(_, path)| path))
}

pub fn destination(folder: &Path) -> Result<PathBuf> {
    let active = current(folder)?;
    // Pin the inferred active file when migrating an older cache. A failed
    // desktop update must not make its newer, unapplied file look active.
    if let Some(path) = &active {
        let name = path.file_name().unwrap().to_string_lossy();
        if fs::read_to_string(folder.join(".current"))
            .ok()
            .is_none_or(|saved| saved.trim() != name)
        {
            remember(folder, path)?;
        }
    } else {
        // A failed first apply is not a legacy wallpaper.
        util::atomic_write(&folder.join(".current"), b"none")?;
    }
    Ok(NAMES
        .map(|name| folder.join(name))
        .into_iter()
        .find(|p| Some(p) != active.as_ref())
        .unwrap())
}

pub fn remember(folder: &Path, path: &Path) -> Result<()> {
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| NAMES.contains(s))
        .ok_or("Invalid cache slot")?;
    util::atomic_write(&folder.join(".current"), name.as_bytes())
}

pub fn clear(folder: &Path) -> Result<()> {
    let active = current(folder)?;
    for path in NAMES.map(|name| folder.join(name)) {
        if Some(&path) != active.as_ref() {
            remove(&path)?;
        }
        remove(&path.with_extension("json"))?;
    }
    Ok(())
}

fn remove(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

pub fn info(folder: &Path) -> Result<String> {
    let mut count = 0;
    let mut bytes = 0;
    for path in NAMES
        .map(|name| folder.join(name))
        .into_iter()
        .filter(|p| p.is_file())
    {
        count += 1;
        bytes += path.metadata()?.len();
    }
    Ok(format!(
        "{}\n{count} wallpaper(s), {bytes} bytes\nCurrent: {}",
        folder.display(),
        current(folder)?.map_or_else(|| "none".into(), |p| p.display().to_string())
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_first_apply_does_not_create_an_active_wallpaper() {
        let tmp = util::TempDir::new(&env::temp_dir()).unwrap();
        let image = destination(&tmp.0).unwrap();
        fs::write(&image, b"not applied").unwrap();
        assert_eq!(current(&tmp.0).unwrap(), None);
        clear(&tmp.0).unwrap();
        assert!(!image.exists());
    }

    #[test]
    fn current_marker_survives_failed_apply_and_cleanup_preserves_user_files() {
        let tmp = util::TempDir::new(&env::temp_dir()).unwrap();
        let root = &tmp.0;
        let active = destination(root).unwrap();
        fs::write(&active, b"active").unwrap();
        remember(root, &active).unwrap();
        let next = destination(root).unwrap();
        fs::write(&next, b"not applied").unwrap();
        assert_eq!(current(root).unwrap(), Some(active.clone()));
        assert_eq!(destination(root).unwrap(), next);
        fs::write(root.join("my-export.png"), b"export").unwrap();
        fs::create_dir(root.join("maps")).unwrap();
        fs::write(next.with_extension("json"), b"{}").unwrap();
        clear(root).unwrap();
        assert_eq!(fs::read(active).unwrap(), b"active");
        assert!(!next.exists());
        assert!(!next.with_extension("json").exists());
        assert!(root.join("my-export.png").exists());
        assert!(root.join("maps").is_dir());
    }

    #[test]
    fn lock_is_nonblocking_and_released_by_drop() {
        let tmp = util::TempDir::new(&env::temp_dir()).unwrap();
        let guard = lock(&tmp.0).unwrap().unwrap();
        assert!(lock(&tmp.0).unwrap().is_none());
        drop(guard);
        assert!(lock(&tmp.0).unwrap().is_some());
    }
}

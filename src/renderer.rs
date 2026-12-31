use crate::{
    cli::{Options, SizeMode},
    display::{self, Size},
    util::{self, TempDir},
    Result,
};
use std::{
    env,
    ffi::{OsStr, OsString},
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

fn find(name: &OsStr) -> Result<Option<PathBuf>> {
    let expanded = if Path::new(name).starts_with("~") {
        util::absolute(name)?
    } else {
        PathBuf::from(name)
    };
    let paths = if expanded.components().count() > 1 || expanded.is_absolute() {
        vec![expanded]
    } else {
        env::split_paths(&env::var_os("PATH").unwrap_or_default())
            .map(|dir| dir.join(&expanded))
            .collect()
    };
    for path in paths {
        if util::executable(&path) {
            return Ok(Some(util::absolute(path)?));
        }
        #[cfg(windows)]
        {
            let extended = path.with_extension("exe");
            if path.extension().is_none() && util::executable(&extended) {
                return Ok(Some(util::absolute(extended)?));
            }
        }
    }
    Ok(None)
}

pub fn resolve(selected: Option<&OsStr>) -> Result<PathBuf> {
    if selected.is_none() {
        if let Ok(app) = env::current_exe() {
            if let Some(folder) = app.parent() {
                let name = if cfg!(windows) {
                    "moon-phase-render-rs.exe"
                } else {
                    "moon-phase-render-rs"
                };
                let bundled = folder.join(name);
                if util::executable(&bundled) {
                    return Ok(bundled);
                }
            }
        }
    }
    let names = match selected {
        Some(name) => vec![name],
        None => vec![
            OsStr::new("moon-phase-render-rs"),
            OsStr::new("moon-phase-render"),
        ],
    };
    for name in names {
        if let Some(path) = find(name)? {
            return Ok(path);
        }
    }
    Err("Renderer missing. Run the Moonback installer or use --renderer PATH.".into())
}

pub fn arguments(opts: &Options, output: &Path) -> Result<Vec<OsString>> {
    let mut args = vec!["scene".into()];
    if let Some(config) = &opts.config {
        args.extend(["--config".into(), config.as_os_str().into()]);
        if let Some(detail) = &opts.map_size {
            args.extend(["--map-size".into(), detail.clone()]);
        }
    } else {
        args.extend([
            "--map-size".into(),
            opts.map_size.clone().unwrap_or_else(|| "4k".into()),
            "--sky".into(),
            "constellations".into(),
            "--no-highlight".into(),
            "--no-features".into(),
        ]);
    }
    let size = match opts.size {
        SizeMode::Config => None,
        SizeMode::Fixed(size) => Some(size),
        SizeMode::Auto => Some(display::detect().unwrap_or_else(|| {
            if !opts.quiet {
                eprintln!("moonback: could not detect display size; using 1920 x 1080. Use --size WIDTH HEIGHT to set it.");
            }
            Size::FALLBACK
        })),
    };
    if let Some(Size(width, height)) = size {
        args.extend([
            "--size".into(),
            width.to_string().into(),
            height.to_string().into(),
        ]);
    }
    // Current time always overrides a fixed date in a reusable scene design.
    args.extend([
        "--date".into(),
        match &opts.date {
            Some(date) => date.clone(),
            None => utc_now()?.into(),
        },
    ]);
    args.extend(["--output".into(), output.as_os_str().into()]);
    if opts.offline {
        args.push("--offline".into());
    }
    if opts.quiet {
        args.push("--quiet".into());
    }
    Ok(args)
}

pub fn check(opts: &Options) -> Result<PathBuf> {
    if let Some(config) = &opts.config {
        fs::File::open(config)?;
    }
    let executable = resolve(opts.renderer.as_deref())?;
    let result = Command::new(&executable)
        .args(["scene", "--help"])
        .output()?;
    let help = String::from_utf8_lossy(&result.stdout);
    if !result.status.success()
        || !["--config", "--date", "--output", "--size", "--map-size"]
            .iter()
            .all(|flag| help.contains(flag))
    {
        return Err(format!("{} does not expose the scene CLI. Use a build supporting 'scene --config ... --output ...'.\n{}",
            executable.display(), String::from_utf8_lossy(&result.stderr).trim()).into());
    }
    Ok(executable)
}

pub fn render(opts: &Options, output: &Path) -> Result<()> {
    let executable = resolve(opts.renderer.as_deref())?;
    let tmp = TempDir::new(output.parent().ok_or("Missing output directory")?)?;
    let staged = tmp.0.join("wallpaper.png");
    let mut command = Command::new(executable);
    command.args(arguments(opts, &staged)?);
    if opts.quiet {
        command.stdout(Stdio::null());
    }
    util::checked(&mut command)?;
    let mut signature = [0; 8];
    fs::File::open(&staged)?.read_exact(&mut signature)?;
    if &signature != b"\x89PNG\r\n\x1a\n" {
        return Err("Renderer did not produce a PNG; previous image preserved".into());
    }
    // Full validation belongs to the renderer. Its JSON/temporary files stay in tmp.
    fs::rename(staged, output)?;
    Ok(())
}

pub fn utc_now() -> Result<String> {
    Ok(utc_timestamp(
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
    ))
}

fn utc_timestamp(seconds: u64) -> String {
    // Gregorian civil date from days since the Unix epoch (400-year eras).
    let days = (seconds / 86400) as i64 + 719468;
    let era = days / 146097;
    let doe = days - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        seconds % 86400 / 3600,
        seconds % 3600 / 60,
        seconds % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn utc_dates_include_leap_years_and_century_boundaries() {
        for (seconds, expected) in [
            (0, "1970-01-01T00:00:00Z"),
            (951827696, "2000-02-29T12:34:56Z"),
            (1798632000, "2026-12-30T12:00:00Z"),
            (4107542400, "2100-03-01T00:00:00Z"),
        ] {
            assert_eq!(utc_timestamp(seconds), expected);
        }
    }
}

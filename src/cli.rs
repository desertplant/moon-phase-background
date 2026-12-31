use crate::{display::Size, util, Result};
use std::{env, ffi::OsString, path::PathBuf};

pub const HELP: &str = "moonback — set your desktop background to the current Moon phase

Usage: moonback [OPTIONS]
       moonback schedule [startup|daily|hourly|6h|30m|status|remove] [OPTIONS] [-- WALLPAPER_OPTIONS]
       moonback uninstall   Remove the installed copy and its managed schedule

  --map-size 2k|4k|8k  Moon surface detail (default 4k; 2k needs no map download)
  --renderer PATH    Override the renderer included with the application
  --config PATH      Renderer TOML scene design
  --output PATH.png  Export without changing the wallpaper
  --date TIMESTAMP   Override current UTC time (renderer validates the date)
  --size WIDTH HEIGHT  Fixed wallpaper dimensions in pixels
  --size auto        Match the primary display (default; fallback 1920 x 1080)
  --size config      Use the dimensions in the renderer's config/defaults
  --offline          Tell the renderer to use local assets only
  --quiet            Hide progress; errors remain visible
  --cache-dir PATH   Override the platform wallpaper cache
  --cache-info       Show cache path and size, then exit
  --clear-cache      Remove inactive cached wallpapers, keeping the current image
  --check            Check renderer and report wallpaper backend without making changes
  -h, --help         Show this help
  -V, --version      Show version

Use a renderer TOML file for custom designs.
Use 'moonback schedule --help' for scheduling.";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Run,
    Info,
    Clear,
    Check,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SizeMode {
    Auto,
    Config,
    Fixed(Size),
}

impl SizeMode {
    pub fn flags(self) -> Vec<OsString> {
        match self {
            Self::Auto => vec!["--size".into(), "auto".into()],
            Self::Config => vec!["--size".into(), "config".into()],
            Self::Fixed(Size(width, height)) => vec![
                "--size".into(),
                width.to_string().into(),
                height.to_string().into(),
            ],
        }
    }
}

#[derive(Clone, Debug)]
pub struct Options {
    pub renderer: Option<OsString>,
    pub config: Option<PathBuf>,
    pub output: Option<PathBuf>,
    pub date: Option<OsString>,
    pub size: SizeMode,
    pub map_size: Option<OsString>,
    pub cache_dir: Option<PathBuf>,
    pub offline: bool,
    pub quiet: bool,
    pub action: Action,
}

impl Options {
    pub fn parse(args: &[OsString]) -> Result<Option<Self>> {
        let mut opts = Self {
            renderer: env::var_os("MOON_PHASE_BACKGROUND_RENDERER"),
            config: None,
            output: None,
            date: None,
            size: SizeMode::Auto,
            map_size: None,
            cache_dir: env::var_os("MOON_PHASE_BACKGROUND_CACHE_DIR")
                .map(util::absolute)
                .transpose()?,
            offline: false,
            quiet: false,
            action: Action::Run,
        };
        let mut it = args.iter();
        while let Some(arg) = it.next() {
            let text = arg.to_str().ok_or("Invalid option encoding")?;
            let (flag, inline) = text
                .split_once('=')
                .map_or((text, None), |(k, v)| (k, Some(v)));
            let takes_value = matches!(
                flag,
                "--renderer"
                    | "--config"
                    | "--output"
                    | "--date"
                    | "--cache-dir"
                    | "--size"
                    | "--map-size"
            );
            if inline.is_some() && !takes_value {
                return Err(format!("Unexpected value for {flag}").into());
            }
            let value = if takes_value {
                Some(match inline {
                    Some("") => return Err(format!("{flag} needs a value").into()),
                    Some(v) => OsString::from(v),
                    None => it
                        .next()
                        .filter(|v| !v.is_empty())
                        .ok_or_else(|| format!("{flag} needs a value"))?
                        .clone(),
                })
            } else {
                None
            };
            match flag {
                "-h" | "--help" => {
                    println!("{HELP}");
                    return Ok(None);
                }
                "-V" | "--version" => {
                    println!("moonback {}", env!("CARGO_PKG_VERSION"));
                    return Ok(None);
                }
                "--renderer" => opts.renderer = value,
                "--config" => opts.config = Some(util::absolute(value.unwrap())?),
                "--output" => opts.output = Some(util::absolute(value.unwrap())?),
                "--cache-dir" => opts.cache_dir = Some(util::absolute(value.unwrap())?),
                "--date" => opts.date = value,
                "--map-size" => {
                    let detail = value.unwrap();
                    if !matches!(detail.to_str(), Some("2k" | "4k" | "8k")) {
                        return Err("Use --map-size 2k, 4k or 8k".into());
                    }
                    opts.map_size = Some(detail);
                }
                "--size" => {
                    let value = value.unwrap();
                    opts.size = match value.to_str() {
                        Some("auto") => SizeMode::Auto,
                        Some("config") => SizeMode::Config,
                        Some(width) => {
                            let width = width.parse::<u32>().map_err(|_| {
                                "Use --size auto, --size config, or --size WIDTH HEIGHT"
                            })?;
                            let height = it
                                .next()
                                .and_then(|s| s.to_str())
                                .and_then(|s| s.parse::<u32>().ok())
                                .ok_or("--size needs a numeric WIDTH and HEIGHT")?;
                            let size = Size(width, height);
                            if !size.valid() {
                                return Err(
                                    "Wallpaper dimensions must each be between 160 and 8192 pixels"
                                        .into(),
                                );
                            }
                            SizeMode::Fixed(size)
                        }
                        None => return Err("Invalid size encoding".into()),
                    };
                }
                "--offline" => opts.offline = true,
                "--quiet" => opts.quiet = true,
                "--cache-info" | "--clear-cache" | "--check" => {
                    if opts.action != Action::Run {
                        return Err("Choose only one cache/check action".into());
                    }
                    opts.action = match flag {
                        "--cache-info" => Action::Info,
                        "--clear-cache" => Action::Clear,
                        _ => Action::Check,
                    };
                }
                _ => return Err(format!("Unknown option: {text}. Use --help.").into()),
            }
        }
        if let Some(path) = &opts.output {
            if !path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("png"))
            {
                return Err("--output must be a .png file".into());
            }
        }
        if opts.action != Action::Run && (opts.output.is_some() || opts.date.is_some()) {
            return Err("Cache/check actions cannot be combined with --output or --date".into());
        }
        Ok(Some(opts))
    }
}

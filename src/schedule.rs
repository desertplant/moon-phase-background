//! Per-user OS scheduling. Installation writes a job; it never starts a render.
use crate::{
    cache,
    cli::{Action, Options},
    renderer, util, Result,
};
use std::{
    env,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const LABEL: &str = "io.github.desertplant.moonback";
const UNIT: &str = "moonback-auto";
const MARKER: &str = "Managed by moon-phase-background: ";
const LEGACY_MARKER: &str = "Managed by moon-phase-background/schedule.py: ";
const HELP: &str = "Usage: moonback schedule PLAN [OPTIONS] [-- WALLPAPER_OPTIONS]

Plans: startup, daily, hourly, 6h, 30m, status, remove
  --at HH:MM    Daily local time (default 09:00)
  --dry-run     Preview without writing settings or checking executables
  -h, --help    Show this help

Examples:
  moonback schedule 6h --dry-run -- --config moon.toml
  moonback schedule daily --at 09:00 -- --config moon.toml --offline
  moonback schedule status
  moonback schedule remove

Setup saves or replaces this user's job. Sign out and back in to start it.
No administrator privileges or resident process are required.";

#[derive(Debug, PartialEq)]
enum Plan {
    Startup,
    Daily(u8, u8),
    Interval(u32),
}
impl Plan {
    fn parse(choice: &str, at: Option<&str>) -> Result<Self> {
        if at.is_some() && choice != "daily" {
            return Err("--at is only for daily updates".into());
        }
        match choice {
            "startup" => Ok(Self::Startup),
            "daily" => {
                let time = at.unwrap_or("09:00");
                let (hour, minute) = time.split_once(':').ok_or("Use HH:MM, e.g. 09:00")?;
                if hour.len() != 2
                    || minute.len() != 2
                    || !hour
                        .bytes()
                        .chain(minute.bytes())
                        .all(|b| b.is_ascii_digit())
                {
                    return Err("Use HH:MM, e.g. 09:00".into());
                }
                let (hour, minute) = (hour.parse::<u8>()?, minute.parse::<u8>()?);
                if hour > 23 || minute > 59 {
                    return Err("Daily time must be between 00:00 and 23:59".into());
                }
                Ok(Self::Daily(hour, minute))
            }
            "hourly" => Ok(Self::Interval(60)),
            _ => {
                let (number, factor) = if let Some(s) = choice.strip_suffix('m') {
                    (s, 1)
                } else if let Some(s) = choice.strip_suffix('h') {
                    (s, 60)
                } else {
                    return Err("Choose startup, daily, hourly, an interval like 30m or 6h, status or remove".into());
                };
                if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
                    return Err("Invalid interval".into());
                }
                let minutes = number
                    .parse::<u32>()?
                    .checked_mul(factor)
                    .filter(|m| (1..=31 * 1440).contains(m))
                    .ok_or("Choose an interval from 1 minute to 31 days")?;
                Ok(Self::Interval(minutes))
            }
        }
    }
    fn description(&self) -> String {
        match self {
            Self::Startup => "At login".into(),
            Self::Daily(h, m) => format!("Daily at {h:02}:{m:02} (local time)"),
            Self::Interval(m) => format!("At login and every {m} minutes"),
        }
    }
}

pub fn run(args: &[OsString]) -> Result<()> {
    let split = args.iter().position(|s| s == "--").unwrap_or(args.len());
    let mut it = args[..split].iter();
    let mut choice = None;
    let mut at = None;
    let mut dry_run = false;
    while let Some(arg) = it.next() {
        let text = arg.to_str().ok_or("Invalid schedule argument")?;
        match text {
            "--help" | "-h" => {
                println!("{HELP}");
                return Ok(());
            }
            "--dry-run" => dry_run = true,
            "--at" => {
                at = Some(
                    it.next()
                        .and_then(|v| v.to_str())
                        .ok_or("--at needs HH:MM")?,
                )
            }
            _ if text.starts_with("--at=") => at = Some(&text[5..]),
            _ if !text.starts_with('-') && choice.is_none() => choice = Some(text),
            _ => return Err(format!("Unknown schedule option: {text}").into()),
        }
    }
    let Some(choice) = choice else {
        println!("{HELP}");
        return Ok(());
    };
    let flags = if split < args.len() {
        &args[split + 1..]
    } else {
        &[]
    };
    if matches!(choice, "status" | "remove") {
        if !flags.is_empty() || at.is_some() {
            return Err("status/remove do not accept wallpaper options or --at".into());
        }
        return manage(choice, None, &[], dry_run);
    }
    let plan = Plan::parse(choice, at)?;
    let opts =
        Options::parse(flags)?.ok_or("Specify wallpaper options, without --help/--version")?;
    if opts.date.is_some() || opts.output.is_some() || opts.action != Action::Run {
        return Err("Schedules only accept live wallpaper options; leave out date, output and cache/check actions".into());
    }
    let mut command = vec![env::current_exe()?.into_os_string()];
    let executable = if dry_run {
        // Missing renderer installations must not prevent previews.
        opts.renderer
            .as_deref()
            .map(|p| {
                let path = Path::new(p);
                if path.components().count() > 1 {
                    util::absolute(path).map(PathBuf::into_os_string)
                } else {
                    Ok(p.to_owned())
                }
            })
            .transpose()?
    } else {
        Some(renderer::resolve(opts.renderer.as_deref())?.into_os_string())
    };
    if let Some(executable) = executable {
        command.extend(["--renderer".into(), executable]);
    }
    if let Some(config) = &opts.config {
        command.extend(["--config".into(), config.as_os_str().into()]);
    }
    // Keep auto as a mode, so monitor changes take effect on every update.
    command.extend(opts.size.flags());
    if let Some(detail) = &opts.map_size {
        command.extend(["--map-size".into(), detail.clone()]);
    }
    command.extend([
        "--cache-dir".into(),
        cache::directory(opts.cache_dir.as_deref())?.into_os_string(),
    ]);
    if opts.offline {
        command.push("--offline".into());
    }
    if opts.quiet {
        command.push("--quiet".into());
    }
    if !dry_run {
        renderer::check(&opts)?;
        if cfg!(target_os = "linux") && plan != Plan::Startup {
            let result = Command::new("systemd-run").arg("--version").output()
                .map_err(|error| format!("Recurring updates need systemd-run; use startup or manual scheduling: {error}"))?;
            if !result.status.success() {
                return Err("systemd-run is unavailable; use startup or manual scheduling".into());
            }
        }
    }
    manage("install", Some(&plan), &command, dry_run)
}

fn manage(action: &str, plan: Option<&Plan>, command: &[OsString], dry_run: bool) -> Result<()> {
    if cfg!(windows) {
        return windows_task(action, plan, command, dry_run);
    }
    let path = entry_path()?;
    let old = existing(&path)?;
    println!("{}", path.display());
    if action == "status" {
        println!("{}", old.as_deref().unwrap_or("Not installed."));
        return Ok(());
    }
    if action == "remove" && old.is_none() {
        println!("Not installed.");
        return Ok(());
    }
    let new = plan
        .map(|plan| {
            if cfg!(target_os = "macos") {
                mac_entry(plan, command)
            } else {
                linux_entry(plan, command)
            }
        })
        .transpose()?;
    if let Some(content) = &new {
        println!("{content}");
    }
    if dry_run {
        println!("Preview only: would {action} the schedule. Nothing changed.");
        return Ok(());
    }
    if old == new {
        println!("Already configured. No changes.");
        return Ok(());
    }
    if existing(&path)? != old {
        return Err("Schedule changed during setup; try again".into());
    }
    match new {
        Some(content) => util::atomic_write(&path, content.as_bytes())?,
        None => fs::remove_file(&path)?,
    }
    if let Some(old) = &old {
        if cfg!(target_os = "macos") {
            // LaunchAgent can be loaded independently of its on-disk plist.
            let uid = util_output(Command::new("id").arg("-u"))?;
            stop(
                Command::new("launchctl").args(["bootout", &format!("gui/{}/{LABEL}", uid.trim())]),
            );
        } else if old.contains(&format!("--unit={UNIT}")) {
            stop(Command::new("systemctl").args(["--user", "stop", &format!("{UNIT}.timer")]));
        }
    }
    println!(
        "{}",
        if action == "remove" {
            "Schedule removed."
        } else {
            "Schedule saved. Sign out and back in to start it."
        }
    );
    Ok(())
}

fn stop(command: &mut Command) {
    if !command.output().is_ok_and(|o| o.status.success()) {
        eprintln!("Could not confirm the previous timer was stopped; sign out and back in if it is still active.");
    }
}

fn entry_path() -> Result<PathBuf> {
    if cfg!(target_os = "macos") {
        return Ok(util::home()?.join(format!("Library/LaunchAgents/{LABEL}.plist")));
    }
    let root = match env::var_os("XDG_CONFIG_HOME").filter(|s| !s.is_empty()) {
        Some(p) => PathBuf::from(p),
        None => util::home()?.join(".config"),
    };
    util::absolute(root.join(format!("autostart/{LABEL}.desktop")))
}

fn existing(path: &Path) -> Result<Option<String>> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
        Ok(m) if m.file_type().is_symlink() => {
            return Err(format!("Refusing to manage symlink {}", path.display()).into())
        }
        _ => {}
    }
    let content = fs::read_to_string(path)?;
    let owned = if path.extension().is_some_and(|s| s == "plist") {
        content.contains(LABEL) && (content.contains(MARKER) || content.contains(LEGACY_MARKER))
    } else {
        content.lines().any(|s| {
            s.starts_with(&format!("Comment={MARKER}"))
                || s.starts_with(&format!("Comment={LEGACY_MARKER}"))
        })
    };
    if !owned {
        return Err(format!(
            "Not a moonback-managed schedule; leaving {} alone",
            path.display()
        )
        .into());
    }
    Ok(Some(content))
}

fn desktop_arg(arg: &str) -> Result<String> {
    if arg.chars().any(|c| c.is_control()) {
        return Err("Desktop entries cannot contain control characters".into());
    }
    let mut escaped = String::new();
    for c in arg.chars() {
        if "\\\"$`".contains(c) {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    Ok(format!(
        "\"{}\"",
        escaped.replace('\\', "\\\\").replace('%', "%%")
    ))
}

fn linux_entry(plan: &Plan, command: &[OsString]) -> Result<String> {
    let mut args = Vec::<String>::new();
    if *plan != Plan::Startup {
        args.extend([
            "systemd-run".into(),
            "--user".into(),
            format!("--unit={UNIT}"),
            "--setenv=XDG_CURRENT_DESKTOP".into(),
        ]);
        for name in [
            "DISPLAY",
            "WAYLAND_DISPLAY",
            "XAUTHORITY",
            "DBUS_SESSION_BUS_ADDRESS",
            "XDG_SESSION_TYPE",
            "XDG_SESSION_DESKTOP",
            "DESKTOP_SESSION",
            "SWAYSOCK",
            "HYPRLAND_INSTANCE_SIGNATURE",
        ] {
            if env::var_os(name).is_some() {
                args.push(format!("--setenv={name}"));
            }
        }
        match plan {
            Plan::Daily(h, m) => args.push(format!("--on-calendar={h:02}:{m:02}")),
            Plan::Interval(m) => {
                args.extend(["--on-active=10s".into(), format!("--on-unit-active={m}min")])
            }
            _ => {}
        }
        args.extend([
            "--timer-property=WakeSystem=false".into(),
            "--timer-property=AccuracySec=1min".into(),
            "--".into(),
        ]);
    }
    for arg in command {
        let arg = arg.to_str().ok_or("Schedule paths must be valid UTF-8")?;
        args.push(if *plan == Plan::Startup {
            arg.into()
        } else {
            arg.replace('$', "$$")
        });
    }
    let line = args
        .iter()
        .map(|s| desktop_arg(s))
        .collect::<Result<Vec<_>>>()?
        .join(" ");
    Ok(format!("[Desktop Entry]\nType=Application\nName=Moon Phase Background\nComment={MARKER}{}\nTerminal=false\nExec={line}\n", plan.description()))
}

fn mac_entry(plan: &Plan, command: &[OsString]) -> Result<String> {
    let mut xml = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>Label</key><string>{LABEL}</string>\n<key>Comment</key><string>{MARKER}{}</string>\n<key>ProgramArguments</key><array>\n", util::xml(&plan.description()));
    for arg in command {
        xml += &format!(
            "<string>{}</string>\n",
            util::xml(arg.to_str().ok_or("Schedule paths must be valid UTF-8")?)
        );
    }
    xml += "</array>\n";
    match plan {
        Plan::Daily(h,m) => xml += &format!("<key>StartCalendarInterval</key><dict><key>Hour</key><integer>{h}</integer><key>Minute</key><integer>{m}</integer></dict>\n"),
        Plan::Startup => xml += "<key>RunAtLoad</key><true/>\n",
        Plan::Interval(m) => xml += &format!("<key>RunAtLoad</key><true/>\n<key>StartInterval</key><integer>{}</integer>\n", m*60),
    }
    xml += "</dict></plist>\n";
    Ok(xml)
}

fn util_output(command: &mut Command) -> Result<String> {
    let result = command.output()?;
    if !result.status.success() {
        return Err(format!(
            "{} exited with {}",
            command.get_program().to_string_lossy(),
            result.status
        )
        .into());
    }
    Ok(String::from_utf8(result.stdout)?)
}

fn windows_arg(arg: &str) -> String {
    let mut out = String::from("\"");
    let mut slashes = 0;
    for c in arg.chars() {
        if c == '\\' {
            slashes += 1;
            continue;
        }
        if c == '"' {
            out.push_str(&"\\".repeat(slashes * 2 + 1));
        } else {
            out.push_str(&"\\".repeat(slashes));
        }
        slashes = 0;
        out.push(c);
    }
    out.push_str(&"\\".repeat(slashes * 2));
    out.push('"');
    out
}

fn windows_task(
    action: &str,
    plan: Option<&Plan>,
    command: &[OsString],
    dry_run: bool,
) -> Result<()> {
    println!("Windows Task Scheduler: Moon Phase Background - <your user SID>");
    if let Some(plan) = plan {
        println!("{}", plan.description());
        println!(
            "{}",
            command
                .iter()
                .map(|s| windows_arg(&s.to_string_lossy()))
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
    if dry_run {
        println!("Preview only: would {action} the schedule. Nothing changed.");
        return Ok(());
    }
    let (at, minutes) = match plan {
        Some(Plan::Daily(h, m)) => (format!("{h:02}:{m:02}"), 0),
        Some(Plan::Interval(m)) => (String::new(), *m),
        _ => (String::new(), 0),
    };
    let arguments = command
        .iter()
        .skip(1)
        .map(|s| windows_arg(&s.to_string_lossy()))
        .collect::<Vec<_>>()
        .join(" ");
    util::checked(
        Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", WINDOWS_TASK])
            .env("MB_ACTION", action)
            .env("MB_MARKER", MARKER)
            .env("MB_LEGACY_MARKER", LEGACY_MARKER)
            .env("MB_PLAN", plan.map_or(String::new(), Plan::description))
            .env("MB_AT", at)
            .env("MB_MINUTES", minutes.to_string())
            .env(
                "MB_EXECUTABLE",
                command.first().cloned().unwrap_or_default(),
            )
            .env("MB_ARGS", arguments),
    )?;
    if action != "status" {
        println!(
            "{}",
            if action == "remove" {
                "Schedule removed."
            } else {
                "Schedule saved. Sign out and back in to start it."
            }
        );
    }
    Ok(())
}

// Executable and arguments are passed as environment data, never interpolated into source.
const WINDOWS_TASK: &str = r#"
$ErrorActionPreference = 'Stop'
$user = [Security.Principal.WindowsIdentity]::GetCurrent()
$name = 'Moon Phase Background - ' + $user.User.Value
$svc = New-Object -ComObject 'Schedule.Service'
$svc.Connect()
$folder = $svc.GetFolder('\')
$old = $folder.GetTasks(1) | Where-Object { $_.Name -eq $name }
if ($old) {
    $description = [string]$old.Definition.RegistrationInfo.Description
    if (!$description.StartsWith($env:MB_MARKER) -and !$description.StartsWith($env:MB_LEGACY_MARKER)) {
        throw 'Task name already in use. No changes made.'
    }
}
if ($env:MB_ACTION -eq 'status') {
    if (!$old) { 'Not installed.'; exit }
    $old.Definition.RegistrationInfo.Description
    $old.Definition.Actions.Item(1).Path
    $old.Definition.Actions.Item(1).Arguments
    exit
}
if ($env:MB_ACTION -eq 'remove') {
    if ($old) { $folder.DeleteTask($name, 0) }
    exit
}
$job = $svc.NewTask(0)
$job.RegistrationInfo.Description = $env:MB_MARKER + $env:MB_PLAN
$job.Settings.DisallowStartIfOnBatteries = $false
$job.Settings.StopIfGoingOnBatteries = $false
$job.Settings.WakeToRun = $false
$job.Settings.MultipleInstances = 2
if ($env:MB_AT) {
    $trigger = $job.Triggers.Create(2)
    $trigger.StartBoundary = (Get-Date -Format 'yyyy-MM-dd') + 'T' + $env:MB_AT + ':00'
    $trigger.DaysInterval = 1
} else {
    $trigger = $job.Triggers.Create(9)
    $trigger.UserId = $user.Name
    if ([int]$env:MB_MINUTES) { $trigger.Repetition.Interval = 'PT' + $env:MB_MINUTES + 'M' }
}
$exec = $job.Actions.Create(0)
$exec.Path = $env:MB_EXECUTABLE
$exec.Arguments = $env:MB_ARGS
$mode = if ($old) { 4 } else { 2 }
$null = $folder.RegisterTaskDefinition($name, $job, $mode, $user.Name, $null, 3)
"#;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validate_schedules() {
        assert_eq!(
            Plan::parse("daily", Some("07:15")).unwrap(),
            Plan::Daily(7, 15)
        );
        assert_eq!(Plan::parse("6h", None).unwrap(), Plan::Interval(360));
        for (choice, at) in [
            ("daily", Some("24:00")),
            ("daily", Some("9:00")),
            ("hourly", Some("09:00")),
            ("0h", None),
            ("745h", None),
            ("-1m", None),
        ] {
            assert!(Plan::parse(choice, at).is_err());
        }
    }
    #[test]
    fn platform_entries_keep_paths_as_data() {
        let command = vec![
            "/A & B/moonback".into(),
            "--config".into(),
            "/Moon \"$\" & 100%/moon.toml".into(),
        ];
        let linux = linux_entry(&Plan::Interval(60), &command).unwrap();
        assert!(linux.contains("100%%"));
        assert!(linux.contains("--on-unit-active=60min"));
        assert!(desktop_arg("bad\nExec=other").is_err());
        let mac = mac_entry(&Plan::Daily(9, 30), &command).unwrap();
        assert!(mac.contains("/A &amp; B/moonback"));
        assert!(mac.contains("&quot;$&quot; &amp; 100%"));
        assert!(mac.contains("<integer>30</integer>"));
        assert!(!mac.contains("RunAtLoad"));
        assert_eq!(windows_arg("C:\\Moon Files\\"), "\"C:\\Moon Files\\\\\"");
        assert_eq!(windows_arg("a\"b"), "\"a\\\"b\"");
    }
}

//! All files and desktop/scheduler tools are isolated. No live desktop changes.
#[cfg(unix)]
use std::ffi::OsStr;
use std::{
    env, fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

struct Fixture {
    root: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let root = env::temp_dir().join(format!(
            "moonback-tests-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        Self { root }
    }
    fn command(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_moonback"));
        cmd.current_dir(&self.root)
            .env("HOME", &self.root)
            .env("USERPROFILE", &self.root)
            .env("XDG_CONFIG_HOME", self.root.join("config"))
            .env("XDG_CACHE_HOME", self.root.join("cache"))
            .env("LOCALAPPDATA", self.root.join("cache"))
            .env_remove("MOON_PHASE_BACKGROUND_CACHE_DIR")
            .env_remove("MOON_PHASE_BACKGROUND_RENDERER");
        cmd
    }
    fn run(&self, args: &[&str]) -> Output {
        self.command().args(args).output().unwrap()
    }
    #[cfg(unix)]
    fn tool(&self, name: &str, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = self.root.join("bin").join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}
fn success(output: Output) -> String {
    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn help_version_cache_actions_and_invalid_arguments_need_no_renderer() {
    let tmp = Fixture::new();
    assert!(success(tmp.run(&["--help"])).contains("--config"));
    assert!(success(tmp.run(&["--version"])).contains(env!("CARGO_PKG_VERSION")));
    assert!(
        success(tmp.run(&["--cache-dir", "unused-cache", "--cache-info"]))
            .contains("0 wallpaper(s)")
    );
    success(tmp.run(&["--cache-dir", "unused-cache", "--clear-cache"]));
    assert!(!tmp.root.join("unused-cache").exists());
    for args in [
        vec!["--output", "bad.jpg"],
        vec!["--unknown"],
        vec!["--map-size", "16k"],
        vec!["uninstall"],
        vec!["--config"],
        vec!["--cache-info", "--clear-cache"],
        vec!["--check", "--date", "2026-12-17"],
        vec!["--quiet=true"],
        vec!["--size", "0", "1080"],
        vec!["--size", "1920"],
        vec!["--size", "1920", "9000"],
        vec!["--size", "unknown"],
    ] {
        assert!(!tmp.run(&args).status.success(), "{args:?}");
    }
}

#[test]
fn schedule_preview_requires_no_renderer_and_writes_nothing() {
    let tmp = Fixture::new();
    let out = success(tmp.run(&[
        "schedule",
        "hourly",
        "--dry-run",
        "--",
        "--renderer",
        "./not-installed",
        "--map-size",
        "2k",
        "--config",
        "moon.toml",
    ]));
    assert!(out.contains("Preview only"));
    assert!(out.contains("moon.toml"));
    assert!(out.contains("--map-size") && out.contains("2k"));
    assert_eq!(fs::read_dir(&tmp.root).unwrap().count(), 0);
    for args in [
        vec!["schedule", "daily", "--at", "24:00"],
        vec!["schedule", "hourly", "--at", "09:00"],
        vec!["schedule", "0m"],
        vec!["schedule", "745h"],
        vec![
            "schedule",
            "startup",
            "--dry-run",
            "--",
            "--date",
            "2026-12-17",
        ],
        vec!["schedule", "startup", "--dry-run", "--", "--clear-cache"],
        vec!["schedule", "remove", "--", "--config", "a.toml"],
    ] {
        assert!(!tmp.run(&args).status.success(), "{args:?}");
    }
}

#[cfg(unix)]
mod unix {
    use super::*;
    const PNG: &[u8] = include_bytes!("fixtures/pixel.png");

    impl Fixture {
        fn with_tools() -> Self {
            let tmp = Self::new();
            let payload = PNG.iter().map(|b| format!("\\{b:03o}")).collect::<String>();
            tmp.tool(
                "moon-phase-render",
                &format!(
                    r#"
[ "$1" = scene ] || exit 3
shift
if [ "$1" = --help ]; then printf '%s\n' '--config --date --output --size --map-size'; exit; fi
while [ "$#" -gt 0 ]; do
    case "$1" in
        --output) output=$2; shift 2 ;;
        --config) printf 'config=%s\n' "$2" >> "$TEST_LOG"; [ -f "$2" ] || exit 9; shift 2 ;;
        --size) printf 'size=%sx%s\n' "$2" "$3" >> "$TEST_LOG"; shift 3 ;;
        --map-size) printf 'map-size=%s\n' "$2" >> "$TEST_LOG"; shift 2 ;;
        --sky) printf 'sky=%s\n' "$2" >> "$TEST_LOG"; shift 2 ;;
        --no-highlight|--no-features) printf '%s\n' "$1" >> "$TEST_LOG"; shift ;;
        --date) printf 'date=%s\n' "$2" >> "$TEST_LOG"; shift 2 ;;
        --offline|--quiet) shift ;;
        *) exit 4 ;;
    esac
done
case "$FAIL_RENDER" in
    missing) exit 0 ;;
    bad) printf 'invalid image' > "$output"; exit 0 ;;
    exit) printf 'partial' > "$output"; exit 7 ;;
esac
printf '{payload}' > "$output"
printf '{{}}' > "${{output%.png}}.json"
"#
                ),
            );
            let desktop = r#"
printf 'desktop:%s\n' "$*" >> "$TEST_LOG"
[ "$FAIL_DESKTOP" = yes ] && exit 8
[ "$1" = list-keys ] && printf 'picture-uri-dark\n'
[ "$1" = -c ] && printf '/monitor0/workspace0/last-image\n'
exit 0
"#;
            for name in [
                "gsettings",
                "xfconf-query",
                "plasma-apply-wallpaperimage",
                "feh",
                "osascript",
                "systemd-run",
                "systemctl",
                "launchctl",
            ] {
                tmp.tool(name, desktop);
            }
            tmp.tool("id", "printf '999999\\n'");
            tmp
        }
        fn native_command(&self) -> Command {
            let mut cmd = self.command();
            cmd.env("PATH", self.root.join("bin"))
                .env("XDG_CURRENT_DESKTOP", "X-Cinnamon")
                .env("DISPLAY", ":1")
                .env("XDG_SESSION_TYPE", "x11")
                .env_remove("WAYLAND_DISPLAY")
                .env_remove("SWAYSOCK")
                .env_remove("HYPRLAND_INSTANCE_SIGNATURE")
                .env_remove("DESKTOP_SESSION")
                .env_remove("XDG_SESSION_DESKTOP")
                .env("TEST_LOG", self.root.join("commands.log"))
                .env_remove("FAIL_RENDER")
                .env_remove("FAIL_DESKTOP");
            cmd
        }
        fn cache(&self) -> PathBuf {
            self.root.join("wallpaper cache")
        }
        fn update(&self) -> Command {
            let mut cmd = self.native_command();
            cmd.args([OsStr::new("--cache-dir"), self.cache().as_os_str()]);
            cmd
        }
        fn marker(&self) -> PathBuf {
            self.cache()
                .join(fs::read_to_string(self.cache().join(".current")).unwrap())
        }
    }

    #[test]
    #[ignore = "Set MOONBACK_TEST_RENDERER to a scene-capable native renderer"]
    fn real_native_renderer_exports_applies_caches_and_schedules_in_isolation() {
        let renderer = PathBuf::from(
            env::var_os("MOONBACK_TEST_RENDERER")
                .expect("Set MOONBACK_TEST_RENDERER to the native renderer executable"),
        )
        .canonicalize()
        .unwrap();
        let tmp = Fixture::with_tools();
        let config = tmp.root.join("native design with spaces.toml");
        fs::write(&config, "[scene]\nwidth=320\nheight=180\noffline=true\ndate=\"2000-01-01\"\n[moon]\nmap_size=\"2k\"\nelevation_size=\"auto\"\n").unwrap();
        let wrapped = tmp.root.join("wrapped preview.png");
        let direct = tmp.root.join("direct preview.png");
        let date = "2026-12-30T12:00:00Z";
        let mut command = tmp.native_command();
        command
            .arg("--renderer")
            .arg(&renderer)
            .arg("--config")
            .arg(&config)
            .args(["--size", "config"])
            .env_remove("MOON_PHASE_RENDER_ASSETS_DIR");
        success(command.arg("--check").output().unwrap());
        let mut export = tmp.native_command();
        export
            .arg("--renderer")
            .arg(&renderer)
            .arg("--config")
            .arg(&config)
            .arg("--date")
            .arg(date)
            .arg("--output")
            .arg(&wrapped)
            .arg("--quiet")
            .args(["--size", "config"])
            .env_remove("MOON_PHASE_RENDER_ASSETS_DIR");
        success(export.output().unwrap());
        let mut render_direct = Command::new(&renderer);
        render_direct
            .arg("scene")
            .arg("--config")
            .arg(&config)
            .arg("--date")
            .arg(date)
            .arg("--output")
            .arg(&direct)
            .arg("--quiet")
            .env("HOME", &tmp.root)
            .env("XDG_CONFIG_HOME", tmp.root.join("config"))
            .env_remove("MOON_PHASE_RENDER_ASSETS_DIR");
        success(render_direct.output().unwrap());
        let bytes = fs::read(&wrapped).unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(u32::from_be_bytes(bytes[16..20].try_into().unwrap()), 320);
        assert_eq!(u32::from_be_bytes(bytes[20..24].try_into().unwrap()), 180);
        assert_eq!(bytes, fs::read(&direct).unwrap());
        assert!(!wrapped.with_extension("json").exists());
        for _ in 0..3 {
            success(
                tmp.update()
                    .arg("--renderer")
                    .arg(&renderer)
                    .arg("--config")
                    .arg(&config)
                    .arg("--quiet")
                    .args(["--size", "config"])
                    .env_remove("MOON_PHASE_RENDER_ASSETS_DIR")
                    .output()
                    .unwrap(),
            );
        }
        assert!(tmp.marker().exists());
        assert_eq!(fs::read_dir(tmp.cache()).unwrap().count(), 4);
        assert!(fs::read_to_string(tmp.root.join("commands.log"))
            .unwrap()
            .contains("desktop:"));
        // The real renderer must reject a bad design without replacing an export.
        fs::write(&config, "[scene]\nwidth=1\n").unwrap();
        assert!(!export.output().unwrap().status.success());
        assert_eq!(bytes, fs::read(&wrapped).unwrap());
        fs::write(&config, "[moon]\nmap_size=\"2k\"\n").unwrap();
        success(
            tmp.native_command()
                .args(["schedule", "startup", "--", "--renderer"])
                .arg(&renderer)
                .arg("--config")
                .arg(&config)
                .env_remove("MOON_PHASE_RENDER_ASSETS_DIR")
                .output()
                .unwrap(),
        );
        success(
            tmp.native_command()
                .args(["schedule", "remove"])
                .output()
                .unwrap(),
        );
        assert!(!fs::read_dir(&tmp.root).unwrap().any(|entry| entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".moonback-")));
    }

    #[test]
    fn portable_package_finds_its_renderer_without_path_or_a_checkout() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = Fixture::with_tools();
        let bundle = tmp.root.join("portable app with spaces");
        fs::create_dir(&bundle).unwrap();
        let app = bundle.join("moonback");
        fs::copy(env!("CARGO_BIN_EXE_moonback"), &app).unwrap();
        fs::set_permissions(&app, fs::Permissions::from_mode(0o755)).unwrap();
        let renderer = bundle.join("moon-phase-render-rs");
        fs::copy(tmp.root.join("bin/moon-phase-render"), &renderer).unwrap();
        fs::set_permissions(&renderer, fs::Permissions::from_mode(0o755)).unwrap();
        let unrelated = tmp.root.join("unrelated folder");
        fs::create_dir(&unrelated).unwrap();
        let mut command = Command::new(&app);
        command
            .current_dir(&unrelated)
            .env("PATH", "/does-not-exist")
            .env("HOME", &tmp.root)
            .env("TEST_LOG", tmp.root.join("portable.log"))
            .env_remove("MOON_PHASE_BACKGROUND_RENDERER");
        let ready = success(command.arg("--check").output().unwrap());
        assert!(ready.contains(&renderer.display().to_string()));
        let output = unrelated.join("preview.png");
        let mut export = Command::new(&app);
        export
            .current_dir(&unrelated)
            .env("PATH", "/does-not-exist")
            .env("TEST_LOG", tmp.root.join("portable.log"))
            .env_remove("MOON_PHASE_BACKGROUND_RENDERER")
            .args(["--size", "320", "180", "--quiet", "--output"])
            .arg(&output);
        success(export.output().unwrap());
        assert_eq!(fs::read(output).unwrap(), PNG);
        // An explicit override still takes priority over the included renderer.
        let out = Command::new(&app)
            .args(["--check", "--renderer", "/missing/explicit-renderer"])
            .output()
            .unwrap();
        assert!(!out.status.success());
    }

    #[test]
    fn exports_are_atomic_and_forward_config_and_live_time_from_any_directory() {
        let tmp = Fixture::with_tools();
        let config = tmp.root.join("moon & stars.toml");
        fs::write(&config, "opaque renderer-owned design").unwrap();
        let output = tmp.root.join("exports with spaces/preview.png");
        let mut cmd = tmp.native_command();
        cmd.arg("--config")
            .arg(&config)
            .arg("--output")
            .arg(&output)
            .arg("--offline");
        success(cmd.output().unwrap());
        assert_eq!(fs::read(&output).unwrap(), PNG);
        assert_eq!(fs::read_dir(output.parent().unwrap()).unwrap().count(), 1);
        assert_eq!(
            fs::read_to_string(&config).unwrap(),
            "opaque renderer-owned design"
        );
        let log = fs::read_to_string(tmp.root.join("commands.log")).unwrap();
        assert!(log.contains(&format!("config={}", config.display())));
        let date = log.lines().find(|line| line.starts_with("date=")).unwrap();
        assert_eq!(date.len(), 25);
        assert!(date.ends_with('Z'));
        assert!(!log.contains("desktop:"));
        for failure in ["exit", "bad", "missing"] {
            let out = cmd.env("FAIL_RENDER", failure).output().unwrap();
            assert!(!out.status.success());
            assert_eq!(fs::read(&output).unwrap(), PNG);
            assert_eq!(fs::read_dir(output.parent().unwrap()).unwrap().count(), 1);
        }
    }

    #[test]
    fn cache_is_bounded_and_failed_apply_keeps_active_image_on_retry() {
        let tmp = Fixture::with_tools();
        for _ in 0..5 {
            success(tmp.update().output().unwrap());
        }
        let active = tmp.marker();
        assert_eq!(fs::read(&active).unwrap(), PNG);
        assert_eq!(fs::read_dir(tmp.cache()).unwrap().count(), 4);
        let modified = active.metadata().unwrap().modified().unwrap();
        for _ in 0..2 {
            let out = tmp.update().env("FAIL_DESKTOP", "yes").output().unwrap();
            assert!(!out.status.success());
            assert_eq!(tmp.marker(), active);
            assert_eq!(active.metadata().unwrap().modified().unwrap(), modified);
        }
        fs::write(tmp.cache().join("my-export.png"), PNG).unwrap();
        let out = tmp
            .update()
            .args(["--renderer", "/missing/renderer", "--clear-cache"])
            .output()
            .unwrap();
        success(out);
        assert_eq!(fs::read(&active).unwrap(), PNG);
        assert!(tmp.cache().join("my-export.png").exists());
        assert_eq!(fs::read_dir(tmp.cache()).unwrap().count(), 4);
    }

    #[test]
    fn legacy_cache_is_pinned_before_a_failed_desktop_update() {
        let tmp = Fixture::with_tools();
        fs::create_dir(tmp.cache()).unwrap();
        let active = tmp.cache().join("moon-0.png");
        fs::write(&active, PNG).unwrap();
        let modified = active.metadata().unwrap().modified().unwrap();
        for _ in 0..2 {
            assert!(!tmp
                .update()
                .env("FAIL_DESKTOP", "yes")
                .output()
                .unwrap()
                .status
                .success());
            assert_eq!(tmp.marker(), active);
            assert_eq!(active.metadata().unwrap().modified().unwrap(), modified);
        }
    }

    #[test]
    fn overlapping_process_skips_without_starting_renderer() {
        let tmp = Fixture::with_tools();
        fs::create_dir(tmp.cache()).unwrap();
        let lock = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(tmp.cache().join(".lock"))
            .unwrap();
        lock.try_lock().unwrap();
        assert!(success(tmp.update().output().unwrap()).contains("skipped"));
        assert!(!tmp.root.join("commands.log").exists());
        drop(lock);
        success(tmp.update().output().unwrap());
        assert!(tmp.marker().exists());
    }

    #[test]
    fn check_rejects_old_executables_without_rendering() {
        let tmp = Fixture::with_tools();
        assert!(
            success(tmp.native_command().arg("--check").output().unwrap())
                .contains("Renderer ready")
        );
        assert!(!tmp.root.join("commands.log").exists());
        tmp.tool("old-renderer", "printf '%s\\n' '--output'; exit 0");
        let out = tmp
            .native_command()
            .args(["--check", "--renderer", "old-renderer"])
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("scene CLI"));
    }

    #[test]
    fn schedule_install_saves_absolute_paths_and_remove_leaves_unrelated_jobs() {
        let tmp = Fixture::with_tools();
        fs::write(tmp.root.join("moon.toml"), "opaque design").unwrap();
        success(
            tmp.native_command()
                .args(["schedule", "startup", "--", "--config", "moon.toml"])
                .output()
                .unwrap(),
        );
        let path = if cfg!(target_os = "macos") {
            tmp.root
                .join("Library/LaunchAgents/io.github.desertplant.moonback.plist")
        } else {
            tmp.root
                .join("config/autostart/io.github.desertplant.moonback.desktop")
        };
        let before = fs::read_to_string(&path).unwrap();
        assert!(before.contains(&tmp.root.join("moon.toml").display().to_string()));
        assert!(before.contains(&tmp.root.join("bin/moon-phase-render").display().to_string()));
        let log = tmp.root.join("commands.log");
        assert!(!log.exists()); // Only --help was run; no drawing or desktop commands.
        success(
            tmp.native_command()
                .args(["schedule", "status"])
                .output()
                .unwrap(),
        );
        fs::remove_file(tmp.root.join("moon.toml")).unwrap();
        let out = tmp
            .native_command()
            .args(["schedule", "hourly", "--", "--config", "moon.toml"])
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert_eq!(fs::read_to_string(&path).unwrap(), before);
        success(
            tmp.native_command()
                .args(["schedule", "remove"])
                .output()
                .unwrap(),
        );
        assert!(!path.exists());
        fs::write(&path, "Unrelated user job").unwrap();
        assert!(!tmp
            .native_command()
            .args(["schedule", "remove"])
            .output()
            .unwrap()
            .status
            .success());
        assert_eq!(fs::read_to_string(&path).unwrap(), "Unrelated user job");
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn default_uses_4k_maps_and_redetects_the_primary_display_each_run() {
        let tmp = Fixture::with_tools();
        tmp.tool("xrandr", "printf '%s\\n' 'DP-1 connected 1920x1080+0+0' 'DP-2 connected primary 3840x2160+1920+0'");
        success(tmp.update().output().unwrap());
        let log = tmp.root.join("commands.log");
        let before = fs::read_to_string(&log).unwrap();
        assert!(before.contains("map-size=4k"));
        assert!(before.contains("sky=constellations"));
        assert!(before.contains("--no-highlight"));
        assert!(before.contains("--no-features"));
        assert!(!before.contains("--details"));
        assert!(before.contains("size=3840x2160"));
        tmp.tool(
            "xrandr",
            "printf '%s\\n' 'eDP-1 connected primary 2560x1600+0+0'",
        );
        success(tmp.update().output().unwrap());
        let after = fs::read_to_string(&log).unwrap();
        assert!(after[before.len()..].contains("size=2560x1600"));
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn wayland_uses_physical_pixels_instead_of_xwayland_scaling() {
        let tmp = Fixture::with_tools();
        tmp.tool("gdbus", "printf '%s\\n' \"(uint32 1, [(('eDP-1','V','Panel','S'), [('native',3840,2160,60.0,2.0,[2.0],{'is-current': <true>})], {})], [(0,0,2.0,uint32 0,true,[('eDP-1','V','Panel','S')],{})], {})\"");
        tmp.tool("xrandr", "printf 'wrong query' >> \"$TEST_LOG\"; exit 1");
        success(
            tmp.update()
                .env("WAYLAND_DISPLAY", "wayland-1")
                .env("XDG_SESSION_TYPE", "wayland")
                .output()
                .unwrap(),
        );
        let log = fs::read_to_string(tmp.root.join("commands.log")).unwrap();
        assert!(log.contains("size=3840x2160"));
        assert!(!log.contains("wrong query"));
    }

    #[test]
    fn fixed_size_and_config_size_bypass_detection_and_survive_scheduling() {
        let tmp = Fixture::with_tools();
        tmp.tool(
            "xrandr",
            "printf 'unexpected probe' >> \"$TEST_LOG\"; exit 1",
        );
        success(
            tmp.update()
                .args(["--size", "800", "600"])
                .output()
                .unwrap(),
        );
        let log = tmp.root.join("commands.log");
        let before = fs::read_to_string(&log).unwrap();
        assert!(before.contains("size=800x600"));
        success(tmp.update().args(["--size", "config"]).output().unwrap());
        let after = fs::read_to_string(&log).unwrap();
        assert!(!after[before.len()..]
            .lines()
            .any(|line| line.starts_with("size=")));
        assert!(!after.contains("unexpected probe"));
        let fixed = success(
            tmp.native_command()
                .args([
                    "schedule",
                    "startup",
                    "--dry-run",
                    "--",
                    "--size",
                    "800",
                    "600",
                ])
                .output()
                .unwrap(),
        );
        assert!(fixed.contains("800"));
        assert!(fixed.contains("600"));
        let config = success(
            tmp.native_command()
                .args(["schedule", "startup", "--dry-run", "--", "--size", "config"])
                .output()
                .unwrap(),
        );
        assert!(config.contains("config"));
        let auto = success(
            tmp.native_command()
                .args(["schedule", "startup", "--dry-run"])
                .output()
                .unwrap(),
        );
        assert!(auto.contains("auto"));
        assert!(!fs::read_to_string(log)
            .unwrap()
            .contains("unexpected probe"));
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn missing_display_uses_documented_fallback() {
        let tmp = Fixture::with_tools();
        let out = tmp
            .update()
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env("XDG_SESSION_TYPE", "")
            .output()
            .unwrap();
        assert!(out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("using 1920 x 1080"));
        assert!(fs::read_to_string(tmp.root.join("commands.log"))
            .unwrap()
            .contains("size=1920x1080"));
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn linux_desktop_commands_receive_finished_file_as_data() {
        let tmp = Fixture::with_tools();
        for desktop in ["X-Cinnamon", "GNOME", "MATE", "XFCE", "KDE", "unknown"] {
            success(
                tmp.update()
                    .env("XDG_CURRENT_DESKTOP", desktop)
                    .output()
                    .unwrap(),
            );
        }
        let log = fs::read_to_string(tmp.root.join("commands.log")).unwrap();
        assert!(log.contains("picture-uri-dark"));
        assert!(log.contains("/last-image"));
        assert!(log.contains("--bg-scale"));
        assert!(log.contains("wallpaper%20cache"));
    }

    #[cfg(not(target_os = "macos"))]
    mod linux {
        use super::*;

        impl Fixture {
            fn session(&self, desktop: &str) -> Command {
                let mut cmd = self.update();
                cmd.env("XDG_CURRENT_DESKTOP", desktop)
                    .args(["--size", "320", "180"]);
                cmd
            }

            fn wayland(&self, desktop: &str) -> Command {
                let mut cmd = self.session(desktop);
                // Keep DISPLAY and feh present to model XWayland.
                cmd.env("XDG_SESSION_TYPE", "wayland")
                    .env("WAYLAND_DISPLAY", "wayland-1");
                cmd
            }

            fn log(&self) -> String {
                fs::read_to_string(self.root.join("commands.log")).unwrap()
            }
        }

        #[test]
        fn pcmanfm_variants_receive_a_single_absolute_filename() {
            let tmp = Fixture::with_tools();
            for (desktop, tool) in [("LXDE", "pcmanfm"), ("vendor:LXQt", "pcmanfm-qt")] {
                tmp.tool(
                    tool,
                    r#"
[ "$#" = 2 ] && [ "$1" = --set-wallpaper ] && [ -f "$2" ] || exit 9
printf '%s:%s\n' "${0##*/}" "$2" >> "$TEST_LOG"
"#,
                );
                success(tmp.session(desktop).output().unwrap());
                assert!(tmp
                    .log()
                    .ends_with(&format!("{tool}:{}\n", tmp.marker().display())));
            }
        }

        #[test]
        fn deepin_uses_the_current_workspace_and_an_escaped_uri() {
            let tmp = Fixture::with_tools();
            tmp.tool("gdbus", r#"printf '%s\n' "$*" >> "$TEST_LOG""#);
            success(
                tmp.session("")
                    .env("DESKTOP_SESSION", "Deepin")
                    .output()
                    .unwrap(),
            );
            let log = tmp.log();
            assert!(log.contains("--object-path /org/deepin/dde/Appearance1"));
            assert!(log.contains(
                "--method org.deepin.dde.Appearance1.SetCurrentWorkspaceBackground file:///"
            ));
            assert!(log.ends_with("wallpaper%20cache/moon-0.png\n"));
        }

        #[test]
        fn native_backends_win_on_wayland_and_kde_uses_qdbus6_when_needed() {
            let tmp = Fixture::with_tools();
            tmp.tool("awww", r#"echo 'unexpected awww' >> "$TEST_LOG""#);
            for name in ["ubuntu:GNOME", "Budgie", "Pantheon"] {
                success(tmp.wayland(name).output().unwrap());
            }
            fs::remove_file(tmp.root.join("bin/plasma-apply-wallpaperimage")).unwrap();
            tmp.tool("qdbus6", r#"printf 'qt6:%s\n' "$*" >> "$TEST_LOG""#);
            success(tmp.wayland("KDE").output().unwrap());
            let log = tmp.log();
            assert_eq!(log.matches("picture-uri-dark").count(), 3);
            assert!(log.contains("qt6:org.kde.plasmashell /PlasmaShell"));
            assert!(!log.contains("unexpected"));
        }

        #[test]
        fn check_reports_missing_tools_and_never_renders_or_sets_a_picture() {
            let tmp = Fixture::with_tools();
            let missing = success(tmp.session("LXQt").arg("--check").output().unwrap());
            assert!(missing.contains("Wallpaper backend unavailable: lxqt requires pcmanfm-qt"));
            let supported = success(tmp.session("GNOME").arg("--check").output().unwrap());
            assert!(supported.contains("Wallpaper backend: gsettings"));
            assert!(!tmp.root.join("commands.log").exists());
            assert!(!tmp.cache().exists());
        }

        #[test]
        fn wayland_never_uses_feh_or_starts_a_daemon_and_failures_keep_current() {
            let tmp = Fixture::with_tools();
            success(tmp.session("i3").output().unwrap());
            let active = tmp.marker();
            for name in ["swaybg", "swww-daemon", "awww-daemon", "feh"] {
                tmp.tool(name, r#"echo 'unexpected tool' >> "$TEST_LOG""#);
            }
            for var in ["WAYLAND_DISPLAY", "XDG_SESSION_TYPE"] {
                let result = tmp.wayland("niri").env_remove(var).output().unwrap();
                assert!(!result.status.success());
                assert!(String::from_utf8_lossy(&result.stderr)
                    .contains("No Wayland wallpaper backend"));
                assert_eq!(active, tmp.marker());
            }
            tmp.tool("awww", "exit 1"); // Installed but no running daemon.
            tmp.tool(
                "swww",
                r#"
[ "$1" = query ] && exit 0
[ "$1" = img ] && [ "$#" = 2 ] && [ -f "$2" ] || exit 9
printf 'img:%s\n' "$2" >> "$TEST_LOG"
[ "$FAIL_DESKTOP" != yes ]
"#,
            );
            for _ in 0..3 {
                success(tmp.wayland("niri").output().unwrap());
                assert!(tmp
                    .log()
                    .ends_with(&format!("img:{}\n", tmp.marker().display())));
            }
            let active = tmp.marker();
            let failed = tmp
                .wayland("niri")
                .env("FAIL_DESKTOP", "yes")
                .output()
                .unwrap();
            assert!(!failed.status.success());
            assert_eq!(tmp.marker(), active);
            assert!(!tmp.log().contains("unexpected"));
        }

        #[test]
        fn sway_uses_compositor_ipc_and_rejects_command_separators() {
            let tmp = Fixture::with_tools();
            tmp.tool("swaymsg", r#"printf 'sway:%s\n' "$*" >> "$TEST_LOG""#);
            success(
                tmp.wayland("")
                    .env("SWAYSOCK", "/tmp/test.sock")
                    .output()
                    .unwrap(),
            );
            assert!(tmp.log().contains(&format!(
                r#"sway:output * bg "{}" fill"#,
                tmp.marker().display()
            )));
            let result = tmp
                .wayland("sway")
                .arg("--cache-dir")
                .arg(tmp.root.join("cache\"; exit; #"))
                .output()
                .unwrap();
            assert!(!result.status.success());
            assert_eq!(tmp.log().matches("sway:").count(), 1);
        }

        #[test]
        fn hyprpaper_targets_each_display_and_rejects_ipc_errors() {
            let tmp = Fixture::with_tools();
            tmp.tool(
                "hyprctl",
                r#"
case "$1 $2" in
    "hyprpaper listactive") printf 'DP-1: old.png\nHDMI-A-1: old.png\n' ;;
    "monitors ") printf 'Monitor DP-1 (ID 0):\nMonitor HDMI-A-1 (ID 1):\n' ;;
    "hyprpaper wallpaper")
        [ "$#" = 3 ] || exit 8
        printf 'wallpaper:%s\n' "$3" >> "$TEST_LOG"
        if [ "$FAIL_DESKTOP" = yes ]; then echo "invalid path"; else echo "ok"; fi ;;
    *) exit 9 ;;
esac
"#,
            );
            success(tmp.wayland("Hyprland").output().unwrap());
            let active = tmp.marker();
            for monitor in ["DP-1", "HDMI-A-1"] {
                assert!(tmp
                    .log()
                    .contains(&format!("wallpaper:{monitor},{}\n", active.display())));
            }
            let failed = tmp
                .wayland("Hyprland")
                .env("FAIL_DESKTOP", "yes")
                .output()
                .unwrap();
            assert!(!failed.status.success());
            assert_eq!(active, tmp.marker());
        }

        #[test]
        fn timers_forward_compositor_environment_names_not_login_values() {
            let tmp = Fixture::with_tools();
            let out = success(
                tmp.native_command()
                    .env("SWAYSOCK", "/tmp/old.sock")
                    .env("HYPRLAND_INSTANCE_SIGNATURE", "old-signature")
                    .args(["schedule", "hourly", "--dry-run"])
                    .output()
                    .unwrap(),
            );
            assert!(out.contains("--setenv=SWAYSOCK"));
            assert!(out.contains("--setenv=HYPRLAND_INSTANCE_SIGNATURE"));
            assert!(!out.contains("old.sock") && !out.contains("old-signature"));
        }
    }
}

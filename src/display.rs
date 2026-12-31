//! Read display dimensions without changing the display configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size(pub u32, pub u32);

impl Size {
    pub const FALLBACK: Self = Self(1920, 1080);

    pub fn valid(self) -> bool {
        (160..=8192).contains(&self.0) && (160..=8192).contains(&self.1)
    }

    fn detected(width: u32, height: u32) -> Option<Self> {
        if width < 160 || height < 160 {
            return None;
        }
        // Fit unusually large displays into the renderer's canvas limits.
        let scale = (8192.0 / f64::from(width.max(height))).min(1.0);
        Some(Self(
            (f64::from(width) * scale).round().clamp(160.0, 8192.0) as u32,
            (f64::from(height) * scale).round().clamp(160.0, 8192.0) as u32,
        ))
    }
}

#[cfg(windows)]
pub fn detect() -> Option<Size> {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetProcessDPIAware() -> i32;
        fn GetSystemMetrics(index: i32) -> i32;
    }
    // This CLI creates no windows. DPI awareness prevents scaled logical sizes.
    let (width, height) = unsafe {
        SetProcessDPIAware();
        (GetSystemMetrics(0), GetSystemMetrics(1))
    };
    Size::detected(width.try_into().ok()?, height.try_into().ok()?)
}

#[cfg(target_os = "macos")]
pub fn detect() -> Option<Size> {
    use std::ffi::c_void;
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGMainDisplayID() -> u32;
        fn CGDisplayRotation(display: u32) -> f64;
        fn CGDisplayCopyDisplayMode(display: u32) -> *const c_void;
        fn CGDisplayModeGetPixelWidth(mode: *const c_void) -> usize;
        fn CGDisplayModeGetPixelHeight(mode: *const c_void) -> usize;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(value: *const c_void);
    }
    // Pixel dimensions retain Retina detail instead of using logical points.
    let (width, height) = unsafe {
        let display = CGMainDisplayID();
        let mode = CGDisplayCopyDisplayMode(display);
        if mode.is_null() {
            return None;
        }
        let mut size = (
            CGDisplayModeGetPixelWidth(mode),
            CGDisplayModeGetPixelHeight(mode),
        );
        CFRelease(mode);
        if (CGDisplayRotation(display).round() as i32).rem_euclid(180) == 90 {
            size = (size.1, size.0);
        }
        size
    };
    Size::detected(width.try_into().ok()?, height.try_into().ok()?)
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn detect() -> Option<Size> {
    linux::detect()
}

#[cfg(not(any(windows, target_os = "macos")))]
mod linux {
    use super::Size;
    use crate::util::query;
    use std::env;

    pub fn detect() -> Option<Size> {
        let wayland = env::var_os("WAYLAND_DISPLAY").is_some()
            || env::var("XDG_SESSION_TYPE").is_ok_and(|s| s == "wayland");
        if wayland {
            // XWayland can report scaled logical sizes; query the compositor.
            let kde = env::var("XDG_CURRENT_DESKTOP")
                .unwrap_or_default()
                .to_lowercase()
                .contains("kde");
            if kde {
                if let Some(size) = query("kscreen-doctor", &["-o"]).and_then(|s| kscreen(&s)) {
                    return Some(size);
                }
            }
            if let Some(size) = query(
                "gdbus",
                &[
                    "call",
                    "--session",
                    "--timeout",
                    "1",
                    "--dest",
                    "org.gnome.Mutter.DisplayConfig",
                    "--object-path",
                    "/org/gnome/Mutter/DisplayConfig",
                    "--method",
                    "org.gnome.Mutter.DisplayConfig.GetCurrentState",
                ],
            )
            .and_then(|s| mutter(&s))
            {
                return Some(size);
            }
            if !kde {
                if let Some(size) = query("kscreen-doctor", &["-o"]).and_then(|s| kscreen(&s)) {
                    return Some(size);
                }
            }
            return query("wlr-randr", &[]).and_then(|s| wlroots(&s));
        }
        if env::var_os("DISPLAY").is_some() {
            return query("xrandr", &["--current"]).and_then(|s| xrandr(&s));
        }
        None
    }

    fn dimensions(text: &str) -> Option<Size> {
        let (width, rest) = text.split_once('x')?;
        let end = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        Size::detected(width.parse().ok()?, rest[..end].parse().ok()?)
    }

    fn xrandr(text: &str) -> Option<Size> {
        let mut first = None;
        for line in text.lines() {
            let words: Vec<_> = line.split_whitespace().collect();
            if words.get(1) != Some(&"connected") {
                continue;
            }
            let Some(size) = words.iter().find_map(|word| dimensions(word)) else {
                continue;
            };
            if words.contains(&"primary") {
                return Some(size);
            }
            first = first.or(Some(size));
        }
        first
    }

    // Split a GVariant container, respecting nested values and quoted strings.
    fn split(text: &str, delimiter: char) -> Option<Vec<&str>> {
        let mut values = Vec::new();
        let mut stack = Vec::new();
        let mut quote = None;
        let mut escape = false;
        let mut start = 0;
        for (index, c) in text.char_indices() {
            if let Some(q) = quote {
                if escape {
                    escape = false;
                } else if c == '\\' {
                    escape = true;
                } else if c == q {
                    quote = None;
                }
                continue;
            }
            match c {
                '\'' | '"' => quote = Some(c),
                '(' => stack.push(')'),
                '[' => stack.push(']'),
                '{' => stack.push('}'),
                '<' => stack.push('>'),
                ')' | ']' | '}' | '>' => {
                    if stack.pop() != Some(c) {
                        return None;
                    }
                }
                _ if c == delimiter && stack.is_empty() => {
                    values.push(text[start..index].trim());
                    start = index + c.len_utf8();
                }
                _ => {}
            }
        }
        if quote.is_some() || !stack.is_empty() {
            return None;
        }
        if !text[start..].trim().is_empty() {
            values.push(text[start..].trim());
        }
        Some(values)
    }

    fn container(text: &str, open: char, close: char) -> Option<Vec<&str>> {
        let text = text.trim();
        // Empty GVariant collections carry an explicit type, e.g. @a{sv} {}.
        let text = if text.starts_with('@') {
            text.split_once(char::is_whitespace)?.1.trim_start()
        } else {
            text
        };
        split(text.strip_prefix(open)?.strip_suffix(close)?, ',')
    }

    fn number(text: &str) -> Option<u32> {
        text.split_whitespace().last()?.parse().ok()
    }

    fn mutter(text: &str) -> Option<Size> {
        let root = container(text, '(', ')')?;
        let logical: Vec<_> = container(root.get(2)?, '[', ']')?
            .into_iter()
            .filter_map(|s| container(s, '(', ')'))
            .collect();
        let primary = logical
            .iter()
            .find(|fields| fields.get(4) == Some(&"true"))
            .or(logical.first())?;
        let specs = container(primary.get(5)?, '[', ']')?;
        let spec = container(specs.first()?, '(', ')')?;
        let connector = spec.first()?;
        let rotated = number(primary.get(3)?)? % 2 == 1;
        for monitor in container(root.get(1)?, '[', ']')? {
            let fields = container(monitor, '(', ')')?;
            let spec = container(fields.first()?, '(', ')')?;
            if spec.first()? != connector {
                continue;
            }
            for mode in container(fields.get(1)?, '[', ']')? {
                let mode = container(mode, '(', ')')?;
                let properties = container(mode.get(6)?, '{', '}')?;
                let current = properties.iter().any(|entry| {
                    let Some(pair) = split(entry, ':') else {
                        return false;
                    };
                    matches!(
                        pair.first(),
                        Some(&"'is-current'") | Some(&"\"is-current\"")
                    ) && pair.get(1) == Some(&"<true>")
                });
                if current {
                    let (width, height) = (number(mode.get(1)?)?, number(mode.get(2)?)?);
                    return if rotated {
                        Size::detected(height, width)
                    } else {
                        Size::detected(width, height)
                    };
                }
            }
        }
        None
    }

    fn kscreen(text: &str) -> Option<Size> {
        let mut plain = String::new();
        let mut escape = false;
        for c in text.chars() {
            if c == '\u{1b}' {
                escape = true;
            } else if escape {
                if c.is_ascii_alphabetic() {
                    escape = false;
                }
            } else {
                plain.push(c);
            }
        }
        let mut selected = None;
        for block in plain.split("Output:").skip(1) {
            let header: Vec<_> = block.lines().next()?.split_whitespace().collect();
            if !header.contains(&"enabled") || !header.contains(&"connected") {
                continue;
            }
            let priority = if header.contains(&"primary") {
                0
            } else {
                header
                    .windows(2)
                    .find(|pair| pair[0] == "priority")
                    .and_then(|pair| pair[1].parse::<u32>().ok())
                    .filter(|priority| *priority > 0)
                    .unwrap_or(u32::MAX)
            };
            let modes = block
                .lines()
                .find(|line| line.trim_start().starts_with("Modes:"))?;
            let mut size = modes
                .split_whitespace()
                .filter(|mode| mode.contains('*'))
                .find_map(|mode| dimensions(mode.split_once(':')?.1))?;
            if let Some(geometry) = block
                .lines()
                .find(|line| line.trim_start().starts_with("Geometry:"))
                .and_then(|line| line.split_whitespace().find_map(dimensions))
            {
                if (size.0 > size.1) != (geometry.0 > geometry.1) {
                    size = Size(size.1, size.0);
                }
            }
            if selected.is_none_or(|(p, _)| priority < p) {
                selected = Some((priority, size));
            }
        }
        selected.map(|(_, size)| size)
    }

    fn wlroots(text: &str) -> Option<Size> {
        let mut blocks: Vec<String> = Vec::new();
        for line in text.lines() {
            if !line.is_empty() && !line.starts_with(char::is_whitespace) {
                blocks.push(String::new());
            }
            if let Some(block) = blocks.last_mut() {
                block.push_str(line);
                block.push('\n');
            }
        }
        for block in blocks {
            if block.lines().any(|line| line.trim() == "Enabled: no") {
                continue;
            }
            let Some(mut size) = block
                .lines()
                .find(|line| line.contains("(current"))
                .and_then(|line| dimensions(line.split_whitespace().next()?))
            else {
                continue;
            };
            if block.lines().any(|line| {
                matches!(
                    line.trim(),
                    "Transform: 90"
                        | "Transform: 270"
                        | "Transform: flipped-90"
                        | "Transform: flipped-270"
                )
            }) {
                size = Size(size.1, size.0);
            }
            return Some(size);
        }
        None
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn x11_uses_primary_active_monitor_and_its_orientation() {
            let text = "Screen 0: current 6400 x 2160\nDP-1 connected 3840x2160+0+0\nDP-2 connected primary 1440x2560+3840-400\nHDMI-1 disconnected\n";
            assert_eq!(xrandr(text), Some(Size(1440, 2560)));
            assert_eq!(
                xrandr("eDP-1 connected 2560x1600+0+0"),
                Some(Size(2560, 1600))
            );
            assert_eq!(
                xrandr("HDMI-1 connected (normal left inverted right)"),
                None
            );
        }
        #[test]
        fn gnome_uses_physical_pixels_primary_connector_and_rotation() {
            let text = "(uint32 1, [(('DP-1', 'V', 'Product, one', 'A'), [('m1', 1920, 1080, 60.0, 1.0, [1.0], {'is-current': <true>})], {}), (('eDP-1', 'V', 'Retina', 'B'), [('old', 1920, 1200, 60.0, 1.0, [1.0], @a{sv} {}), ('m2', 3840, 2400, 60.0, 2.0, [1.0, 2.0], {'is-current': <true>})], {})], [(0, 0, 1.0, uint32 0, false, [('DP-1','V','Product, one','A')], {}), (1920, 0, 2.0, uint32 1, true, [('eDP-1','V','Retina','B')], {})], {})";
            assert_eq!(mutter(text), Some(Size(2400, 3840)));
            assert_eq!(mutter("(uint32 1, [], [], {})"), None);
            assert_eq!(mutter("malformed"), None);
        }
        #[test]
        fn kde_selects_current_mode_priority_and_rotated_pixels() {
            let text = "Output: 1 DP-1 enabled connected priority 2\n Modes: 1:1920x1080@60*!\n Geometry: 0,0 1920x1080\nOutput: 2 eDP-1 enabled connected priority 1\n Modes: 1:1920x1080@60 2:3840x2160@60*!\n Geometry: 1920,0 1080x1920\n";
            assert_eq!(kscreen(text), Some(Size(2160, 3840)));
            assert_eq!(
                kscreen("Output: 1 DP-1 disabled disconnected\n Modes: 1:3840x2160@60*!"),
                None
            );
        }
        #[test]
        fn wlroots_uses_active_mode_not_preferred_and_respects_transform() {
            let text = "DP-1 \"Monitor\"\n  Enabled: no\n  Modes:\n    3840x2160 px, 60 Hz (current)\neDP-1 \"Panel\"\n  Enabled: yes\n  Modes:\n    3840x2400 px, 60 Hz (preferred)\n    2560x1600 px, 60 Hz (current)\n  Transform: 90\n  Scale: 2.000\n";
            assert_eq!(wlroots(text), Some(Size(1600, 2560)));
            assert_eq!(
                wlroots("eDP-1\n  Modes:\n    3840x2400 px (preferred)"),
                None
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn huge_displays_fit_renderer_limits_without_losing_normal_aspect_ratio() {
        assert_eq!(Size::detected(10240, 1440), Some(Size(8192, 1152)));
        assert_eq!(Size::detected(3840, 2160), Some(Size(3840, 2160)));
        assert_eq!(Size::detected(0, 1080), None);
        assert!(!Size(100, 100).valid());
    }
}

//! What this build of ShareX Canary is made of, for the About view and bug reports. The crate list and the compiler are
//! written at build time (`build.rs`); library versions are asked of the libraries, without loading any.

mod generated {
    include!(concat!(env!("OUT_DIR"), "/components.rs"));
}

pub use generated::{COMPONENTS, NSH_COMMIT, NSH_VERSION, RUSTC_VERSION};

/// The page of the NSH commit this build uses.
pub fn nsh_commit_url() -> String {
    format!("https://github.com/ShareX/nsh/commit/{NSH_COMMIT}")
}

pub fn nsh_short_commit() -> &'static str {
    NSH_COMMIT.get(..8).unwrap_or(NSH_COMMIT)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    ShareX,
    Nsh,
    ThirdParty,
}

pub fn group_of(name: &str) -> Group {
    if name.starts_with("sharex") {
        Group::ShareX
    } else if name.starts_with("nsh-") {
        Group::Nsh
    } else {
        Group::ThirdParty
    }
}

/// The components of `group` whose name or version contains `filter`, ignoring case.
pub fn matching(group: Group, filter: &str) -> impl Iterator<Item = (&'static str, &'static str)> {
    let filter = filter.trim().to_lowercase();
    COMPONENTS.iter().copied().filter(move |(name, version)| {
        group_of(name) == group
            && (filter.is_empty() || name.contains(&filter) || version.contains(&filter))
    })
}

/// A library that may be loaded while ShareX runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Library {
    Loaded(String),
    /// Not loaded, and whether it is there has not been looked up yet.
    Checking,
    NotLoaded,
    NotFound,
}

impl Library {
    fn loaded(version: Option<String>) -> Self {
        version.map_or(Self::Checking, Self::Loaded)
    }

    /// Settles `Checking`. `available` may look at files, which can wait on a slow disk.
    fn checked(self, available: impl FnOnce() -> bool) -> Self {
        match self {
            Self::Checking if available() => Self::NotLoaded,
            Self::Checking => Self::NotFound,
            known => known,
        }
    }

    fn report(&self) -> &str {
        match self {
            Self::Loaded(version) => version,
            Self::Checking => "not checked yet",
            Self::NotLoaded => "not loaded",
            Self::NotFound => "not found",
        }
    }
}

/// The versions and facts that are only known while running.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Runtime {
    /// GTK, the UI toolkit NSH draws with on Linux.
    pub gtk: Option<String>,
    pub ffmpeg: Library,
    pub onnx: Library,
    pub sqlite: &'static str,
    pub os: String,
    pub display: &'static str,
}

impl Runtime {
    /// What is known without touching the disk for optional libraries. Call on the UI thread: it asks GTK.
    pub fn read() -> Self {
        Self {
            gtk: gtk_version(),
            ffmpeg: Library::loaded(sharex_ffmpeg::loaded_version()),
            onnx: Library::loaded(sharex_onnx::loaded_version()),
            sqlite: sharex_history::sqlite_version(),
            os: os_name(),
            display: display_backend(),
        }
    }

    /// Looks for the libraries that are not loaded. Run off the UI thread.
    pub fn check_libraries(mut self) -> Self {
        self.ffmpeg = self.ffmpeg.checked(sharex_ffmpeg::may_be_available);
        self.onnx = self.onnx.checked(sharex_onnx::library_present);
        self
    }
}

/// Plain English text for an issue report. It holds versions and system facts only: no names, no paths.
pub fn report(title: &str, runtime: &Runtime) -> String {
    let mut lines = vec![
        title.to_owned(),
        format!("NSH {NSH_VERSION} (ShareX fork, {})", nsh_short_commit()),
    ];
    if let Some(gtk) = &runtime.gtk {
        lines.push(format!("GTK {gtk}"));
    }
    lines.extend([
        format!("FFmpeg: {}", runtime.ffmpeg.report()),
        format!("ONNX Runtime: {}", runtime.onnx.report()),
        format!("SQLite {}", runtime.sqlite),
        format!("Rust {RUSTC_VERSION}"),
        format!("OS: {}", runtime.os),
        format!("Display: {}", runtime.display),
    ]);
    lines.join("\n")
}

#[cfg(target_os = "linux")]
fn gtk_version() -> Option<String> {
    // SAFETY: these return constants of the loaded GTK, from any thread and before GTK is initialised.
    let (major, minor, micro) = unsafe {
        (
            gtk4_sys::gtk_get_major_version(),
            gtk4_sys::gtk_get_minor_version(),
            gtk4_sys::gtk_get_micro_version(),
        )
    };
    Some(format!("{major}.{minor}.{micro}"))
}

#[cfg(not(target_os = "linux"))]
fn gtk_version() -> Option<String> {
    None
}

/// As GTK chooses it: `GDK_BACKEND` when it names one, else Wayland when there is a Wayland display, else X11.
#[cfg(target_os = "linux")]
fn display_backend() -> &'static str {
    linux_backend(
        std::env::var("GDK_BACKEND").ok().as_deref(),
        std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty()),
        std::env::var_os("DISPLAY").is_some_and(|v| !v.is_empty()),
    )
}

#[cfg(any(target_os = "linux", test))]
fn linux_backend(gdk_backend: Option<&str>, wayland: bool, x11: bool) -> &'static str {
    for backend in gdk_backend.unwrap_or_default().split(',') {
        match backend.trim() {
            "wayland" if wayland => return "Wayland",
            "x11" if x11 => return "X11",
            _ => {}
        }
    }
    match (wayland, x11) {
        (true, _) => "Wayland",
        (false, true) => "X11",
        (false, false) => "unknown",
    }
}

#[cfg(windows)]
fn display_backend() -> &'static str {
    "Win32"
}

#[cfg(target_os = "macos")]
fn display_backend() -> &'static str {
    "macOS"
}

#[cfg(target_os = "linux")]
fn os_name() -> String {
    let release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let name = release
        .lines()
        .find_map(|line| line.strip_prefix("PRETTY_NAME="))
        .map_or("Linux", |v| v.trim_matches(['"', '\'']));
    // Only the kernel's version number: the rest of the release is whatever its builder chose.
    let kernel: String = std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .unwrap_or_default()
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let arch = std::env::consts::ARCH;
    if kernel.is_empty() {
        format!("{name}, {arch}")
    } else {
        format!("{name}, kernel {kernel}, {arch}")
    }
}

#[cfg(target_os = "macos")]
fn os_name() -> String {
    let plist = std::fs::read_to_string("/System/Library/CoreServices/SystemVersion.plist")
        .unwrap_or_default();
    let version = plist
        .split_once("<key>ProductVersion</key>")
        .and_then(|(_, rest)| rest.split_once("<string>"))
        .and_then(|(_, rest)| rest.split_once("</string>"))
        .map_or("", |(version, _)| version);
    format!("macOS {version}, {}", std::env::consts::ARCH)
}

#[cfg(windows)]
fn os_name() -> String {
    #[repr(C)]
    struct VersionInfo {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
        service_pack: [u16; 128],
    }
    // `GetVersionExW` answers for the manifest, `RtlGetVersion` for the system.
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(info: *mut VersionInfo) -> i32;
    }
    let mut info = VersionInfo {
        size: size_of::<VersionInfo>() as u32,
        major: 0,
        minor: 0,
        build: 0,
        platform: 0,
        service_pack: [0; 128],
    };
    // SAFETY: `info` is an `OSVERSIONINFOW` with its size set.
    let status = unsafe { RtlGetVersion(&mut info) };
    let arch = std::env::consts::ARCH;
    if status != 0 {
        return format!("Windows, {arch}");
    }
    format!(
        "Windows {}.{}.{}, {arch}",
        info.major, info.minor, info.build
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The `version` and `source` of the package `name` in Cargo.lock.
    fn locked(name: &str) -> (String, String) {
        let lock =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.lock"))
                .unwrap();
        let block = lock
            .split("[[package]]")
            .find(|b| b.contains(&format!("\nname = \"{name}\"\n")))
            .unwrap();
        let field = |key: &str| {
            let line = block
                .lines()
                .find_map(|l| l.strip_prefix(&format!("{key} = \"")))
                .unwrap_or_default();
            line.trim_end_matches('"').to_owned()
        };
        (field("version"), field("source"))
    }

    #[test]
    fn nsh_version_and_commit_are_those_of_cargo_lock() {
        let (version, source) = locked("nsh-core");
        assert_eq!(NSH_VERSION, version);
        assert!(
            source.ends_with(&format!("#{NSH_COMMIT}")),
            "{source} {NSH_COMMIT}"
        );
        assert_eq!(NSH_COMMIT.len(), 40);
        assert!(nsh_commit_url().ends_with(NSH_COMMIT));
    }

    #[test]
    fn only_what_this_build_is_made_of_is_listed() {
        let has = |wanted: &str| COMPONENTS.iter().any(|(name, _)| *name == wanted);
        assert!(
            has("sharex")
                && has("sharex-nsh-app")
                && has("nsh-core")
                && has("rusqlite")
                && has("serde")
        );
        // Development, build and procedural macro dependencies.
        for name in [
            "nsh-testing",
            "sharex-test-support",
            "winresource",
            "serde_derive",
            "syn",
        ] {
            assert!(!has(name), "{name}");
        }
        // Other targets'.
        for (name, os) in [
            ("nsh-platform-linux", "linux"),
            ("nsh-platform-windows", "windows"),
            ("nsh-platform-macos", "macos"),
        ] {
            assert_eq!(has(name), std::env::consts::OS == os, "{name}");
        }
        assert!(
            COMPONENTS.iter().all(
                |(name, version)| !name.contains(['/', '\\']) && !version.contains(['/', '\\'])
            )
        );
    }

    #[test]
    fn components_are_grouped_and_filtered() {
        assert!(matching(Group::Nsh, "").any(|(name, _)| name == "nsh-core"));
        assert!(matching(Group::Nsh, "").all(|(name, _)| name.starts_with("nsh-")));
        assert!(matching(Group::ShareX, " CAPTURE ").any(|(name, _)| name == "sharex-capture"));
        assert_eq!(matching(Group::ThirdParty, "no such component").count(), 0);
        let grouped: usize = [Group::ShareX, Group::Nsh, Group::ThirdParty]
            .map(|g| matching(g, "").count())
            .iter()
            .sum();
        assert_eq!(grouped, COMPONENTS.len());
    }

    #[test]
    fn the_report_holds_no_personal_data() {
        let runtime = Runtime::read();
        let text = report("ShareX Canary 0.0.0", &runtime);
        assert!(text.contains(&format!(
            "NSH {NSH_VERSION} (ShareX fork, {})",
            nsh_short_commit()
        )));
        assert!(text.contains("FFmpeg: ") && text.contains("Display: "));
        let mut personal: Vec<String> = [
            "HOME",
            "USERPROFILE",
            "USER",
            "USERNAME",
            "LOGNAME",
            "HOSTNAME",
            "COMPUTERNAME",
        ]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .collect();
        personal.push(
            std::fs::read_to_string("/etc/hostname")
                .unwrap_or_default()
                .trim()
                .to_owned(),
        );
        // Short names and CI's `root` or `runner` can be part of ordinary words.
        for value in personal
            .iter()
            .filter(|v| v.len() > 3 && !["root", "runner"].contains(&v.as_str()))
        {
            assert!(!text.contains(value.as_str()), "the report holds {value}");
        }
        assert!(
            !text.contains('\\') && !text.contains("/home") && !text.contains("/Users"),
            "{text}"
        );
    }

    #[test]
    fn a_library_is_loaded_not_loaded_or_not_found() {
        let loaded = Library::loaded(Some("1.2".into()));
        assert_eq!(loaded.checked(|| false), Library::Loaded("1.2".into()));
        assert_eq!(Library::loaded(None), Library::Checking);
        assert_eq!(Library::loaded(None).checked(|| true), Library::NotLoaded);
        assert_eq!(Library::loaded(None).checked(|| false), Library::NotFound);
    }

    #[test]
    fn the_linux_display_backend_follows_gtk() {
        assert_eq!(linux_backend(None, true, true), "Wayland");
        assert_eq!(linux_backend(Some("x11"), true, true), "X11");
        assert_eq!(linux_backend(Some("wayland,x11"), false, true), "X11");
        assert_eq!(linux_backend(None, false, false), "unknown");
    }
}

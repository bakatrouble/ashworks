//! JVM system-property token fallback (`ConfigurationBuffer.getToken`).
//!
//! Values are real process/JVM properties, not presence markers: they are
//! substituted into paths and config values, so `${user.dir}/src` must
//! expand to the actual working directory. `-Dname=value` definitions
//! from the JVM-options environment win, matching JVM property install
//! order (`ConfigurationBuffer.java:274-289`).

/// JVM system property value for the `System.getProperty` token fallback
/// (`ConfigurationBuffer.getToken`, `ConfigurationBuffer.java:274-289`).
///
/// The value is substantive: it is substituted into paths and config
/// values (`${user.dir}/src`, `${java.home}/lib`, …), so an empty
/// stand-in is not a valid model. `-Dname=value` definitions from the
/// JVM-options environment (`JAVA_TOOL_OPTIONS`, `JDK_JAVA_OPTIONS`,
/// `_JAVA_OPTIONS`) win over the derived defaults, matching how the
/// reference JVM sees them. Unknown names return `None`, which makes
/// the strict walker report the reference `UNKNOWN_TOKEN` error.
#[must_use]
pub fn system_property(token: &str) -> Option<String> {
    system_property_with(token, |name| std::env::var(name).ok())
}

/// Injectable form of [`system_property`] for behavior tests (no global
/// env mutation, which would race parallel tests).
fn system_property_with(token: &str, getenv: impl Fn(&str) -> Option<String>) -> Option<String> {
    // The launcher passes JVM options through the environment; the JVM
    // installs each `-Dname=value` as a system property.
    for var in ["JAVA_TOOL_OPTIONS", "JDK_JAVA_OPTIONS", "_JAVA_OPTIONS"] {
        if let Some(options) = getenv(var)
            && let Some(value) = d_property(&options, token)
        {
            return Some(value);
        }
    }
    match token {
        "user.dir" => std::env::current_dir()
            .ok()
            .map(|path| path.to_string_lossy().into_owned()),
        "user.home" => getenv("HOME"),
        "user.name" => getenv("USER").or_else(|| getenv("LOGNAME")),
        "java.home" => java_home(&getenv),
        "java.version" => java_version(&getenv),
        "os.name" => Some(os_name()),
        "os.arch" => Some(os_arch()),
        "os.version" => os_version(),
        "java.io.tmpdir" => getenv("TMPDIR").or_else(|| Some("/tmp".to_string())),
        "file.separator" => Some(std::path::MAIN_SEPARATOR.to_string()),
        "path.separator" => Some(std::path::MAIN_SEPARATOR.to_string()),
        "line.separator" => Some(String::from(if cfg!(windows) { "\r\n" } else { "\n" })),
        _ => None,
    }
}

/// Last `-Dtoken=value` in a JVM options string wins, like JVM property
/// installation order.
fn d_property(options: &str, token: &str) -> Option<String> {
    let prefix = format!("-D{token}=");
    options
        .split_whitespace()
        .filter_map(|arg| arg.strip_prefix(&prefix))
        .last()
        .map(str::to_string)
}

/// `java.home` is the JRE under `JAVA_HOME` on a JDK install, or the
/// resolved parent of a `java` executable found on `PATH`.
fn java_home(getenv: &impl Fn(&str) -> Option<String>) -> Option<String> {
    if let Some(home) = getenv("JAVA_HOME") {
        let jre = std::path::Path::new(&home).join("jre");
        if jre.is_dir() {
            return Some(jre.to_string_lossy().into_owned());
        }
        return Some(home);
    }
    let path = getenv("PATH")?;
    for dir in std::env::split_paths(&path) {
        let java = dir.join("java");
        if !java.is_file() {
            continue;
        }
        let canonical = std::fs::canonicalize(&java).ok()?;
        let mut home = canonical.parent()?;
        if home.file_name().is_some_and(|name| name == "bin") {
            let jre = home.join("jre");
            if jre.is_dir() {
                return Some(jre.to_string_lossy().into_owned());
            }
            home = home.parent()?;
        }
        return Some(home.to_string_lossy().into_owned());
    }
    None
}

/// `java.version` from the JDK `release` manifest (no JVM spawn).
fn java_version(getenv: &impl Fn(&str) -> Option<String>) -> Option<String> {
    let home = java_home(getenv)?;
    for dir in [
        std::path::Path::new(&home),
        std::path::Path::new(&home).parent()?,
    ] {
        let text = std::fs::read_to_string(dir.join("release")).ok()?;
        for line in text.lines() {
            if let Some(value) = line.strip_prefix("JAVA_VERSION=") {
                return Some(value.trim_matches('"').to_string());
            }
        }
    }
    None
}

fn os_name() -> String {
    match std::env::consts::OS {
        "linux" => "Linux".to_string(),
        "macos" => "Mac OS X".to_string(),
        "windows" => "Windows".to_string(),
        other => {
            let mut chars = other.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().collect::<String>() + chars.as_str()
            })
        }
    }
}

fn os_arch() -> String {
    match std::env::consts::ARCH {
        "x86_64" => "amd64".to_string(),
        other => other.to_string(),
    }
}

fn os_version() -> Option<String> {
    std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .ok()
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn d_property_uses_exact_name_and_last_definition_wins() {
        let opts = "-Xmx384m -Duser.home=/wrong -Duser.home=/right -Dhomeish=/nope";
        assert_eq!(d_property(opts, "user.home").as_deref(), Some("/right"));
        assert_eq!(d_property(opts, "home"), None);
    }

    #[test]
    fn jvm_options_override_derived_properties() {
        let options = "-Duser.home=/injected/home -Duser.dir=/injected/dir";
        let env = |name: &str| match name {
            "JAVA_TOOL_OPTIONS" => Some(options.to_string()),
            "HOME" => Some("/derived/home".to_string()),
            _ => None,
        };
        assert_eq!(
            system_property_with("user.home", env).as_deref(),
            Some("/injected/home")
        );
        assert_eq!(
            system_property_with("user.dir", env).as_deref(),
            Some("/injected/dir")
        );
        // With no `-D` override it is the real process working
        // directory, never an empty presence marker.
        let none = |_: &str| None::<String>;
        let dir = system_property_with("user.dir", none).expect("user.dir");
        assert_eq!(dir, std::env::current_dir().unwrap().to_string_lossy());
    }

    #[test]
    fn derived_values_are_substantive_not_presence_markers() {
        let env = |name: &str| match name {
            "HOME" => Some("/home/tester".to_string()),
            "USER" => Some("tester".to_string()),
            "JAVA_HOME" => Some("/opt/jdk".to_string()),
            "PATH" => None,
            _ => None,
        };
        for name in ["user.home", "user.name", "java.home", "os.name", "os.arch"] {
            let value =
                system_property_with(name, env).unwrap_or_else(|| panic!("{name} must resolve"));
            assert!(!value.is_empty(), "{name} must not be an empty marker");
        }
        assert_eq!(
            system_property_with("user.home", env).as_deref(),
            Some("/home/tester")
        );
        assert_eq!(
            system_property_with("user.name", env).as_deref(),
            Some("tester")
        );
    }
}

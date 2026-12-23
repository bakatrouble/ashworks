//! Version-flag validation split from `validate.rs` (layout cap).

use super::arg_defs::mxmlc_arg_defs::MxmlcArgs;
use super::{validate::CliError, validate_stage::find_tag_values};

/// `-compiler.mxml.compatibility-version`, `-compiler.minimum-supported-`
/// `version`, `-compiler.mxml.minimum-supported-version` (CLI) and
/// `<minimum-supported-version>` (config files): `BadVersion` when the
/// dotted form is unknown or malformed.
pub(super) fn check_versions(args: &MxmlcArgs, config_texts: &[String]) -> Option<CliError> {
    let bad = |value: &str| CliError {
        source: String::new(),
        body: format!("Invalid version specified, '{value}'"),
    };
    if let Some(v) = &args.compiler.compiler_mxml_compatibility_version
        && !is_compat_version(v)
    {
        return Some(bad(v));
    }
    if let Some(v) = &args.dotted.compiler_minimum_supported_version
        && !is_minimum_version(v)
    {
        return Some(bad(v));
    }
    if let Some(v) = &args.dotted.compiler_mxml_minimum_supported_version
        && !is_minimum_version(v)
    {
        return Some(bad(v));
    }
    for text in config_texts {
        for value in find_tag_values(text, "minimum-supported-version") {
            if !is_minimum_version(&value) {
                return Some(bad(&value));
            }
        }
    }
    // `target-player` (CLI and `<target-player>` file values):
    // `Configuration.cfgTargetPlayer` (`Configuration.java:1760-1817`) —
    // dotted integers via `Integer.parseInt`, major >= 9; anything else
    // (incl. a `v` prefix) is `BadVersion`. Java `String.split` drops
    // trailing empty parts, so `11.` parses as major-only.
    if let Some(v) = &args.target_player.target_player
        && !is_target_player(v)
    {
        return Some(bad(v));
    }
    for text in config_texts {
        for value in find_tag_values(text, "target-player") {
            if !is_target_player(&value) {
                return Some(bad(&value));
            }
        }
    }
    None
}

/// `Configuration.cfgTargetPlayer` shape: dotted `Integer.parseInt`
/// parts (Java split drops trailing empties), major >= 9, rest >= 0.
fn is_target_player(value: &str) -> bool {
    let mut parts: Vec<&str> = value.split('.').collect();
    while parts.last() == Some(&"") {
        parts.pop();
    }
    if parts.is_empty() {
        return false;
    }
    for (i, part) in parts.iter().enumerate() {
        let Ok(num) = part.parse::<i32>() else {
            return false;
        };
        if i == 0 {
            if num < 9 {
                return false;
            }
        } else if num < 0 {
            return false;
        }
    }
    true
}

/// Dotted `N.N.N` with major in `[earliest, latest]`, minors non-negative.
fn check_version(value: &str, earliest_major: i32, latest_major: i32) -> bool {
    let parts: Vec<&str> = value.split('.').collect();
    if parts.is_empty() {
        return false;
    }
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() {
            return false;
        }
        let Ok(num) = part.parse::<i32>() else {
            return false;
        };
        if i == 0 {
            if num < earliest_major || num > latest_major {
                return false;
            }
        } else if num < 0 {
            return false;
        }
    }
    true
}

fn is_compat_version(value: &str) -> bool {
    check_version(value, 3, 4)
}

fn is_minimum_version(value: &str) -> bool {
    check_version(value, 2, 4)
}

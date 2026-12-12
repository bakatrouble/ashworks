//! `{locale}` library-path validation at config commit.
//!
//! The reference resolves config `<library-path>` entries containing
//! `{locale}` per locale during configuration commit: a missing
//! directory fails with
//! `{config}({line}): Error: unable to open 'locale/<loc>'` anchored at
//! the config file's `</library-path>` line (with the line as excerpt),
//! before any missing-target check (`x13-locale-bare` shape).

use std::path::Path;

/// Report the locale library-path error (with `StartMessage`, no help
/// suffix) when one applies; `true` when the compile must stop.
pub(crate) fn report_locale_error(
    config: &flex_config::FlexConfig,
    config_texts: &[String],
    loaded: &[String],
    flexlib: &str,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> bool {
    let Some(block) = locale_library_path_error(config, config_texts, loaded, flexlib) else {
        return false;
    };
    let _ = write!(stdout, "{}", super::help::start_message());
    let _ = write!(stderr, "{block}");
    true
}

/// First unopenable `{locale}` library-path expansion, rendered as the
/// reference stderr block; `None` when every expansion exists (or the
/// effective library-path carries no `{locale}` entries).
#[must_use]
pub(crate) fn locale_library_path_error(
    config: &flex_config::FlexConfig,
    config_texts: &[String],
    loaded: &[String],
    flexlib: &str,
) -> Option<String> {
    let locales = &config.compiler.locale.value;
    for entry in &config.compiler.library_path.value {
        if !entry.contains("{locale}") {
            continue;
        }
        for expanded in flex_compiler_core::expand_path_element(entry, flexlib, locales) {
            let anchored = Path::new(flexlib).join(&expanded);
            if Path::new(&expanded).exists() || anchored.exists() {
                continue;
            }
            let (index, line, excerpt) = library_path_anchor(config_texts)?;
            return Some(format!(
                "{}({line}): Error: unable to open '{expanded}'\n\n{excerpt}\n",
                absolutize(&loaded[index])
            ));
        }
    }
    None
}

/// `(loaded index, 1-based line, excerpt)` of the last config text
/// carrying a `</library-path>` close tag.
fn library_path_anchor(config_texts: &[String]) -> Option<(usize, u32, String)> {
    for (index, text) in config_texts.iter().enumerate().rev() {
        if let Some(at) = text.find("</library-path>") {
            let line = u32::try_from(text[..at].bytes().filter(|&b| b == b'\n').count()).ok()? + 1;
            let excerpt = text.lines().nth(line.saturating_sub(1) as usize)?;
            return Some((index, line, excerpt.to_string()));
        }
    }
    None
}

/// Absolute display form for config paths (matches the `Loading …`
/// lines, which the harness masks to `<FLEX_HOME>`/`<WORKDIR>`).
fn absolutize(path: &str) -> String {
    if Path::new(path).is_absolute() {
        return path.to_string();
    }
    if let Ok(cwd) = std::env::current_dir() {
        return cwd.join(path).to_string_lossy().into_owned();
    }
    path.to_string()
}

//! `{locale}` library-path validation at config commit.
//!
//! The reference resolves config `<library-path>` entries containing
//! `{locale}` per locale during configuration commit: a missing
//! directory fails with
//! `{config}({line}): Error: unable to open 'locale/<loc>'` anchored at
//! the config file's `</library-path>` line (with the line as excerpt),
//! before any missing-target check.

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

/// Config-commit path checks (`expandTokens`): declared
/// external/library entries, then `{locale}` expansions. `true` when
/// the compile must stop (the report already printed the block).
#[allow(
    clippy::too_many_arguments,
    reason = "one-pass commit check over the resolved driver inputs"
)]
pub(crate) fn report_commit_path_errors(
    parsed: &super::config_args::mxmlc_args::MxmlcArgs,
    config: &flex_config::FlexConfig,
    config_texts: &[String],
    loaded: &[String],
    tokens: &flex_config::TokenContext,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> bool {
    report_config_path_error(
        config,
        config_texts,
        loaded,
        &tokens.flexlib,
        crate::mxmlc::staging::swc_side::player_version(parsed, config),
        stdout,
        stderr,
    ) || report_locale_error(
        config,
        config_texts,
        loaded,
        &tokens.flexlib,
        stdout,
        stderr,
    )
}

/// Report the first unopenable config-declared entry (with
/// `StartMessage`, no help suffix) when one applies; `true` when the
/// compile must stop. Java validates path-list entries at config
/// commit (`expandTokens`, `CompilerConfiguration.java:130-141`): a
/// missing entry fails as
/// `{config}({line}): Error: unable to open '{expanded}'` anchored at
/// the section close tag — e.g. air-config's
/// `{airHome}/frameworks/libs/air/airglobal.swc` with no `AIR_HOME`.
///
/// Port scope: declared `<external-library-path>` entries (the
/// playerglobal/airglobal globals — CLI externals already fail this
/// way in the stage validation) plus any entry still carrying an
/// unresolved `{token}` after expansion. Plain missing
/// `<library-path>` entries keep the staging layer's documented
/// quiet-skip (hermetic fixtures declare virtual `libs` trees the
/// reference would reject; closing that deviation is general config
/// work, not AIR work). `{locale}` entries keep the existing
/// [`locale_library_path_error`] pass below.
pub(crate) fn report_config_path_error(
    config: &flex_config::FlexConfig,
    config_texts: &[String],
    loaded: &[String],
    flexlib: &str,
    player: &str,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> bool {
    let Some(block) = config_path_error(config, config_texts, loaded, flexlib, player) else {
        return false;
    };
    let _ = write!(stdout, "{}", super::help::start_message());
    let _ = write!(stderr, "{block}");
    true
}

/// First unopenable declared entry across the layered config texts, in
/// file order, rendered as the reference stderr block; `None` when
/// every declared entry exists (or no texts were loaded — baked-in
/// defaults declare nothing).
#[must_use]
pub(crate) fn config_path_error(
    _config: &flex_config::FlexConfig,
    config_texts: &[String],
    loaded: &[String],
    flexlib: &str,
    player: &str,
) -> Option<String> {
    let homes = crate::mxmlc::staging::env::runtime_homes(flexlib);
    for (index, text) in config_texts.iter().enumerate() {
        let stripped = crate::mxmlc::staging::config::strip_xml_comments(text);
        for (section, value, line, excerpt) in section_entries(&stripped) {
            let expanded = crate::mxmlc::staging::config_entries::expand_runtime_player_tokens(
                &value, player, &homes,
            )
            .replace("${flexlib}", flexlib);
            // Port scope (see doc): externals always commit-check;
            // library entries only when a non-locale token survived
            // expansion (unresolved `{airHome}` with no
            // AIR_HOME/env.properties). `{locale}` belongs to the
            // locale pass below.
            let residue = expanded.replace("{locale}", "");
            if section != "external-library-path" && !residue.contains('{') {
                continue;
            }
            for candidate in [expanded] {
                if Path::new(&candidate).exists() || Path::new(flexlib).join(&candidate).exists() {
                    continue;
                }
                return Some(format!(
                    "{}({line}): Error: unable to open '{candidate}'\n\n{excerpt}\n",
                    absolutize(&loaded[index])
                ));
            }
        }
    }
    None
}

/// Every `<path-element>` of the `<external-library-path>` and
/// `<library-path>` sections in `text`, in offset order, each with its
/// section name and close-tag anchor `(line, excerpt)` (the reference
/// reports the close-tag line). Comments must already be stripped
/// (line-preserving, so anchors still match the original file).
fn section_entries(text: &str) -> Vec<(&'static str, String, u32, String)> {
    let mut found: Vec<(usize, &'static str, String, u32, String)> = Vec::new();
    for section in ["external-library-path", "library-path"] {
        let open = format!("<{section}");
        let close = format!("</{section}>");
        let mut rest = text;
        let mut base = 0usize;
        while let Some(at) = rest.find(&open) {
            let body_start = base + at + open.len();
            let Some(end_rel) = text[body_start..].find(&close) else {
                break;
            };
            let (line, excerpt) = close_anchor(text, body_start + end_rel);
            for value in crate::mxmlc::staging::config::tag_values(
                &text[body_start..body_start + end_rel],
                "path-element",
            ) {
                // Offset of this entry within the section body (values
                // may repeat; order among equals is irrelevant).
                let offset = text[body_start..body_start + end_rel]
                    .find(&value)
                    .map_or(body_start, |rel| body_start + rel);
                found.push((offset, section, value, line, excerpt.clone()));
            }
            let next = body_start + end_rel + close.len();
            rest = &text[next..];
            base = next;
        }
    }
    found.sort_by_key(|(offset, _, _, _, _)| *offset);
    found
        .into_iter()
        .map(|(_, section, value, line, excerpt)| (section, value, line, excerpt))
        .collect()
}

/// `(1-based line, line text)` of the byte offset (section close tag).
fn close_anchor(text: &str, at: usize) -> (u32, String) {
    let line =
        u32::try_from(text[..at].bytes().filter(|&b| b == b'\n').count()).unwrap_or(u32::MAX) + 1;
    let excerpt = text
        .lines()
        .nth(line.saturating_sub(1) as usize)
        .unwrap_or_default()
        .to_string();
    (line, excerpt)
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

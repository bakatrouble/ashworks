//! `{locale}` library-path validation at config commit.
//!
//! The reference resolves config `<library-path>` entries containing
//! `{locale}` per locale during configuration commit: a missing
//! directory fails with
//! `{config}({line}): Error: unable to open 'locale/<loc>'` anchored at
//! the config file's `</library-path>` line (with the line as excerpt),
//! before any missing-target check.

use crate::mxmlc::staging::config::strip_xml_comments;
use crate::mxmlc::staging::config::tag_values;
use crate::mxmlc::staging::config_entries::expand_runtime_player_tokens;
use crate::mxmlc::staging::env::runtime_homes;
use crate::mxmlc::staging::swc_side::player_version;
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::ReportedCode;
use std::path::Path;

/// Report the locale library-path error (with `StartMessage`, no help
/// suffix) when one applies; `true` when the compile must stop.
pub(crate) fn report_locale_error(
    config: &ash_config::FlexConfig,
    config_texts: &[String],
    loaded: &[String],
    flexlib: &str,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&super::driver_typed::DiagnosticCollector>,
) -> bool {
    let Some(block) = locale_library_path_error(config, config_texts, loaded, flexlib) else {
        return false;
    };
    let _ = write!(stdout, "{}", super::help::start_message());
    let _ = write!(stderr, "{}", block.render());
    super::driver_typed::collect_block(records, &block);
    true
}

/// First unopenable `{locale}` library-path expansion, rendered as the
/// reference stderr block; `None` when every expansion exists (or the
/// effective library-path carries no `{locale}` entries).
#[must_use]
pub(crate) fn locale_library_path_error(
    config: &ash_config::FlexConfig,
    config_texts: &[String],
    loaded: &[String],
    flexlib: &str,
) -> Option<DiagnosticBlock> {
    let locales = &config.compiler.locale.value;
    for entry in &config.compiler.library_path.value {
        if !entry.contains("{locale}") {
            continue;
        }
        for expanded in ash_resolve::resolve::expand_path_element(entry, flexlib, locales) {
            let anchored = Path::new(flexlib).join(&expanded);
            if Path::new(&expanded).exists() || anchored.exists() {
                continue;
            }
            let (index, line, excerpt) = library_path_anchor(config_texts)?;
            return Some(
                DiagnosticBlock::generic_excerpt(
                    &absolutize(&loaded[index]),
                    line,
                    false,
                    format!("unable to open '{expanded}'"),
                    &excerpt,
                )
                .with_code(ReportedCode::Config),
            );
        }
    }
    None
}

/// Config-commit path checks (`expandTokens`): declared
/// external/library entries, then `{locale}` expansions. `true` when
/// the compile must stop (the report already printed the block).
#[expect(
    clippy::too_many_arguments,
    reason = "config-commit locale/RSL checks thread parsed args, config texts and stdout/stderr"
)]
pub(crate) fn report_commit_path_errors(
    parsed: &super::arg_defs::mxmlc_arg_defs::MxmlcArgs,
    config: &ash_config::FlexConfig,
    config_texts: &[String],
    loaded: &[String],
    tokens: &ash_config::TokenContext,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&super::driver_typed::DiagnosticCollector>,
) -> bool {
    report_config_path_error(
        config,
        config_texts,
        loaded,
        &tokens.flexlib,
        player_version(parsed, config),
        stdout,
        stderr,
        records,
    ) || report_locale_error(
        config,
        config_texts,
        loaded,
        &tokens.flexlib,
        stdout,
        stderr,
        records,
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
#[expect(
    clippy::too_many_arguments,
    reason = "config path check threads config layers, resolved paths and output writers"
)]
pub(crate) fn report_config_path_error(
    config: &ash_config::FlexConfig,
    config_texts: &[String],
    loaded: &[String],
    flexlib: &str,
    player: &str,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&super::driver_typed::DiagnosticCollector>,
) -> bool {
    let Some(block) = config_path_error(config, config_texts, loaded, flexlib, player) else {
        return false;
    };
    let _ = write!(stdout, "{}", super::help::start_message());
    let _ = write!(stderr, "{}", block.render());
    super::driver_typed::collect_block(records, &block);
    true
}

/// First unopenable declared entry across the layered config texts, in
/// file order, rendered as the reference stderr block; `None` when
/// every declared entry exists (or no texts were loaded — baked-in
/// defaults declare nothing).
#[must_use]
pub(crate) fn config_path_error(
    _config: &ash_config::FlexConfig,
    config_texts: &[String],
    loaded: &[String],
    flexlib: &str,
    player: &str,
) -> Option<DiagnosticBlock> {
    let homes = runtime_homes(flexlib);
    for (index, text) in config_texts.iter().enumerate() {
        let stripped = strip_xml_comments(text);
        for (section, value, line, excerpt) in section_entries(&stripped) {
            let expanded =
                expand_runtime_player_tokens(&value, player, &homes).replace("${flexlib}", flexlib);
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
                return Some(
                    DiagnosticBlock::generic_excerpt(
                        &absolutize(&loaded[index]),
                        line,
                        false,
                        format!("unable to open '{candidate}'"),
                        &excerpt,
                    )
                    .with_code(ReportedCode::Config),
                );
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
        for block in ash_config::xml_scan::element_blocks(text, section) {
            if block.empty {
                continue;
            }
            let (line, excerpt) = close_anchor(text, block.body.end);
            for value in tag_values(&text[block.body.clone()], "path-element") {
                // Offset of this entry within the section body (values
                // may repeat; order among equals is irrelevant).
                let offset = text[block.body.clone()]
                    .find(&value)
                    .map_or(block.body.start, |rel| block.body.start + rel);
                found.push((offset, section, value, line, excerpt.clone()));
            }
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
        let Some(first) = ash_config::xml_scan::element_blocks(text, "library-path")
            .into_iter()
            .find(|block| !block.empty)
        else {
            continue;
        };
        let at = first.body.end;
        let line = u32::try_from(text[..at].bytes().filter(|&b| b == b'\n').count()).ok()? + 1;
        let excerpt = text.lines().nth(line.saturating_sub(1) as usize)?;
        return Some((index, line, excerpt.to_string()));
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

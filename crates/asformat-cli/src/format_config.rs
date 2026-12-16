//! `asformat-config.xml` loading (FLEX-21 follow-up 15):
//! the bounded subset of Royale's formatter configuration
//! (`formatter/.../config/Configuration.java`, `develop`).
//! Applied options are exactly the ones `FormatOptions`
//! carries (`insert-spaces`, `tab-size`,
//! `max-preserve-new-lines`, `insert-final-new-line`) plus
//! the mode booleans `write-files`/`list-files`. Other
//! Royale formatter options are validated but inert by
//! design (brace/spacing placement is the author's, per
//! the §8 genco model; `semicolons` modes are not
//! implemented — see the FU15 census in the doc). Unknown
//! elements, malformed values, and duplicates are fatal,
//! mirroring Royale's `FileConfigurator` with
//! `ignoreUnknownItems=false` (formatter `Configurator`
//! load order: explicit `-load-config` files, then local
//! `asformat-config.xml` unless skipped, then the
//! command line re-applied on top).

use crate::format::FormatOptions;
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use std::collections::HashSet;
use std::fmt;
use std::path::Path;

/// One fatal configuration problem, rendered by the CLI as
/// `asformat: <source>[:<line>]: <message>` (exit 2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FormatConfigError {
    pub(crate) source: String,
    pub(crate) line: Option<u32>,
    pub(crate) message: String,
}

impl fmt::Display for FormatConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(f, "{}:{}: {}", self.source, line, self.message),
            None => write!(f, "{}: {}", self.source, self.message),
        }
    }
}

impl std::error::Error for FormatConfigError {}

/// One parsed formatter config file: only the applied
/// subset is retained; validated inert options are
/// dropped after parsing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ParsedFormatConfig {
    pub(crate) insert_spaces: Option<bool>,
    pub(crate) tab_size: Option<usize>,
    pub(crate) max_blank_lines: Option<usize>,
    pub(crate) insert_final_new_line: Option<bool>,
    pub(crate) semicolons: Option<crate::format::Semicolons>,
    pub(crate) write_files: Option<bool>,
    pub(crate) list_files: Option<bool>,
    pub(crate) skip_local: Option<bool>,
}

/// Royale formatter boolean options this port validates
/// but does not apply (author-placement/no-op by design).
const INERT_BOOLEANS: &[&str] = &[
    "open-brace-new-line",
    "insert-new-line-else",
    "insert-space-for-loop-semicolon",
    "insert-space-control-flow-keywords",
    "insert-space-anonymous-function-keyword",
    "insert-space-binary-operators",
    "insert-space-comma-delimiter",
    "insert-space-meta-attributes",
    "insert-space-line-comment",
    "collapse-empty-blocks",
    "indent-package-contents",
    "indent-switch-contents",
    "mxml-align-attributes",
    "mxml-insert-new-line-attributes",
    "mxml-indent-cdata",
];

/// Apply one file's values: a later file replaces an
/// earlier file's value for the same option; mode booleans
/// only ever turn on (the CLI flag merge happens in the
/// caller, mirroring Royale's command-line re-merge).
pub(crate) fn apply_format_config(
    opts: &mut FormatOptions,
    cfg: &ParsedFormatConfig,
    write_files: &mut bool,
    list_files: &mut bool,
) {
    if let Some(value) = cfg.insert_spaces {
        opts.use_spaces = value;
    }
    if let Some(value) = cfg.tab_size {
        opts.tab_size = value;
    }
    if let Some(value) = cfg.max_blank_lines {
        opts.max_blank_lines = value;
    }
    if let Some(value) = cfg.insert_final_new_line {
        opts.insert_final_newline = value;
    }
    if let Some(value) = cfg.semicolons {
        opts.semicolons = value;
    }
    if cfg.write_files == Some(true) {
        *write_files = true;
    }
    if cfg.list_files == Some(true) {
        *list_files = true;
    }
}

/// Read and parse one config file (missing/unreadable is fatal).
pub(crate) fn load_format_config_file(
    path: &Path,
) -> Result<ParsedFormatConfig, FormatConfigError> {
    let source = path.display().to_string();
    let text = std::fs::read_to_string(path).map_err(|e| FormatConfigError {
        source: source.clone(),
        line: None,
        message: e.to_string(),
    })?;
    parse_format_config_text(&text, &source)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    BeforeRoot,
    InRoot,
    InOption,
    AfterRoot,
}

struct Parser {
    source: String,
    state: State,
    cfg: ParsedFormatConfig,
    seen: HashSet<String>,
    option: Option<String>,
    text: String,
}

impl Parser {
    fn err(&self, line: u32, message: String) -> FormatConfigError {
        FormatConfigError {
            source: self.source.clone(),
            line: Some(line),
            message,
        }
    }

    fn run(mut self, text: &str) -> Result<ParsedFormatConfig, FormatConfigError> {
        let mut reader = Reader::from_str(text);
        reader.config_mut().trim_text(false);
        reader.config_mut().check_end_names = true;
        loop {
            let pos = usize::try_from(reader.buffer_position())
                .unwrap_or(0)
                .min(text.len());
            let line = line_at(text, pos);
            match reader.read_event() {
                Err(e) => return Err(self.err(line, format!("malformed config XML: {e}"))),
                Ok(Event::Eof) => break,
                Ok(Event::Decl(_) | Event::PI(_) | Event::Comment(_) | Event::DocType(_)) => {}
                Ok(Event::Text(e)) => {
                    let chunk = e.xml_content(XmlVersion::Implicit1_0);
                    self.on_text(&chunk);
                }
                Ok(Event::CData(e)) => self.on_text(e.as_ref()),
                Ok(Event::Start(e)) => {
                    let name = e.name().as_ref().to_string();
                    self.on_start(&e, &name, line, false)?;
                }
                Ok(Event::Empty(e)) => {
                    let name = e.name().as_ref().to_string();
                    let was_before_root = self.state == State::BeforeRoot;
                    self.on_start(&e, &name, line, true)?;
                    if was_before_root {
                        self.state = State::AfterRoot;
                    }
                }
                Ok(Event::GeneralRef(e)) => {
                    return Err(self.err(
                        line,
                        format!(
                            "malformed config XML: unresolved entity reference '&{};'",
                            e.as_ref()
                        ),
                    ));
                }
                Ok(Event::End(e)) => self.on_end(e.name().as_ref(), line)?,
            }
        }
        match self.state {
            State::AfterRoot => Ok(self.cfg),
            _ => Err(self.err(
                line_at(text, text.len()),
                "malformed config XML: unexpected end of input".to_string(),
            )),
        }
    }

    fn on_text(&mut self, chunk: &str) {
        if self.state == State::InOption {
            self.text.push_str(chunk);
        }
    }

    fn on_start(
        &mut self,
        e: &BytesStart<'_>,
        name: &str,
        line: u32,
        empty: bool,
    ) -> Result<(), FormatConfigError> {
        match self.state {
            State::BeforeRoot => {
                if name != "asformat-config" {
                    return Err(self.err(
                        line,
                        format!("expected root element 'asformat-config', found '{name}'"),
                    ));
                }
                self.state = if empty {
                    State::AfterRoot
                } else {
                    State::InRoot
                };
                Ok(())
            }
            State::InRoot => {
                self.check_append(e, name, line)?;
                if !self.seen.insert(name.to_string()) {
                    return Err(self.err(line, format!("duplicate element '{name}'")));
                }
                self.option = Some(name.to_string());
                self.text.clear();
                self.state = State::InOption;
                if empty {
                    let option = self.option.take().unwrap_or_default();
                    self.finish_option(&option, "", line)?;
                    self.state = State::InRoot;
                }
                Ok(())
            }
            State::InOption => Err(self.err(
                line,
                format!(
                    "unexpected element '{name}' inside '{}'",
                    self.option.as_deref().unwrap_or_default()
                ),
            )),
            State::AfterRoot => {
                Err(self.err(line, "malformed config XML: unexpected element".to_string()))
            }
        }
    }

    fn on_end(&mut self, name: &str, line: u32) -> Result<(), FormatConfigError> {
        match self.state {
            State::InOption => {
                let option = self.option.take().unwrap_or_default();
                let text = std::mem::take(&mut self.text);
                self.finish_option(&option, text.trim(), line)?;
                self.state = State::InRoot;
                Ok(())
            }
            State::InRoot if name == "asformat-config" => {
                self.state = State::AfterRoot;
                Ok(())
            }
            _ => Err(self.err(line, "malformed config XML: unexpected end tag".to_string())),
        }
    }

    fn check_append(
        &self,
        e: &BytesStart<'_>,
        name: &str,
        line: u32,
    ) -> Result<(), FormatConfigError> {
        for attr in e.attributes() {
            let attr = attr.map_err(|ex| self.err(line, format!("malformed config XML: {ex}")))?;
            let key: &str = attr.key.as_ref();
            if key != "append" {
                return Err(self.err(
                    line,
                    format!("malformed config XML: unexpected attribute '{key}'"),
                ));
            }
            let value: &str = &attr.value;
            if !value.eq_ignore_ascii_case("true") && !value.eq_ignore_ascii_case("false") {
                return Err(self.err(line, format!("invalid append value '{value}' for '{name}'")));
            }
        }
        Ok(())
    }

    fn bool_value(&self, name: &str, text: &str, line: u32) -> Result<bool, FormatConfigError> {
        match text.to_lowercase().as_str() {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(self.err(
                line,
                format!("invalid boolean value '{text}' for '{name}' (expected 'true' or 'false')"),
            )),
        }
    }

    fn int_value(&self, name: &str, text: &str, line: u32) -> Result<usize, FormatConfigError> {
        match text.parse::<i64>() {
            Ok(v) if v >= 0 => Ok(usize::try_from(v).unwrap_or(usize::MAX)),
            _ => Err(self.err(line, format!("invalid integer value '{text}' for '{name}'"))),
        }
    }

    fn finish_option(
        &mut self,
        name: &str,
        text: &str,
        line: u32,
    ) -> Result<(), FormatConfigError> {
        match name {
            "insert-spaces" => self.cfg.insert_spaces = Some(self.bool_value(name, text, line)?),
            "insert-final-new-line" => {
                self.cfg.insert_final_new_line = Some(self.bool_value(name, text, line)?);
            }
            "tab-size" => self.cfg.tab_size = Some(self.int_value(name, text, line)?),
            "max-preserve-new-lines" => {
                self.cfg.max_blank_lines = Some(self.int_value(name, text, line)?);
            }
            "write-files" => self.cfg.write_files = Some(self.bool_value(name, text, line)?),
            "list-files" => self.cfg.list_files = Some(self.bool_value(name, text, line)?),
            "skip-local-config-file" => {
                self.cfg.skip_local = Some(self.bool_value(name, text, line)?);
            }
            "ignore-parsing-problems" => {
                if self.bool_value(name, text, line)? {
                    return Err(self.err(
                        line,
                        format!("unsupported option value 'true' for '{name}'"),
                    ));
                }
            }
            "semicolons" => {
                self.cfg.semicolons = Some(
                    crate::format::Semicolons::from_name(text).ok_or_else(|| {
                        self.err(
                            line,
                            format!(
                                "invalid value '{text}' for '{name}' (expected 'insert', 'ignore' or 'remove')"
                            ),
                        )
                    })?,
                );
            }
            "files" => {
                if !text.is_empty() {
                    return Err(self.err(line, format!("unsupported option '{name}'")));
                }
            }
            _ if INERT_BOOLEANS.contains(&name) => {
                self.bool_value(name, text, line)?;
            }
            _ => {
                return Err(self.err(line, format!("unknown option '{name}'")));
            }
        }
        Ok(())
    }
}

/// Parse one formatter config document.
pub(crate) fn parse_format_config_text(
    text: &str,
    source: &str,
) -> Result<ParsedFormatConfig, FormatConfigError> {
    let parser = Parser {
        source: source.to_string(),
        state: State::BeforeRoot,
        cfg: ParsedFormatConfig::default(),
        seen: HashSet::new(),
        option: None,
        text: String::new(),
    };
    parser.run(text)
}

fn line_at(text: &str, pos: usize) -> u32 {
    u32::try_from(text[..pos.min(text.len())].matches('\n').count() + 1).unwrap_or(u32::MAX)
}

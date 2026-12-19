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

use flex_lint::xml_config::{AppendProblem, ConfigXmlHandler};
use quick_xml::events::BytesStart;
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

use crate::format_config_apply::ParsedFormatConfig;
pub(crate) use crate::format_config_apply::apply_format_config;

/// Royale formatter boolean options this port validates
/// but does not apply (FU18 census, `formatter-linter.md`
/// §6: brace-placement class diverges by the §8
/// never-join/split design; binary/meta spacing needs AST
/// roles; line-comment spacing would rewrite comment
/// interiors; package/switch indent needs a keyword-frame
/// depth model; MXML attribute layout has no genco-xml
/// emitter surface).
const INERT_BOOLEANS: &[&str] = &[
    "open-brace-new-line",
    "insert-new-line-else",
    "insert-space-binary-operators",
    "insert-space-meta-attributes",
    "insert-space-line-comment",
    "collapse-empty-blocks",
    "indent-package-contents",
    "indent-switch-contents",
    "mxml-align-attributes",
    "mxml-insert-new-line-attributes",
];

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
}

impl ConfigXmlHandler<FormatConfigError> for Parser {
    fn on_text(&mut self, chunk: &str, _line: u32) -> Result<(), FormatConfigError> {
        if self.state == State::InOption {
            self.text.push_str(chunk);
        }
        Ok(())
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
}

impl Parser {
    fn check_append(
        &self,
        e: &BytesStart<'_>,
        name: &str,
        line: u32,
    ) -> Result<(), FormatConfigError> {
        flex_lint::xml_config::check_append(e, true)
            .map(|_| ())
            .map_err(|problem| match problem {
                AppendProblem::InvalidValue(value) => {
                    self.err(line, format!("invalid append value '{value}' for '{name}'"))
                }
                AppendProblem::UnexpectedAttr(key) => self.err(
                    line,
                    format!("malformed config XML: unexpected attribute '{key}'"),
                ),
                AppendProblem::Malformed(message) => {
                    self.err(line, format!("malformed config XML: {message}"))
                }
            })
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
            "insert-space-for-loop-semicolon" => {
                self.cfg.insert_space_after_for_semicolon =
                    Some(self.bool_value(name, text, line)?);
            }
            "insert-space-control-flow-keywords" => {
                self.cfg.insert_space_after_control_flow_keywords =
                    Some(self.bool_value(name, text, line)?);
            }
            "insert-space-anonymous-function-keyword" => {
                self.cfg.insert_space_after_anonymous_function_keyword =
                    Some(self.bool_value(name, text, line)?);
            }
            "insert-space-comma-delimiter" => {
                self.cfg.insert_space_after_comma = Some(self.bool_value(name, text, line)?);
            }
            "mxml-indent-cdata" => {
                self.cfg.mxml_indent_cdata = Some(self.bool_value(name, text, line)?);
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
    let mut parser = Parser {
        source: source.to_string(),
        state: State::BeforeRoot,
        cfg: ParsedFormatConfig::default(),
        seen: HashSet::new(),
        option: None,
        text: String::new(),
    };
    let err_source = parser.source.clone();
    flex_lint::xml_config::run_config_xml(text, &mut parser, |line, message| FormatConfigError {
        source: err_source.clone(),
        line: Some(line),
        message,
    })?;
    match parser.state {
        State::AfterRoot => Ok(parser.cfg),
        _ => Err(parser.err(
            flex_lint::xml_config::line_at(text, text.len()),
            "malformed config XML: unexpected end of input".to_string(),
        )),
    }
}

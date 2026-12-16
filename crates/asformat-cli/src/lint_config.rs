//! `aslint-config.xml` loading (FLEX-21 slice 4): the smallest
//! faithful subset of Royale's configuration system (full audit:
//! `docs/workflow/formatter-linter.md` §7 addendum). Royale's
//! `Configurator` loads `-load-config` files, then a local
//! `aslint-config.xml` against `user.dir` (unless
//! `skip-local-config-file`), then re-applies the command line
//! on top; `FileConfigurator.load` accepts root `aslint-config`
//! (legacy `flex-config` too), unknown elements are fatal, and
//! booleans convert by trim+lowercase equality with
//! `true`/`false` (duplicates in one source illegal, a later
//! source replaces an earlier one). Here (slice 5): the eight
//! implemented rules plus `skip-local-config-file` and
//! `ignore-parsing-problems`; Royale's other 36 rule elements
//! are `unsupported rule` errors and its remaining non-rule
//! variables/subtrees `unsupported element` errors.
//! System-property configuration is not loaded. Fatal problems
//! exit 2 here (Royale exits 4; see the doc).

use crate::lint::RuleId;
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use std::collections::{BTreeSet, HashSet};
use std::fmt;
use std::path::Path;

/// Royale rule elements `aslint` does not implement (space-separated).
const UNSUPPORTED_RULES: &str = "class-name constant-name empty-comment empty-function-body empty-nested-block field-name function-name interface-name line-comment-position local-var-param-name local-var-shadows-field max-block-depth max-params missing-asdoc missing-constructor-super missing-namespace missing-semicolon missing-type mxml-empty-attr mxml-id no-any-type no-boolean-equality no-constructor-dispatch no-constructor-return-type no-dynamic-class no-string-event no-this-closure no-trace no-void-operator no-wildcard-import override-super package-name static-constants strict-equality switch-default vars-on-top";

/// Royale non-rule variables deferred by this slice.
const DEFERRED_VARS: &str = "load-config files help version";

/// One fatal configuration problem, rendered by the CLI as
/// `aslint: <source>[:<line>]: <message>` on stderr (exit 2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ConfigError {
    pub(crate) source: String,
    pub(crate) line: Option<u32>,
    pub(crate) message: String,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(f, "{}:{}: {}", self.source, line, self.message),
            None => write!(f, "{}: {}", self.source, self.message),
        }
    }
}

impl std::error::Error for ConfigError {}

/// One parsed config file: rule toggles in document order (no
/// duplicates — that is an error) plus `skip-local-config-file`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ParsedConfig {
    pub(crate) entries: Vec<(RuleId, bool)>,
    pub(crate) skip_local: Option<bool>,
    /// `ignore-parsing-problems` (slice 5), when the file sets it.
    pub(crate) ignore_parsing_problems: Option<bool>,
}

/// Apply one file's toggles in order: a later file replaces an
/// earlier file's value for the same rule.
pub(crate) fn apply_config(enabled: &mut BTreeSet<RuleId>, cfg: &ParsedConfig) {
    for (rule, on) in &cfg.entries {
        if *on {
            enabled.insert(*rule);
        } else {
            enabled.remove(rule);
        }
    }
}

/// Read and parse one config file (missing/unreadable is fatal).
pub(crate) fn load_config_file(path: &Path) -> Result<ParsedConfig, ConfigError> {
    let source = path.display().to_string();
    let text = std::fs::read_to_string(path).map_err(|e| ConfigError {
        source: source.clone(),
        line: None,
        message: e.to_string(),
    })?;
    parse_config_text(&text, &source)
}

#[derive(Clone, Copy)]
enum ElemKind {
    Rule(RuleId),
    SkipLocal,
    IgnoreParsingProblems,
}

struct OpenElem {
    name: String,
    kind: ElemKind,
    text: String,
    line: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    BeforeRoot,
    InRoot,
    InElement,
    AfterRoot,
}

/// SAX-like pull-parse state (mirrors `FileConfigurator`'s
/// handler states at this subset's size).
struct Parser {
    source: String,
    cfg: ParsedConfig,
    seen: HashSet<String>,
    open: Option<OpenElem>,
    stray_root_text: bool,
    state: State,
}

pub(crate) fn parse_config_text(text: &str, source: &str) -> Result<ParsedConfig, ConfigError> {
    Parser {
        source: source.to_string(),
        cfg: ParsedConfig::default(),
        seen: HashSet::new(),
        open: None,
        stray_root_text: false,
        state: State::BeforeRoot,
    }
    .run(text)
}

impl Parser {
    fn err(&self, line: u32, message: String) -> ConfigError {
        ConfigError {
            source: self.source.clone(),
            line: Some(line),
            message,
        }
    }

    fn run(mut self, text: &str) -> Result<ParsedConfig, ConfigError> {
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
                    self.on_text(&chunk, line)?;
                }
                Ok(Event::CData(e)) => self.on_text(e.as_ref(), line)?,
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
                "malformed config XML: premature end of file".to_string(),
            )),
        }
    }

    fn on_text(&mut self, chunk: &str, line: u32) -> Result<(), ConfigError> {
        if chunk.trim_matches(|c: char| c <= ' ').is_empty() {
            return Ok(());
        }
        match self.state {
            State::BeforeRoot | State::AfterRoot => {
                Err(self.err(line, "malformed config XML: unexpected text".to_string()))
            }
            State::InRoot => {
                self.stray_root_text = true;
                Ok(())
            }
            State::InElement => {
                // `FileConfigurator.characters` trims each chunk.
                if let Some(elem) = &mut self.open {
                    elem.text.push_str(chunk.trim_matches(|c: char| c <= ' '));
                }
                Ok(())
            }
        }
    }

    fn on_start(
        &mut self,
        e: &BytesStart<'_>,
        name: &str,
        line: u32,
        empty: bool,
    ) -> Result<(), ConfigError> {
        match self.state {
            State::BeforeRoot => {
                if name != "aslint-config" && name != "flex-config" {
                    return Err(self.err(
                        line,
                        format!("expected root element 'aslint-config', found '{name}'"),
                    ));
                }
                self.state = State::InRoot;
                if empty {
                    self.state = State::AfterRoot;
                }
                Ok(())
            }
            State::InRoot => {
                if self.stray_root_text {
                    return Err(self.err(
                        line,
                        "malformed config XML: unexpected text in config".to_string(),
                    ));
                }
                let kind = self.classify(name, line)?;
                self.check_append(e, name, line)?;
                let elem = OpenElem {
                    name: name.to_string(),
                    kind,
                    text: String::new(),
                    line,
                };
                self.stray_root_text = false;
                if empty {
                    self.finish(&elem)?;
                    self.state = State::InRoot;
                } else {
                    self.open = Some(elem);
                    self.state = State::InElement;
                }
                Ok(())
            }
            State::InElement => {
                let parent = self.open.as_ref().map_or("?", |x| x.name.as_str());
                Err(self.err(
                    line,
                    format!("unexpected element '{name}' inside '{parent}'"),
                ))
            }
            State::AfterRoot => Err(self.err(
                line,
                "malformed config XML: content after root element".to_string(),
            )),
        }
    }

    fn on_end(&mut self, name: &str, line: u32) -> Result<(), ConfigError> {
        match self.state {
            State::InElement => {
                let Some(elem) = self.open.take() else {
                    return Err(
                        self.err(line, "malformed config XML: unexpected end tag".to_string())
                    );
                };
                debug_assert_eq!(elem.name, name);
                self.finish(&elem)?;
                self.state = State::InRoot;
                self.stray_root_text = false;
                Ok(())
            }
            State::InRoot => {
                self.state = State::AfterRoot;
                Ok(())
            }
            State::BeforeRoot | State::AfterRoot => {
                Err(self.err(line, "malformed config XML: unexpected end tag".to_string()))
            }
        }
    }

    fn classify(&self, name: &str, line: u32) -> Result<ElemKind, ConfigError> {
        if let Some(rule) = RuleId::from_name(name) {
            return Ok(ElemKind::Rule(rule));
        }
        if name == "skip-local-config-file" {
            return Ok(ElemKind::SkipLocal);
        }
        if name == "ignore-parsing-problems" {
            return Ok(ElemKind::IgnoreParsingProblems);
        }
        if UNSUPPORTED_RULES.split_whitespace().any(|r| r == name) {
            let valid: Vec<&str> = RuleId::ALL.iter().map(|r| r.name()).collect();
            return Err(self.err(
                line,
                format!(
                    "unsupported rule '{name}' (valid rules: {})",
                    valid.join(", ")
                ),
            ));
        }
        if DEFERRED_VARS.split_whitespace().any(|r| r == name) {
            return Err(self.err(line, format!("unsupported element '{name}'")));
        }
        Err(self.err(line, format!("unknown element '{name}'")))
    }

    fn check_append(&self, e: &BytesStart<'_>, name: &str, line: u32) -> Result<(), ConfigError> {
        for attr in e.attributes() {
            let attr = attr.map_err(|ex| self.err(line, format!("malformed config XML: {ex}")))?;
            if attr.key.as_ref() != "append" {
                continue;
            }
            let value: &str = &attr.value;
            if !value.eq_ignore_ascii_case("true") && !value.eq_ignore_ascii_case("false") {
                return Err(self.err(
                    line,
                    format!(
                        "invalid append value '{value}' for '{name}' (expected 'true' or 'false')"
                    ),
                ));
            }
        }
        Ok(())
    }

    fn finish(&mut self, elem: &OpenElem) -> Result<(), ConfigError> {
        if !self.seen.insert(elem.name.clone()) {
            return Err(self.err(elem.line, format!("duplicate element '{}'", elem.name)));
        }
        let value = match elem.text.trim().to_lowercase().as_str() {
            "true" => true,
            "false" => false,
            _ => {
                return Err(self.err(
                    elem.line,
                    format!(
                        "invalid boolean value '{}' for '{}' (expected 'true' or 'false')",
                        elem.text.trim(),
                        elem.name
                    ),
                ));
            }
        };
        match elem.kind {
            ElemKind::Rule(rule) => self.cfg.entries.push((rule, value)),
            ElemKind::SkipLocal => self.cfg.skip_local = Some(value),
            ElemKind::IgnoreParsingProblems => {
                self.cfg.ignore_parsing_problems = Some(value);
            }
        }
        Ok(())
    }
}

/// 1-based line number of byte `pos` in `text`.
fn line_at(text: &str, pos: usize) -> u32 {
    let upto = text.get(..pos.min(text.len())).unwrap_or("");
    u32::try_from(upto.matches('\n').count()).unwrap_or(u32::MAX) + 1
}

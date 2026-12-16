//! XML pull-parser for `aslint-config.xml` texts (split from
//! `lint_config` in slice 6 to keep files under the layout cap).
//! Mirrors Royale's `FileConfigurator` SAX handler at this
//! subset's size: root `aslint-config` (legacy `flex-config`
//! too), child elements per variable with trimmed text chunks
//! concatenated, CDATA as text, comments/PIs ignored, the
//! `append` attribute validated, and (slice 6) `<files>` list
//! values carried as `<string>` item elements — the generic
//! list encoding `FileConfigurator.setVar` expects (item name
//! must equal the arg name, `string` for `List<String>` vars).

use crate::lint::LineCommentPosition;
use crate::lint::RuleId;
use crate::lint_config::{ConfigError, DEFERRED_VARS, UNSUPPORTED_RULES};
use crate::lint_opts::{ConfigValue, ParsedConfig};
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use std::collections::HashSet;

#[derive(Clone, Copy)]
enum ElemKind {
    Rule(RuleId),
    SkipLocal,
    IgnoreParsingProblems,
    LoadConfig,
    Files,
}

struct OpenElem {
    name: String,
    kind: ElemKind,
    text: String,
    line: u32,
    append: Option<bool>,
    /// `<string>` items collected for a `Files` element.
    items: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    BeforeRoot,
    InRoot,
    InElement,
    InItem,
    AfterRoot,
}

struct Parser {
    source: String,
    cfg: ParsedConfig,
    seen: HashSet<String>,
    open: Option<OpenElem>,
    /// Text accumulator for the current `<string>` item.
    item: Option<String>,
    stray_root_text: bool,
    state: State,
}

pub(crate) fn parse_config_text(text: &str, source: &str) -> Result<ParsedConfig, ConfigError> {
    Parser {
        source: source.to_string(),
        cfg: ParsedConfig::default(),
        seen: HashSet::new(),
        open: None,
        item: None,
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
        let trimmed = chunk.trim_matches(|c: char| c <= ' ');
        match self.state {
            State::BeforeRoot | State::AfterRoot => {
                Err(self.err(line, "malformed config XML: unexpected text".to_string()))
            }
            State::InRoot => {
                self.stray_root_text = true;
                Ok(())
            }
            State::InItem => {
                if let Some(item) = &mut self.item {
                    item.push_str(trimmed);
                }
                Ok(())
            }
            State::InElement => {
                // `FileConfigurator.characters` trims each chunk.
                // List variables (`files`) take named items only;
                // bare text there is the handler's UnexpectedCDATA.
                let is_files = matches!(self.open.as_ref().map(|e| e.kind), Some(ElemKind::Files));
                if is_files {
                    return Err(self.err(
                        line,
                        "unexpected text in 'files' (expected <string> entries)".to_string(),
                    ));
                }
                if let Some(elem) = &mut self.open {
                    elem.text.push_str(trimmed);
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
                self.state = if empty {
                    State::AfterRoot
                } else {
                    State::InRoot
                };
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
                let append = self.check_append(e, name, line)?;
                let elem = OpenElem {
                    name: name.to_string(),
                    kind,
                    text: String::new(),
                    line,
                    append,
                    items: Vec::new(),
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
                let is_files = matches!(self.open.as_ref().map(|e| e.kind), Some(ElemKind::Files));
                if is_files && name == "string" {
                    if empty {
                        if let Some(elem) = &mut self.open {
                            elem.items.push(String::new());
                        }
                    } else {
                        self.item = Some(String::new());
                        self.state = State::InItem;
                    }
                    return Ok(());
                }
                Err(self.err(
                    line,
                    format!("unexpected element '{name}' inside '{parent}'"),
                ))
            }
            State::InItem => {
                Err(self.err(line, format!("unexpected element '{name}' inside 'string'")))
            }
            State::AfterRoot => Err(self.err(
                line,
                "malformed config XML: content after root element".to_string(),
            )),
        }
    }

    fn on_end(&mut self, name: &str, line: u32) -> Result<(), ConfigError> {
        match self.state {
            State::InItem => {
                debug_assert_eq!(name, "string");
                let Some(item) = self.item.take() else {
                    return Err(
                        self.err(line, "malformed config XML: unexpected end tag".to_string())
                    );
                };
                if let Some(elem) = &mut self.open {
                    elem.items.push(item);
                }
                self.state = State::InElement;
                Ok(())
            }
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
        match name {
            "skip-local-config-file" => return Ok(ElemKind::SkipLocal),
            "ignore-parsing-problems" => return Ok(ElemKind::IgnoreParsingProblems),
            "load-config" => return Ok(ElemKind::LoadConfig),
            "files" => return Ok(ElemKind::Files),
            _ => {}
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

    fn check_append(
        &self,
        e: &BytesStart<'_>,
        name: &str,
        line: u32,
    ) -> Result<Option<bool>, ConfigError> {
        let mut append = None;
        for attr in e.attributes() {
            let attr = attr.map_err(|ex| self.err(line, format!("malformed config XML: {ex}")))?;
            if attr.key.as_ref() != "append" {
                continue;
            }
            let value: &str = &attr.value;
            if value.eq_ignore_ascii_case("true") {
                append = Some(true);
            } else if value.eq_ignore_ascii_case("false") {
                append = Some(false);
            } else {
                return Err(self.err(
                    line,
                    format!(
                        "invalid append value '{value}' for '{name}' (expected 'true' or 'false')"
                    ),
                ));
            }
        }
        Ok(append)
    }

    fn finish(&mut self, elem: &OpenElem) -> Result<(), ConfigError> {
        match elem.kind {
            // `allowMultiple` in Royale: repeated elements are
            // fine, each is existence-checked by the loader.
            ElemKind::LoadConfig => {
                self.cfg
                    .load_configs
                    .push((elem.text.trim().to_string(), elem.line));
                return Ok(());
            }
            // Likewise `allowMultiple`: items accumulate within
            // the file; only the first element's `append`
            // decides cross-file replacement (see module doc).
            ElemKind::Files => {
                if !self.cfg.files_present {
                    self.cfg.files_present = true;
                    self.cfg.files_first_append = elem.append.unwrap_or(false);
                }
                self.cfg.files.extend(elem.items.iter().cloned());
                return Ok(());
            }
            ElemKind::Rule(rule)
                if crate::lint::LintOptions::default_enum_value(rule).is_some() =>
            {
                let text = elem.text.trim();
                let default = crate::lint::LintOptions::default_enum_value(rule)
                    .unwrap_or(LineCommentPosition::Above);
                let value = match text.to_lowercase().as_str() {
                    "true" => ConfigValue::Enum(default),
                    "false" => ConfigValue::Toggle(false),
                    _ => match LineCommentPosition::from_name(text) {
                        Some(position) => ConfigValue::Enum(position),
                        None => {
                            return Err(self.err(
                                elem.line,
                                format!(
                                    "invalid value '{text}' for '{}' (expected 'above' or 'beside')",
                                    elem.name
                                ),
                            ));
                        }
                    },
                };
                self.cfg.entries.push((rule, value));
                return Ok(());
            }
            ElemKind::Rule(rule) if crate::lint::LintOptions::default_int_value(rule).is_some() => {
                let text = elem.text.trim();
                let default = crate::lint::LintOptions::default_int_value(rule).unwrap_or_default();
                let value = match text.to_lowercase().as_str() {
                    "true" => ConfigValue::Int(default),
                    "false" => ConfigValue::Toggle(false),
                    _ => match text.parse::<i64>() {
                        Ok(v) if v >= 0 => ConfigValue::Int(u32::try_from(v).unwrap_or(u32::MAX)),
                        _ => {
                            return Err(self.err(
                                elem.line,
                                format!("invalid integer value '{text}' for '{}'", elem.name),
                            ));
                        }
                    },
                };
                self.cfg.entries.push((rule, value));
                return Ok(());
            }
            ElemKind::Rule(_) | ElemKind::SkipLocal | ElemKind::IgnoreParsingProblems => {}
        }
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
            ElemKind::Rule(rule) => self.cfg.entries.push((rule, ConfigValue::Toggle(value))),
            ElemKind::SkipLocal => self.cfg.skip_local = Some(value),
            ElemKind::IgnoreParsingProblems => {
                self.cfg.ignore_parsing_problems = Some(value);
            }
            ElemKind::LoadConfig | ElemKind::Files => {}
        }
        Ok(())
    }
}

/// 1-based line number of byte `pos` in `text`.
fn line_at(text: &str, pos: usize) -> u32 {
    let upto = text.get(..pos.min(text.len())).unwrap_or("");
    u32::try_from(upto.matches('\n').count()).unwrap_or(u32::MAX) + 1
}

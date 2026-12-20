//! FXG start-tag scanner: the validating walk over one document
//! (split from [`validate`](super::validate) for the layout cap).

use quick_xml::Reader;
use quick_xml::events::Event;

use super::attrs::{GRAPHIC_ATTRS, PLACE_ATTRS};
use super::validate::{
    FxgError, FxgValidation, FxgWarning, PrivateState, RawAttr, parse_version, raw_attrs,
};
use super::vocab::{ElementRule, rule_for};

const FXG_NAMESPACE: &str = "http://ns.adobe.com/fxg/2008";
const APACHE_FLEX_NAMESPACE: &str = "http://ns.apache.org/flex/2012";

pub(crate) struct Validator<'a> {
    text: &'a str,
    line_starts: Vec<usize>,
    scopes: Vec<Vec<(Option<String>, String)>>,
    root_seen: bool,
    file_version: Option<(String, u32, u32)>,
    vocab_major: u32,
    /// Newer than the compiler: unknown elements/attributes warn.
    version_greater: bool,
    definitions: Vec<String>,
    /// Depth of skipped subtrees (`Private`, newer-version unknowns).
    skip_depth: u32,
    private: PrivateState, // `validatePrivateElement` state (`PrivateState`)
    /// Pushed flags mirroring Java's node stack (`:311`); skipped never push.
    pushed_stack: Vec<bool>,
    warnings: Vec<FxgWarning>,
}

impl<'a> Validator<'a> {
    pub(crate) fn new(text: &'a str) -> Self {
        let mut line_starts = vec![0];
        for (index, byte) in text.bytes().enumerate() {
            if byte == b'\n' {
                line_starts.push(index + 1);
            }
        }
        Validator {
            text,
            line_starts,
            scopes: vec![Vec::new()],
            root_seen: false,
            file_version: None,
            vocab_major: 2,
            version_greater: false,
            definitions: Vec::new(),
            skip_depth: 0,
            private: PrivateState::default(),
            pushed_stack: Vec::new(),
            warnings: Vec::new(),
        }
    }

    /// 1-based `(line, col)` just past a start tag (SAX locator).
    fn position(&self, offset: usize) -> (u32, u32) {
        let offset = offset.min(self.text.len());
        let line = self.line_starts.partition_point(|&start| start <= offset);
        let start = self
            .line_starts
            .get(line.saturating_sub(1))
            .copied()
            .unwrap_or(0);
        let line_no = u32::try_from(line).unwrap_or(u32::MAX).max(1);
        let col = u32::try_from(offset.saturating_sub(start))
            .unwrap_or(u32::MAX)
            .saturating_add(1);
        (line_no, col)
    }

    fn file_version_str(&self) -> String {
        self.file_version
            .clone()
            .map_or_else(|| "2.0".to_string(), |(version, _, _)| version)
    }

    /// Resolve a qualified name against the scope stack.
    fn resolve(&self, qualified: &str) -> (String, String) {
        let (prefix, local) = match qualified.split_once(':') {
            Some((prefix, local)) => (Some(prefix), local),
            None => (None, qualified),
        };
        if let Some((_, uri)) = self
            .scopes
            .iter()
            .rev()
            .flatten()
            .find(|(declared, _)| declared.as_deref() == prefix)
        {
            return (uri.clone(), local.to_string());
        }
        (String::new(), local.to_string())
    }

    pub(crate) fn run(mut self) -> Result<FxgValidation, FxgError> {
        let mut reader = Reader::from_str(self.text);
        reader.config_mut().trim_text(true);
        let mut buf = Vec::new();
        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(element)) => {
                    let end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
                    let name = element.name().as_ref().to_string();
                    let attrs = raw_attrs(&element)?;
                    self.open_scope(&attrs);
                    let pushed = self.start_tag(&name, &attrs, end, false)?;
                    self.pushed_stack.push(pushed);
                }
                Ok(Event::Empty(element)) => {
                    let end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
                    let name = element.name().as_ref().to_string();
                    let attrs = raw_attrs(&element)?;
                    self.open_scope(&attrs);
                    self.start_tag(&name, &attrs, end, true)?;
                    self.end_tag(&name);
                    self.close_scope();
                }
                Ok(Event::End(element)) => {
                    let name = element.name().as_ref().to_string();
                    self.end_tag(&name);
                    if self.skip_depth > 0 {
                        self.skip_depth -= 1;
                    }
                    let _ = self.pushed_stack.pop();
                    self.close_scope();
                }
                Ok(
                    Event::Text(_)
                    | Event::CData(_)
                    | Event::Comment(_)
                    | Event::PI(_)
                    | Event::DocType(_)
                    | Event::Decl(_)
                    | Event::GeneralRef(_),
                ) => {}
                Err(error) => {
                    let end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
                    let (line, col) = self.position(end);
                    return Err(FxgError::new(line, col, format!("fxg xml: {error}")));
                }
                Ok(Event::Eof) => break,
            }
            buf.clear();
        }
        if !self.root_seen {
            return Err(FxgError::new(1, 1, "empty FXG document".to_string()));
        }
        let version = self.file_version_str();
        Ok(FxgValidation {
            version,
            warnings: std::mem::take(&mut self.warnings),
        })
    }

    /// Push namespace declarations (`xmlns` / `xmlns:prefix`) for one tag.
    fn open_scope(&mut self, attrs: &[RawAttr]) {
        let mut frame = Vec::new();
        for attr in attrs {
            if attr.qualified == "xmlns" {
                frame.push((None, attr.value.clone()));
            } else if let Some(prefix) = attr.qualified.strip_prefix("xmlns:") {
                frame.push((Some(prefix.to_string()), attr.value.clone()));
            }
        }
        self.scopes.push(frame);
    }

    fn close_scope(&mut self) {
        if self.scopes.len() > 1 {
            self.scopes.pop();
        }
    }

    /// XML depth of the innermost open element (1 = root).
    fn xml_depth(&self) -> u32 {
        u32::try_from(self.scopes.len().saturating_sub(1)).unwrap_or(u32::MAX)
    }

    /// End-element `Private` arm (`FXGSAXScanner.java:353,576-581`).
    fn end_tag(&mut self, qualified: &str) {
        let (uri, local) = self.resolve(qualified);
        if uri == FXG_NAMESPACE {
            let depth = self.xml_depth();
            self.private.end(&local, depth);
        }
    }

    /// Participates in validation (no/FXG/Apache-Flex ns; `xmlns` never).
    fn keep_attr(&self, attr: &RawAttr) -> Option<(String, String)> {
        if attr.qualified == "xmlns" || attr.qualified.starts_with("xmlns:") {
            return None;
        }
        let (uri, local) = self.resolve(&attr.qualified);
        if uri.is_empty() || uri == FXG_NAMESPACE || uri == APACHE_FLEX_NAMESPACE {
            Some((uri, local))
        } else {
            None
        }
    }

    /// True iff the element pushed a Java node (`FXGSAXScanner.java:311`).
    #[expect(
        clippy::too_many_lines,
        reason = "one Java-ordered start-tag walk: Private validation, vocabulary, drift, attrs"
    )]
    fn start_tag(
        &mut self,
        qualified: &str,
        attrs: &[RawAttr],
        end: usize,
        empty: bool,
    ) -> Result<bool, FxgError> {
        let (line, col) = self.position(end);
        let (uri, local) = self.resolve(qualified);
        // `validatePrivateElement` runs before skip/root returns (`:157`).
        if uri == FXG_NAMESPACE {
            let stack_size = self.pushed_stack.iter().filter(|&&p| p).count();
            self.private.start(&local, stack_size, line, col)?;
        }
        // Accepted `Private` skips wholesale (unknown counting intact).
        if local == "Private" && uri == FXG_NAMESPACE {
            if !empty {
                self.private.open(self.xml_depth());
                if self.skip_depth == 0 {
                    self.skip_depth = 1;
                }
            }
            return Ok(false);
        }
        if self.skip_depth > 0 {
            if !empty {
                self.skip_depth += 1;
            }
            return Ok(false);
        }
        if !self.root_seen {
            self.root_seen = true;
            if local != "Graphic" || uri != FXG_NAMESPACE {
                return Err(FxgError::new(
                    line,
                    col,
                    "<Graphic> must be the root node of an FXG document.".to_string(),
                ));
            }
            self.open_graphic(attrs, line, col)?;
            return Ok(true);
        }
        // Definition refs resolve via definitions seen so far (FXG ns only).
        let rule: Option<(ElementRule, String)> = if uri == FXG_NAMESPACE {
            match rule_for(&local, self.vocab_major) {
                Some(rule) => Some((rule, local.clone())),
                None if self.definitions.contains(&local) => {
                    Some((ElementRule::Attrs(PLACE_ATTRS), "PlaceObject".to_string()))
                }
                None => None,
            }
        } else {
            None
        };
        let Some((rule, node_name)) = rule else {
            if self.version_greater {
                // Newer documents warn and skip unknown elements.
                if !empty {
                    self.skip_depth = 1;
                }
                let version = self.file_version_str();
                self.warnings.push(FxgWarning {
                    line,
                    col,
                    message: format!("Unknown element '{local}' in FXG version '{version}'."),
                });
                return Ok(false);
            }
            let version = self.file_version_str();
            return Err(FxgError::new(
                line,
                col,
                format!("Element name '{local}' is unknown in FXG Version '{version}'."),
            ));
        };
        if local == "Definition" && uri == FXG_NAMESPACE {
            let names: Vec<String> = attrs
                .iter()
                .filter(|a| self.keep_attr(a).is_some_and(|(_, n)| n == "name"))
                .map(|a| a.value.clone())
                .collect();
            self.definitions.extend(names);
        }
        let allowed: &[&str] = match rule {
            ElementRule::Graphic => GRAPHIC_ATTRS,
            ElementRule::Attrs(list) => list,
            ElementRule::Bare => &[],
        };
        let mut group_grid = super::validate::GroupGridState::default();
        for attr in attrs {
            let Some((_, name)) = self.keep_attr(attr) else {
                continue;
            };
            if !allowed.contains(&name.as_str()) {
                if self.version_greater {
                    self.warnings.push(FxgWarning {
                        line,
                        col,
                        message: format!("Unknown attribute '{name}' for node '{node_name}'."),
                    });
                    continue;
                }
                return Err(FxgError::new(
                    line,
                    col,
                    format!("Attribute '{name}' not supported by node '{node_name}'."),
                ));
            }
            // Java parses values in this same step: bad value throws here.
            let kind = super::values::kind_for(&node_name, &name);
            super::values::check(
                kind,
                &name,
                &attr.value,
                line,
                col,
                self.version_greater,
                self.vocab_major,
            )?;
            group_grid.attr(&node_name, &name, line, col)?;
        }
        Ok(true)
    }

    /// Validate the `Graphic` root: required version plus drift handling.
    fn open_graphic(&mut self, attrs: &[RawAttr], line: u32, col: u32) -> Result<(), FxgError> {
        let version = attrs
            .iter()
            .find(|a| self.keep_attr(a).is_some_and(|(_, n)| n == "version"))
            .map(|a| a.value.clone());
        let Some(version) = version else {
            return Err(FxgError::new(
                line,
                col,
                "Missing version attribute in <Graphic>.".to_string(),
            ));
        };
        let (major, minor) = parse_version(&version);
        self.file_version = Some((version.clone(), major, minor));
        // Major mismatch: 1.0 → v1 handler; newer majors warn + continue.
        if major == 1 {
            self.vocab_major = 1;
            self.version_greater = false;
        } else if major == 2 {
            self.vocab_major = 2;
            self.version_greater = minor > 0;
        } else {
            self.vocab_major = 2;
            self.version_greater = (major, minor) > (2, 0);
            self.warnings.push(FxgWarning {
                line,
                col,
                message: "Major version of this FXG file is greater than major version supported by this compiler.".to_string(),
            });
        }
        for attr in attrs {
            let Some((_, name)) = self.keep_attr(attr) else {
                continue;
            };
            if !GRAPHIC_ATTRS.contains(&name.as_str()) {
                if self.version_greater {
                    self.warnings.push(FxgWarning {
                        line,
                        col,
                        message: format!("Unknown attribute '{name}' for node 'Graphic'."),
                    });
                    continue;
                }
                return Err(FxgError::new(
                    line,
                    col,
                    format!("Attribute '{name}' not supported by node 'Graphic'."),
                ));
            }
            let kind = super::values::kind_for("Graphic", &name);
            super::values::check(
                kind,
                &name,
                &attr.value,
                line,
                col,
                self.version_greater,
                self.vocab_major,
            )?;
        }
        Ok(())
    }
}

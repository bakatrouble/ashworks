//! FXG start-tag scanner: the validating walk over one document.
//!
//! Split from [`validate`](super::validate) for the layout cap: the
//! [`Validator`] owns positions, namespace scopes, the vocabulary dispatch
//! and drift warnings; the public error types stay in `validate`.

use quick_xml::events::Event;
use quick_xml::Reader;

use super::attrs::{GRAPHIC_ATTRS, PLACE_ATTRS};
use super::validate::{parse_version, raw_attrs, FxgError, FxgValidation, FxgWarning, RawAttr};
use super::vocab::{rule_for, ElementRule};

const FXG_NAMESPACE: &str = "http://ns.adobe.com/fxg/2008";
const APACHE_FLEX_NAMESPACE: &str = "http://ns.apache.org/flex/2012";

pub(crate) struct Validator<'a> {
    text: &'a str,
    line_starts: Vec<usize>,
    /// Namespace scope stack: each frame maps prefixes to URIs.
    scopes: Vec<Vec<(Option<String>, String)>>,
    root_seen: bool,
    /// File version string plus major/minor pair.
    file_version: Option<(String, u32, u32)>,
    /// Vocabulary major in force (1 or 2).
    vocab_major: u32,
    /// Newer than the compiler: unknown elements/attributes warn.
    version_greater: bool,
    /// `Definition` names registered so far (single pass, like the
    /// scanner's library accumulation).
    definitions: Vec<String>,
    /// Depth of skipped subtrees (`Private`, newer-version unknowns).
    skip_depth: u32,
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
            warnings: Vec::new(),
        }
    }

    /// 1-based `(line, col)` for a byte offset just past a start tag
    /// (the SAX locator position at `startElement` time).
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

    /// Resolve a qualified name against the scope stack.
    fn resolve(&self, qualified: &str) -> (String, String) {
        let (prefix, local) = match qualified.split_once(':') {
            Some((prefix, local)) => (Some(prefix), local),
            None => (None, qualified),
        };
        for scope in self.scopes.iter().rev() {
            for (declared, uri) in scope {
                if declared.as_deref() == prefix {
                    return (uri.clone(), local.to_string());
                }
            }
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
                    self.start_tag(&name, &attrs, end, false)?;
                }
                Ok(Event::Empty(element)) => {
                    let end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
                    let name = element.name().as_ref().to_string();
                    let attrs = raw_attrs(&element)?;
                    self.open_scope(&attrs);
                    self.start_tag(&name, &attrs, end, true)?;
                    self.close_scope();
                }
                Ok(Event::End(element)) => {
                    if self.skip_depth > 0 {
                        self.skip_depth -= 1;
                    }
                    let _ = element;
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
        let version = self
            .file_version
            .clone()
            .map_or_else(|| "2.0".to_string(), |(version, _, _)| version);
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

    /// Whether this attribute participates in validation (no namespace,
    /// FXG namespace, or Apache Flex namespace; design namespaces and
    /// `xmlns` declarations never do).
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

    fn start_tag(
        &mut self,
        qualified: &str,
        attrs: &[RawAttr],
        end: usize,
        empty: bool,
    ) -> Result<(), FxgError> {
        let (line, col) = self.position(end);
        if self.skip_depth > 0 {
            if !empty {
                self.skip_depth += 1;
            }
            return Ok(());
        }
        let (uri, local) = self.resolve(qualified);
        if !self.root_seen {
            self.root_seen = true;
            if local != "Graphic" || uri != FXG_NAMESPACE {
                return Err(FxgError::new(
                    line,
                    col,
                    "<Graphic> must be the root node of an FXG document.".to_string(),
                ));
            }
            return self.open_graphic(attrs, line, col);
        }
        // `Private` subtrees are skipped, never validated.
        if local == "Private" && uri == FXG_NAMESPACE {
            if !empty {
                self.skip_depth = 1;
            }
            return Ok(());
        }
        // Definition references resolve through the definitions seen so far
        // (only inside the FXG namespace, like `getDefinitionInstance`).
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
                let version = self
                    .file_version
                    .clone()
                    .map_or_else(|| "2.0".to_string(), |(version, _, _)| version);
                self.warnings.push(FxgWarning {
                    line,
                    col,
                    message: format!("Unknown element '{local}' in FXG version '{version}'."),
                });
                return Ok(());
            }
            let version = self
                .file_version
                .clone()
                .map_or_else(|| "2.0".to_string(), |(version, _, _)| version);
            return Err(FxgError::new(
                line,
                col,
                format!("Element name '{local}' is unknown in FXG Version '{version}'."),
            ));
        };
        if local == "Definition" && uri == FXG_NAMESPACE {
            for attr in attrs {
                if let Some((_, name)) = self.keep_attr(attr) {
                    if name == "name" {
                        self.definitions.push(attr.value.clone());
                    }
                }
            }
        }
        let allowed: &[&str] = match rule {
            ElementRule::Graphic => GRAPHIC_ATTRS,
            ElementRule::Attrs(list) => list,
            ElementRule::Bare => &[],
        };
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
        }
        Ok(())
    }

    /// Validate the `Graphic` root: required version plus drift handling.
    fn open_graphic(&mut self, attrs: &[RawAttr], line: u32, col: u32) -> Result<(), FxgError> {
        let mut version: Option<String> = None;
        for attr in attrs {
            if let Some((_, name)) = self.keep_attr(attr) {
                if name == "version" {
                    version = Some(attr.value.clone());
                }
            }
        }
        let Some(version) = version else {
            return Err(FxgError::new(
                line,
                col,
                "Missing version attribute in <Graphic>.".to_string(),
            ));
        };
        let (major, minor) = parse_version(&version);
        self.file_version = Some((version.clone(), major, minor));
        // Major mismatch: 1.0 switches to the 1.0 handler, newer majors
        // warn and continue with the latest handler.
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
        }
        Ok(())
    }
}

//! `FileConfigurator.load` port: SAX-style walk of a
//! `flex-config` document into the buffer (`Handler`
//! start/end-element state machine). Error lines are the SAX
//! locator lines (element-start for start errors, element-end
//! for var completion).

use std::path::Path;

use quick_xml::Reader;
use quick_xml::errors::IllFormedError;
use quick_xml::events::{BytesStart, Event};

mod handlers;

use super::{Buffer, ConfigError, unalias};

struct Frame {
    base: String,
    var: Option<String>,
    var_arg_count: i32,
    append: bool,
    /// `(item name, trimmed text value, end line)`
    arg_list: Vec<(Option<String>, String, i32)>,
    item: Option<String>,
    ignore: bool,
}

impl Frame {
    fn new(base: &str) -> Self {
        Frame {
            base: base.to_string(),
            var: None,
            var_arg_count: -2,
            append: false,
            arg_list: Vec::new(),
            item: None,
            ignore: false,
        }
    }
}

/// `FileConfigurator.load(buffer, stream, path, context,
/// "flex-config", false)` plus the `LoadingConfiguration`
/// stdout line. `path` is the canonical config-file path (the
/// error `source`); `context` its parent directory, used to
/// resolve relative values at commit.
pub fn load_config_file(
    buf: &mut Buffer,
    text: &str,
    path: &str,
    context: Option<&str>,
    out: &mut dyn std::fmt::Write,
) -> Result<(), ConfigError> {
    let _ = writeln!(out, "Loading configuration file {path}");
    let mut loader = Loader {
        source: path.to_string(),
        context: context.map(ToString::to_string),
        root: "flex-config".to_string(),
        pending_text: String::new(),
    };
    loader.load(buf, text)
}

struct Loader {
    source: String,
    context: Option<String>,
    root: String,
    pending_text: String,
}

fn line_col_at(text: &str, offset: usize) -> (i32, i32) {
    let bytes = text.as_bytes();
    let upto = offset.min(bytes.len());
    let mut line = 1i32;
    let mut line_start = 0usize;
    for (i, &b) in bytes[..upto].iter().enumerate() {
        if b == b'\n' {
            line += 1;
            line_start = i + 1;
        }
    }
    (line, i32::try_from(upto - line_start + 1).unwrap_or(1))
}

fn line_text_at(text: &str, line: i32) -> String {
    if line < 1 {
        return String::new();
    }
    text.lines()
        .nth(usize::try_from(line - 1).unwrap_or(usize::MAX))
        .map_or_else(String::new, ToString::to_string)
}

impl Loader {
    fn other_throwable(&self, detail: &str, line: i32) -> ConfigError {
        ConfigError::at(
            &self.source,
            line,
            format!("exception '{detail}' while setting variable ''"),
        )
    }

    fn load(&mut self, buf: &mut Buffer, text: &str) -> Result<(), ConfigError> {
        if text.trim().is_empty() {
            return Err(
                self.other_throwable("org.xml.sax.SAXParseException; Premature end of file.", -1)
            );
        }
        let mut reader = Reader::from_str(text);
        reader.config_mut().trim_text(false);
        reader.config_mut().check_end_names = true;
        let mut stack: Vec<Frame> = Vec::new();
        let mut saw_root = false;
        let mut offset: usize;
        loop {
            offset = usize::try_from(reader.buffer_position()).unwrap_or(0);
            match reader.read_event() {
                Ok(Event::Start(e)) => {
                    saw_root = true;
                    let (line, _) = line_col_at(text, offset);
                    self.start_element(buf, &mut stack, &e, line)?;
                }
                Ok(Event::Empty(e)) => {
                    saw_root = true;
                    let (line, _) = line_col_at(text, offset);
                    self.start_element(buf, &mut stack, &e, line)?;
                    let name = local_tag(&e);
                    self.end_element(buf, &mut stack, &name, line)?;
                }
                Ok(Event::End(e)) => {
                    let (line, _) = line_col_at(text, offset);
                    let name = e.name().as_ref().to_string();
                    self.end_element(buf, &mut stack, &name, line)?;
                }
                Ok(Event::Text(e)) => {
                    let t = e
                        .xml_content(quick_xml::XmlVersion::Implicit1_0)
                        .into_owned();
                    self.pending_text
                        .push_str(t.trim_matches(|c: char| c <= ' '));
                }
                Ok(Event::CData(e)) => {
                    let t = e.as_ref().to_string();
                    self.pending_text
                        .push_str(t.trim_matches(|c: char| c <= ' '));
                }
                Ok(Event::Eof) => break,
                Ok(_) => {}
                Err(e) => {
                    return Err(self.map_xml_error(&e, offset, text));
                }
            }
        }
        if !saw_root {
            return Err(
                self.other_throwable("org.xml.sax.SAXParseException; Premature end of file.", -1)
            );
        }
        if stack.len() > 1 || stack.iter().any(|f| f.var.is_some() || f.item.is_some()) {
            let (line, col) = line_col_at(text, text.len());
            return Err(self.other_throwable(
                &format!(
                    "org.xml.sax.SAXParseException; lineNumber: {line}; columnNumber: {col}; XML document structures must start and end within the same entity."
                ),
                line,
            ));
        }
        Ok(())
    }

    fn map_xml_error(&self, e: &quick_xml::Error, pos: usize, text: &str) -> ConfigError {
        let (line, col) = line_col_at(text, pos);
        let detail = match e {
            quick_xml::Error::IllFormed(IllFormedError::MismatchedEndTag { expected, found }) => {
                format!(
                    "org.xml.sax.SAXParseException; lineNumber: {line}; columnNumber: {col}; The element type \"{found}\" must be ended by the matching end-tag \"</{expected}>\"."
                )
            }
            quick_xml::Error::IllFormed(IllFormedError::UnmatchedEndTag(found)) => {
                format!(
                    "org.xml.sax.SAXParseException; lineNumber: {line}; columnNumber: {col}; The element type \"{found}\" must be ended by the matching end-tag \"</{found}>\"."
                )
            }
            other => format!(
                "org.xml.sax.SAXParseException; lineNumber: {line}; columnNumber: {col}; {other}"
            ),
        };
        self.other_throwable(&detail, line)
    }
}
fn canonical_name(fullname: &str) -> String {
    unalias(fullname).to_string()
}

fn local_tag(e: &BytesStart<'_>) -> String {
    e.name().as_ref().to_string()
}

fn attr_value(e: &BytesStart<'_>, wanted: &str) -> Option<String> {
    for a in e.attributes().flatten() {
        if a.key.as_ref() == wanted {
            return Some(
                a.normalized_value(quick_xml::XmlVersion::Implicit1_0)
                    .map_or_else(|_| String::new(), std::borrow::Cow::into_owned),
            );
        }
    }
    None
}

/// `FileConfigurator.getFilePath(path, contextPath)`: absolute
/// paths stay; when a context exists and the path is not an
/// existing absolute file, join context + path.
fn get_file_path(path: &str, context: Option<&str>) -> String {
    let p = Path::new(path);
    if let Some(ctx) = context
        && !(p.is_absolute() && p.exists())
    {
        return Path::new(ctx).join(p).to_string_lossy().into_owned();
    }
    if p.is_absolute() {
        path.to_string()
    } else {
        match std::env::current_dir() {
            Ok(cwd) => cwd.join(p).to_string_lossy().into_owned(),
            Err(_) => path.to_string(),
        }
    }
}

/// Excerpt line for a config error (`ConsoleLogger` reads the
/// source file's line text).
#[must_use]
pub fn excerpt_line(source: &str, line: i32) -> String {
    if line < 1 {
        return String::new();
    }
    match std::fs::read(source) {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes);
            line_text_at(&text, line)
        }
        Err(_) => String::new(),
    }
}

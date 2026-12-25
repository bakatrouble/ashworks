use std::collections::HashMap;
use std::path::Path;

use ash_config::compat::CompatError;
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};

/// Typed block for a config-layer reference line
/// (`{source}: Error: {message}`, no trailing newline; callers print
/// with `writeln!`).
#[must_use]
pub(crate) fn compat_error_block(err: &CompatError) -> DiagnosticBlock {
    DiagnosticBlock::file_line(&err.source, ReportedSeverity::Error, &err.message)
        .with_code(ReportedCode::Config)
}

/// Emit compat error blocks (`{source}: Error: {message}` lines) and
/// collect their typed records.
pub(crate) fn emit_compat_errors(
    errors: &[CompatError],
    stderr: &mut dyn std::fmt::Write,
    records: Option<&super::driver_typed::DiagnosticCollector>,
) {
    for err in errors {
        let block = compat_error_block(err);
        let _ = writeln!(stderr, "{}", block.render());
        super::driver_typed::collect_block(records, &block);
    }
}

// ---------------------------------------------------------------------------
// Single-file compile pipeline
// ---------------------------------------------------------------------------

/// MIME dispatch for the file-spec extension. Returns `None` for the kinds
/// the reference rejects (`Error: Unsupported file type`, exit 1): `.fxg`,
/// bare `.xml`, ant `build.xml`, `*-config.xml`, and anything non-compilable.
pub(crate) fn mime_for_target(target: &str) -> Option<&'static str> {
    match Path::new(target)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("as") => Some(ash_resolve::mime::AS),
        Some("mxml") => Some(ash_resolve::mime::MXML),
        Some("css") => Some(ash_resolve::mime::CSS),
        _ => None,
    }
}

/// Hand-rolled `package a.b.C {` probe over ActionScript source (comment-
/// and string-aware). Approximates the `PackageInfo` the driver would
/// otherwise read off the parsed tree; avoids a second parse just for the
/// source-path rule.
pub(crate) enum PackageProbe {
    /// `package a.b {` (empty string = top-level `package {`).
    Package(String),
    /// Unparseable header (the driver will report the real syntax error).
    Unknown,
}

pub(crate) fn as_package_of(text: &str) -> PackageProbe {
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut line_comment = false;
    let mut block_comment = false;
    let mut string: Option<u8> = None;
    let is_ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'$';
    while i < bytes.len() {
        let b = bytes[i];
        if line_comment {
            if b == b'\n' {
                line_comment = false;
            }
            i += 1;
            continue;
        }
        if block_comment {
            if b == b'*' && bytes.get(i + 1) == Some(&b'/') {
                block_comment = false;
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        if let Some(q) = string {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q {
                string = None;
            }
            i += 1;
            continue;
        }
        if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            line_comment = true;
            i += 2;
            continue;
        }
        if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            block_comment = true;
            i += 2;
            continue;
        }
        if b == b'"' || b == b'\'' {
            string = Some(b);
            i += 1;
            continue;
        }
        if (b == b'p' && text[i..].starts_with("package"))
            && (i == 0 || !is_ident(bytes[i - 1]))
            && text[i + 7..]
                .chars()
                .next()
                .is_none_or(|c| u8::try_from(c).ok().is_none_or(|b| !is_ident(b)))
        {
            // Read the dotted package name up to `{` or `;`.
            let mut j = i + 7;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            let start = j;
            while j < bytes.len()
                && (bytes[j].is_ascii_alphanumeric()
                    || bytes[j] == b'_'
                    || bytes[j] == b'$'
                    || bytes[j] == b'.')
            {
                j += 1;
            }
            return PackageProbe::Package(text[start..j].to_string());
        }
        i += 1;
    }
    PackageProbe::Unknown
}

/// Framework namespace URIs whose component tags resolve through the SWC
/// libpath (no source staging needed). Any other `prefix:Name` element is a
/// custom component the single-file pipeline cannot stage — reported in the
/// reference's `Type was not found` shape.
const FRAMEWORK_URIS: &[&str] = &[
    "ns.adobe.com/mxml/2009",
    "library://ns.adobe.com/flex/spark",
    "library://ns.adobe.com/flex/mx",
    "www.adobe.com/2006/mxml",
];

/// Scan MXML text for custom-namespace component uses (`<comps:Foo>`) and
/// report each use site the reference cannot resolve either. Returns
/// `(error-count, lines)`; empty when every component prefix maps to a
/// framework URI.
pub(crate) fn mxml_unknown_types(
    target: &str,
    text: &str,
    resolves: &dyn Fn(&str, &str) -> bool,
) -> Vec<DiagnosticBlock> {
    let mut prefixes: HashMap<String, String> = HashMap::new();
    for line in text.lines() {
        let mut rest = line;
        while let Some(at) = rest.find("xmlns:") {
            let after = &rest[at + 6..];
            let end = after
                .find(|c: char| !c.is_alphanumeric() && c != '_' && c != '.' && c != '-')
                .unwrap_or(after.len());
            let prefix = &after[..end];
            let mut uri = "";
            if let Some(eq) = after[end..].find('=') {
                let val = after[end + eq + 1..].trim_start();
                if let Some(q) = val.chars().next()
                    && (q == '"' || q == '\'')
                    && let Some(close) = val[1..].find(q)
                {
                    uri = &val[1..=close];
                }
            }
            if !prefix.is_empty() {
                prefixes.insert(prefix.to_string(), uri.to_string());
            }
            rest = &after[end..];
        }
    }
    let mut errors = Vec::new();
    // Source lines for excerpts (the reference prints the offending line
    // under each error; `str::lines` also strips the SDK's CRLF like the
    // reference rendering does).
    let lines: Vec<&str> = text.lines().collect();
    for (lineno, line) in text.lines().enumerate() {
        let mut rest = line;
        while let Some(at) = rest.find('<') {
            let after = &rest[at + 1..];
            if after.starts_with('/') || after.starts_with('!') || after.starts_with('?') {
                rest = after;
                continue;
            }
            let end = after
                .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
                .unwrap_or(after.len());
            let tag = &after[..end];
            if let Some(colon) = tag.find(':') {
                let (prefix, name) = (&tag[..colon], &tag[colon + 1..]);
                let uri = prefixes.get(prefix).map_or("", String::as_str);
                let known = FRAMEWORK_URIS.iter().any(|base| uri.contains(base));
                if !known && !name.is_empty() && name != "prefix" && !resolves(uri, name) {
                    // Reference case split: an UpperCamel tag is a type
                    // reference (`Type was not found...` + excerpt), a
                    // lowercase tag is a same-stage file implementation
                    // (`Could not resolve <p:n> to a component
                    // implementation.`, no excerpt).
                    if name.chars().next().is_some_and(char::is_uppercase) {
                        errors.push(
                            DiagnosticBlock::error_line(
                                target,
                                i32::try_from(lineno + 1).unwrap_or(i32::MAX),
                                format!(
                                    "Type was not found or was not a compile-time constant: {name}."
                                ),
                                &lines,
                            )
                            .with_code(ReportedCode::MxmlValidation),
                        );
                    } else {
                        errors.push(
                            DiagnosticBlock::file_error(
                                target,
                                format!(
                                    "Could not resolve <{prefix}:{name}> to a component implementation."
                                ),
                            )
                            .with_code(ReportedCode::MxmlValidation),
                        );
                    }
                }
            }
            rest = after;
        }
    }
    errors
}

/// Extract the component name from a
/// `cannot resolve component type for <prefix:Name>` driver failure.
pub(crate) fn component_type_name(message: &str) -> Option<String> {
    let start = message.find("cannot resolve component type for <")?;
    let after = &message[start + "cannot resolve component type for <".len()..];
    let end = after.find('>')?;
    let tag = &after[..end];
    Some(tag.rsplit(':').next().unwrap_or(tag).to_string())
}

/// Slice a `flex-mxml` base-class rejection out of a wrapped driver message
/// (`Generate failed for …: Unable to locate …`). Returns the reference
/// text starting at `Unable`, or `None` when the message is unrelated.
pub(crate) fn base_class_error(message: &str) -> Option<&str> {
    message
        .find("Unable to locate specified base class")
        .map(|at| &message[at..])
}

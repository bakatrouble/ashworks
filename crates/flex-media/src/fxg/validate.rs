//! Java-fidelity FXG validation (`FXGSAXScanner` subset): public error
//! types plus the entry point. The validating walk lives in
//! [`scan`](super::scan).

use quick_xml::events::BytesStart;

use super::scan::Validator;

/// One FXG validation failure: 1-based position plus the localized
/// `FXGException` message (the adapter prefixes `FXG parse exception: `).
/// Display is the message alone, matching the adapter's formatting.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct FxgError {
    pub line: u32,
    pub col: u32,
    pub message: String,
}

/// One FXG validation warning (version drift only).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FxgWarning {
    pub line: u32,
    pub col: u32,
    pub message: String,
}

/// Successful validation: the file version plus drift warnings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FxgValidation {
    pub version: String,
    pub warnings: Vec<FxgWarning>,
}

/// Validate one FXG document with Java positions and messages.
pub fn validate_fxg(bytes: &[u8]) -> Result<FxgValidation, FxgError> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| FxgError::new(1, 1, "fxg must be UTF-8".to_string()))?;
    Validator::new(text).run()
}

impl FxgError {
    pub(crate) fn new(line: u32, col: u32, message: String) -> Self {
        FxgError { line, col, message }
    }
}

/// One raw attribute: qualified name plus unescaped value.
pub(crate) struct RawAttr {
    pub(crate) qualified: String,
    pub(crate) value: String,
}

/// `(major, minor)` for `"M.m"` (anything else is `(0, 0)`).
pub(crate) fn parse_version(raw: &str) -> (u32, u32) {
    match raw.split_once('.') {
        Some((major, minor)) => (major.parse().unwrap_or(0), minor.parse().unwrap_or(0)),
        None => (raw.parse().unwrap_or(0), 0),
    }
}

/// Raw attributes with entity unescaping (mirrors the tree parser).
pub(crate) fn raw_attrs(element: &BytesStart<'_>) -> Result<Vec<RawAttr>, FxgError> {
    let mut out = Vec::new();
    for attr in element.attributes() {
        let attr = attr.map_err(|error| FxgError::new(1, 1, format!("fxg attr: {error}")))?;
        let qualified = attr.key.as_ref().to_string();
        let raw = attr.value.into_owned();
        let value = quick_xml::escape::unescape(&raw)
            .map_err(|error| FxgError::new(1, 1, format!("fxg attr escape: {error}")))?
            .into_owned();
        out.push(RawAttr { qualified, value });
    }
    Ok(out)
}

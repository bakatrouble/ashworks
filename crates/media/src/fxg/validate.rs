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

/// `FXGSAXScanner.validatePrivateElement` state
/// (`modules/fxgutils/.../sax/FXGSAXScanner.java:574-612`): `Private`
/// may appear once, as a direct `Graphic` child, and must be last
/// (a following `mask` is the one allowed exception). The validator
/// is invoked from `isSkippedElement` (`:451-467`) on every FXG
/// start/end element before skipped-subtree returns (`:157,353`).
#[derive(Debug, Default)]
pub(crate) struct PrivateState {
    seen: bool,
    in_mask_after: bool,
    /// XML depth of the open `Private` element (0 = not inside one);
    /// mirrors Java's `skippedElementCount > 0` for the `Private`
    /// skipped element.
    open_depth: u32,
}

impl PrivateState {
    /// Start-element arm (`:583-611`). `stack_size` is Java's node
    /// stack size before this element is pushed.
    pub(crate) fn start(
        &mut self,
        local: &str,
        stack_size: usize,
        line: u32,
        col: u32,
    ) -> Result<(), FxgError> {
        let in_skipped = self.open_depth > 0;
        if local == "Private" {
            if self.seen {
                // `PrivateElementMultipleOccurrences` (bundle `:69`).
                return Err(FxgError::new(
                    line,
                    col,
                    "Multiple occurrences of Private Element is not supported.".to_string(),
                ));
            }
            if !in_skipped && stack_size == 1 {
                self.seen = true;
                return Ok(());
            }
            // `PrivateElementNotChildOfGraphic` (bundle `:70`; the
            // bundle value retains its trailing space when loaded
            // through `java.util.Properties`).
            return Err(FxgError::new(
                line,
                col,
                "Private Element should be a child of Graphic element. ".to_string(),
            ));
        }
        if self.seen && !in_skipped {
            if local == "mask" && !self.in_mask_after {
                self.in_mask_after = true;
            } else if !self.in_mask_after {
                // `PrivateElementNotLast` (bundle `:71`, trailing
                // space retained as above).
                return Err(FxgError::new(
                    line,
                    col,
                    "Private Element needs to be the last child of Graphic element. ".to_string(),
                ));
            }
        }
        Ok(())
    }

    /// Record entry into an accepted `Private` subtree at `depth`.
    pub(crate) fn open(&mut self, depth: u32) {
        self.open_depth = depth;
    }

    /// End-element arm (`:576-581`): a `mask` end clears the
    /// after-Private mask flag; the matching `Private` end leaves
    /// the skipped subtree.
    pub(crate) fn end(&mut self, local: &str, depth: u32) {
        if local == "mask" && self.in_mask_after {
            self.in_mask_after = false;
        }
        if local == "Private" && depth == self.open_depth {
            self.open_depth = 0;
        }
    }
}

/// Per-element `Group` scale-grid/rotation state (Java
/// `GroupNode.setAttribute`, `GroupNode.java:160-163`): defining
/// a scale grid while `rotation` is set throws
/// `InvalidScaleGridRotationAttribute` (bundle `FXGException_en`
/// `:43`), checked per attribute in document order after that
/// attribute's value parse. Root `Graphic` has no such check.
#[derive(Debug, Default)]
pub(crate) struct GroupGridState {
    scale_grid: bool,
    rotation: bool,
}

impl GroupGridState {
    /// Feed one validated attribute of the current element.
    pub(crate) fn attr(
        &mut self,
        node_name: &str,
        name: &str,
        line: u32,
        col: u32,
    ) -> Result<(), FxgError> {
        if node_name == "Group" {
            self.scale_grid |= matches!(
                name,
                "scaleGridLeft" | "scaleGridTop" | "scaleGridRight" | "scaleGridBottom"
            );
            self.rotation |= name == "rotation";
            if self.scale_grid && self.rotation {
                return Err(FxgError::new(
                    line,
                    col,
                    "A Group that defines scale grid cannot specify rotation attribute."
                        .to_string(),
                ));
            }
        }
        Ok(())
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

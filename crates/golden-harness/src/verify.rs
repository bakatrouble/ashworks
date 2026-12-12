//! ABC verification over SWF bytes: extract every `DoAbc`/`DoAbc2`
//! unit, run [`abc::verify::verify_abc`] on it, and collect failures
//! keyed by (scope, case, unit, body, error kind) for allow-listing.
//!
//! Scopes distinguish port-produced SWFs (`"port"`, expected clean)
//! from blessed reference SWFs (`"blessed"`, asc header tolerances
//! allow-listed in `tests/fabricated/verify-allowlist.tsv`).

#![allow(
    clippy::cast_possible_truncation,
    reason = "SWF tag lengths/offsets are bounded by the in-memory body size"
)]

use abc::verify::VerifyError;

/// Stable kind name for a [`VerifyError`] variant (allow-list keys).
#[must_use]
pub fn kind_of(error: &VerifyError) -> &'static str {
    match error {
        VerifyError::Decode(_) => "Decode",
        VerifyError::InvalidMethodIndex { .. } => "InvalidMethodIndex",
        VerifyError::UnknownOpcode { .. } => "UnknownOpcode",
        VerifyError::TruncatedOperand { .. } => "TruncatedOperand",
        VerifyError::PoolIndexOutOfBounds { .. } => "PoolIndexOutOfBounds",
        VerifyError::MethodIndexOutOfBounds { .. } => "MethodIndexOutOfBounds",
        VerifyError::ClassIndexOutOfBounds { .. } => "ClassIndexOutOfBounds",
        VerifyError::LocalIndexOutOfBounds { .. } => "LocalIndexOutOfBounds",
        VerifyError::BranchTargetMisaligned { .. } => "BranchTargetMisaligned",
        VerifyError::LookupSwitchUnsorted { .. } => "LookupSwitchUnsorted",
        VerifyError::ExceptionRangeInvalid { .. } => "ExceptionRangeInvalid",
        VerifyError::ExceptionMisaligned { .. } => "ExceptionMisaligned",
        VerifyError::StackUnderflow { .. } => "StackUnderflow",
        VerifyError::StackOverflow { .. } => "StackOverflow",
        VerifyError::ExceptionIndexOutOfBounds { .. } => "ExceptionIndexOutOfBounds",
        VerifyError::MultinameKindMismatch { .. } => "MultinameKindMismatch",
        VerifyError::ScopeUnderflow { .. } => "ScopeUnderflow",
        VerifyError::ScopeOverflow { .. } => "ScopeOverflow",
        VerifyError::ReturnTypeMismatch { .. } => "ReturnTypeMismatch",
        VerifyError::FallsOffEnd { .. } => "FallsOffEnd",
    }
}

/// One failing body (or one undecodable unit, `body == None`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub scope: String,
    pub case: String,
    pub unit: String,
    pub body: Option<usize>,
    pub kind: &'static str,
    pub message: String,
}

impl Failure {
    /// Allow-list key: `(scope, case, unit, body, kind)`.
    #[must_use]
    pub fn key(&self) -> (String, String, String, Option<usize>, &'static str) {
        (
            self.scope.clone(),
            self.case.clone(),
            self.unit.clone(),
            self.body,
            self.kind,
        )
    }
}

/// One allow-list row from `verify-allowlist.tsv`. A field value of
/// `"*"` (or body `"*"`) matches anything (used for the linked
/// reference-framework `frame2` tolerance on the port side).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AllowEntry {
    pub scope: String,
    pub case: String,
    pub unit: String,
    pub body: Option<usize>,
    pub any_body: bool,
    pub kind: String,
}

impl AllowEntry {
    fn matches(&self, f: &Failure) -> bool {
        let field = |want: &str, got: &str| want == "*" || want == got;
        field(&self.scope, &f.scope)
            && field(&self.case, &f.case)
            && field(&self.unit, &f.unit)
            && (self.any_body || self.body == f.body)
            && field(&self.kind, f.kind)
    }
}

impl AllowEntry {
    #[must_use]
    pub fn key(&self) -> (String, String, String, Option<usize>, String) {
        (
            self.scope.clone(),
            self.case.clone(),
            self.unit.clone(),
            self.body,
            self.kind.clone(),
        )
    }
}

/// Parse allow-list TSV (`scope\tcase\tunit\tbody|-\tkind\treason...`;
/// `#` comments, blank lines and the header row are skipped).
#[must_use]
pub fn parse_allowlist(text: &str) -> Vec<AllowEntry> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("scope\t") {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 5 {
            continue;
        }
        let (body, any_body) = if cols[3] == "*" {
            (None, true)
        } else if cols[3] == "-" {
            (None, false)
        } else {
            (cols[3].parse::<usize>().ok(), false)
        };
        out.push(AllowEntry {
            scope: cols[0].to_string(),
            case: cols[1].to_string(),
            unit: cols[2].to_string(),
            body,
            any_body,
            kind: cols[4].to_string(),
        });
    }
    out
}

/// Failures not covered by the allow-list (new breakage).
#[must_use]
pub fn unlisted(failures: &[Failure], entries: &[AllowEntry]) -> Vec<Failure> {
    failures
        .iter()
        .filter(|f| !entries.iter().any(|e| e.matches(f)))
        .cloned()
        .collect()
}

/// Allow-list entries matching no failure (stale rows).
#[must_use]
pub fn stale(entries: &[AllowEntry], failures: &[Failure]) -> Vec<AllowEntry> {
    entries
        .iter()
        .filter(|e| !failures.iter().any(|f| e.matches(f)))
        .cloned()
        .collect()
}

/// Aggregate verification result for one SWF.
#[derive(Clone, Debug, Default)]
pub struct SwfVerify {
    pub units: usize,
    pub bodies: usize,
    pub failures: Vec<Failure>,
}

/// Verify one ABC payload (`data` is the unit body, header stripped).
pub fn verify_abc_bytes(scope: &str, case: &str, unit: &str, data: &[u8], out: &mut SwfVerify) {
    out.units += 1;
    match abc::verify::verify_abc(data) {
        Ok(report) => {
            out.bodies += report.bodies_checked;
            for f in &report.failures {
                out.failures.push(Failure {
                    scope: scope.to_string(),
                    case: case.to_string(),
                    unit: unit.to_string(),
                    body: Some(f.body),
                    kind: kind_of(&f.error),
                    message: f.error.to_string(),
                });
            }
        }
        Err(error) => out.failures.push(Failure {
            scope: scope.to_string(),
            case: case.to_string(),
            unit: unit.to_string(),
            body: None,
            kind: kind_of(&error),
            message: error.to_string(),
        }),
    }
}

fn decompressed_body(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.starts_with(b"FWS") {
        Some(bytes.get(8..)?.to_vec())
    } else {
        crate::inflate::swf_uncompressed(bytes)
    }
}

/// Strip a `DoAbc`/`DoAbc2` payload header (flags `u32` + name cstring);
/// returns `(unit name, abc bytes)`.
fn strip_unit_header<'a>(payload: &'a [u8], fallback: &str) -> (String, &'a [u8]) {
    if payload.len() < 4 {
        return (fallback.to_string(), payload);
    }
    let rest = &payload[4..];
    match rest.iter().position(|&b| b == 0) {
        Some(end) => (
            String::from_utf8_lossy(&rest[..end]).into_owned(),
            &rest[end + 1..],
        ),
        None => (fallback.to_string(), rest),
    }
}

/// Verify every ABC unit of one SWF byte stream. Empty or non-SWF
/// inputs (failed compiles that still wrote an `-output` file) count
/// as no units, not failures.
#[must_use]
pub fn verify_swf(scope: &str, case: &str, bytes: &[u8]) -> SwfVerify {
    let mut out = SwfVerify::default();
    if bytes.is_empty()
        || !(bytes.starts_with(b"FWS") || bytes.starts_with(b"CWS") || bytes.starts_with(b"ZWS"))
    {
        return out;
    }
    let Some(body) = decompressed_body(bytes) else {
        out.units += 1;
        out.failures.push(Failure {
            scope: scope.to_string(),
            case: case.to_string(),
            unit: String::new(),
            body: None,
            kind: "Decode",
            message: "SWF decompression failed (or ZWS unsupported)".to_string(),
        });
        return out;
    };
    if body.is_empty() {
        return out;
    }
    let nbits = u32::from(body[0] >> 3);
    let rect_bytes = (5 + 4 * nbits).div_ceil(8) as usize;
    let mut pos = rect_bytes + 4;
    while pos + 2 <= body.len() {
        let hdr = u16::from_le_bytes([body[pos], body[pos + 1]]);
        pos += 2;
        let code = u32::from(hdr >> 6);
        let mut length = (hdr & 0x3f) as usize;
        if length == 0x3f {
            if pos + 4 > body.len() {
                break;
            }
            length = u32::from_le_bytes([body[pos], body[pos + 1], body[pos + 2], body[pos + 3]])
                as usize;
            pos += 4;
        }
        let end = pos.saturating_add(length).min(body.len());
        if code == 72 || code == 82 {
            let fallback = if code == 72 { "DoAbc2" } else { "DoAbc" };
            let (unit, data) = strip_unit_header(&body[pos..end], fallback);
            verify_abc_bytes(scope, case, &unit, data, &mut out);
        }
        if code == 0 {
            break;
        }
        pos = end;
    }
    out
}

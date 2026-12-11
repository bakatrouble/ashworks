//! Semantic SWF divergence descriptions via `swf-inspect`.
//!
//! When a masked-payload hash (or tag fingerprint) already says the
//! SWFs differ, these helpers name the *first* semantic divergence:
//! tag index + code + field, and for `DoABC` the first differing
//! unit/body/method with byte offsets. Volatile fields are
//! canonicalized by `swf-inspect` the same way the harness masks
//! them (`ProductInfo` build/date, `Metadata` `<dc:date>`, ids).

use std::fmt::Write as _;

use swf_inspect::diff::{AbcUnitDiff, DiffReport, Divergence};

fn byte_text(byte: Option<u8>) -> String {
    byte.map_or_else(|| "-".to_owned(), |b| format!("0x{b:02x}"))
}

fn opt_u32(value: Option<u32>) -> String {
    value.map_or_else(|| "-".to_owned(), |v| v.to_string())
}

fn opt_usize(value: Option<usize>) -> String {
    value.map_or_else(|| "-".to_owned(), |v| v.to_string())
}

fn divergence_text(div: &Divergence) -> String {
    // Side a is blessed, side b is live (see `describe_swf_diff`).
    let mut text = format!(
        "{} field={} blessed={} live={}",
        div.location, div.field, div.a, div.b
    );
    if let (Some(code_a), Some(code_b)) = (div.code_a, div.code_b) {
        let _ = write!(
            text,
            " code_blessed={code_a}({}) code_live={code_b}({})",
            div.name_a, div.name_b
        );
    }
    if let Some(offset) = div.offset {
        let _ = write!(
            text,
            " offset={offset} blessed_byte={} live_byte={}",
            byte_text(div.byte_a),
            byte_text(div.byte_b)
        );
    }
    text
}

fn abc_text(report: &DiffReport) -> Option<String> {
    let unit = pick_unit(report)?;
    let mut text = match &unit.first_differing_body {
        Some(body) => {
            let mut text = format!(
                "abc unit={} body={} method={} name={}",
                unit.unit,
                body.index,
                opt_u32(body.method_a),
                body.name_a.as_deref().unwrap_or("-")
            );
            let _ = write!(
                text,
                " offset_in_body={} offset_in_abc_blessed={} offset_in_abc_live={} offset_in_code={} blessed_byte={} live_byte={}",
                body.offset_in_body,
                opt_usize(body.offset_in_abc_a),
                opt_usize(body.offset_in_abc_b),
                opt_usize(body.offset_in_code),
                byte_text(body.byte_a),
                byte_text(body.byte_b)
            );
            text
        }
        None => format!(
            "abc unit={} methods={} (ABC bytes differ outside method bodies)",
            unit.unit,
            unit.methods.len()
        ),
    };
    if let Some(error) = &unit.error_a {
        let _ = write!(text, " blessed_abc_error={error}");
    }
    if let Some(error) = &unit.error_b {
        let _ = write!(text, " live_abc_error={error}");
    }
    Some(text)
}

/// The ABC unit diff to headline: the one at the first tag
/// divergence when there is one, else the first differing unit.
fn pick_unit(report: &DiffReport) -> Option<&AbcUnitDiff> {
    if let Some(div) = &report.first_divergence {
        if let Some(index) = div.index {
            let hit = report
                .abc_diffs
                .iter()
                .find(|u| u.tag_index_a == Some(index) || u.tag_index_b == Some(index));
            if hit.is_some() {
                return hit;
            }
        }
    }
    report.abc_diffs.first()
}

/// Describe the first semantic divergence between `live` and
/// `blessed` SWF bytes, or `None` when either side does not parse.
/// Returns a "semantically equal …" note when the bytes differ only
/// in canonicalized volatile fields.
#[must_use]
pub fn describe_swf_diff(live: &[u8], blessed: &[u8]) -> Option<String> {
    let report = swf_inspect::diff_bytes(blessed, live).ok()?;
    if report.equal {
        return Some("semantically equal after volatile canonicalization".to_owned());
    }
    let mut parts: Vec<String> = Vec::new();
    if let Some(header) = &report.header_divergence {
        parts.push(divergence_text(header));
    }
    if let Some(first) = &report.first_divergence {
        parts.push(divergence_text(first));
    }
    if let Some(abc) = abc_text(&report) {
        parts.push(abc);
    }
    if parts.is_empty() {
        parts.push("differs (no first divergence recorded)".to_owned());
    }
    Some(parts.join("; "))
}

/// Describe one tag of a live SWF by index, for fingerprint-only
/// harnesses (the fabricated corpus stores tag names/sizes, not
/// blessed bytes, so no two-sided diff is possible there — this
/// pinpoints the live side of the first divergence instead).
#[must_use]
pub fn describe_live_tag(bytes: &[u8], index: usize) -> Option<String> {
    let swf = swf_inspect::parse_bytes(bytes).ok()?;
    let tag = swf.tags.get(index)?;
    let mut text = format!("code={}({}) length={}", tag.code, tag.name, tag.length);
    if !tag.detail.is_empty() {
        let _ = write!(text, " {}", tag.detail);
    }
    if let Some(abc) = &tag.abc {
        let _ = write!(
            text,
            " abc_unit={} bodies={} methods={}",
            abc.unit, abc.summary.body_count, abc.summary.method_count
        );
    }
    Some(text)
}

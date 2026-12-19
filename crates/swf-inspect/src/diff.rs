//! Semantic SWF diff: header fields (compression and file length
//! ignored), tag sequence under volatile-field canonicalization
//! (`ProductInfo` build/date, `Metadata` `<dc:date>`, `DebugId`,
//! `EnableDebugger`), and per-unit `DoABC` body comparison with
//! first-difference offsets and a per-method size table.

use std::fs;
use std::path::Path;

use crate::detail::VOLATILE_FIELD_KEYS;
use crate::error::Error;
use crate::model::{ParsedSwf, TagInfo};

pub use crate::abc_diff::{AbcUnitDiff, BodyDiff, MethodSizeRow};

use crate::abc_diff::{abc_unit_diffs, first_byte_diff};

/// One side of a diff (identity + header facts).
#[derive(Clone, Debug, PartialEq)]
pub struct SideInfo {
    /// Label shown in reports (file path, or empty for in-memory diffs).
    pub label: String,
    /// SWF version.
    pub version: u8,
    /// Compression name.
    pub compression: &'static str,
    /// Input length in bytes.
    pub file_length: usize,
    /// Declared uncompressed length from the file header.
    pub uncompressed_length: u32,
    /// Tag stream length (decompressed, movie header excluded).
    pub tag_stream_length: usize,
    /// Stage rectangle in twips `(x_min, y_min, x_max, y_max)`.
    pub stage_size: (i32, i32, i32, i32),
    /// Frame rate.
    pub frame_rate: f32,
    /// Frame count.
    pub num_frames: u16,
    /// Top-level tag count (including `End`).
    pub tag_count: usize,
}

impl SideInfo {
    fn from_swf(label: &str, swf: &ParsedSwf) -> Self {
        Self {
            label: label.to_owned(),
            version: swf.version,
            compression: swf.compression,
            file_length: swf.file_length,
            uncompressed_length: swf.uncompressed_length,
            tag_stream_length: swf.tag_stream_length,
            stage_size: swf.stage_size,
            frame_rate: swf.frame_rate,
            num_frames: swf.num_frames,
            tag_count: swf.tags.len(),
        }
    }
}

/// First divergence found (header or one tag).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Divergence {
    /// Tag index (`None` for a header divergence).
    pub index: Option<usize>,
    /// Location text: `header` or `tag[<i>]`.
    pub location: String,
    /// Tag code on side a (`None` for header / missing).
    pub code_a: Option<u16>,
    /// Tag code on side b.
    pub code_b: Option<u16>,
    /// Tag name on side a (empty when absent).
    pub name_a: String,
    /// Tag name on side b (empty when absent).
    pub name_b: String,
    /// Offending field (`tag_code`, `length`, `payload`, a tag field
    /// key, `tag_count`, or a header field name).
    pub field: String,
    /// Side-a rendering of the field.
    pub a: String,
    /// Side-b rendering of the field.
    pub b: String,
    /// First differing byte offset within the canonical payload
    /// (or within the ABC body — see `AbcUnitDiff`), when byte-level.
    pub offset: Option<usize>,
    /// Side-a byte at `offset`.
    pub byte_a: Option<u8>,
    /// Side-b byte at `offset`.
    pub byte_b: Option<u8>,
}

/// Full diff report.
#[derive(Clone, Debug, PartialEq)]
pub struct DiffReport {
    /// Side a facts.
    pub a: SideInfo,
    /// Side b facts.
    pub b: SideInfo,
    /// True when nothing differs outside canonicalized volatile fields.
    pub equal: bool,
    /// Header divergence, when present.
    pub header_divergence: Option<Divergence>,
    /// First tag-stream divergence, when present.
    pub first_divergence: Option<Divergence>,
    /// Human-readable notes for tags/fields that differed raw but
    /// canonicalized equal (e.g. `tag[4] ProductInfo volatile fields`).
    pub masked: Vec<String>,
    /// ABC units present on side a.
    pub abc_units_a: usize,
    /// ABC units present on side b.
    pub abc_units_b: usize,
    /// Per-unit ABC diffs for units that differ (or are unpaired).
    pub abc_diffs: Vec<AbcUnitDiff>,
}

/// Diff two parsed SWFs (labels empty; use [`diff_files`] for paths).
#[must_use]
pub fn diff_swfs(a: &ParsedSwf, b: &ParsedSwf) -> DiffReport {
    diff_labeled(a, b, "", "")
}

/// Diff two SWF byte strings.
pub fn diff_bytes(a: &[u8], b: &[u8]) -> Result<DiffReport, Error> {
    let parsed_a = crate::model::parse_bytes(a)?;
    let parsed_b = crate::model::parse_bytes(b)?;
    Ok(diff_swfs(&parsed_a, &parsed_b))
}

/// Diff two SWF files (labels are the paths as given).
pub fn diff_files(path_a: &Path, path_b: &Path) -> Result<DiffReport, Error> {
    let bytes_a = fs::read(path_a)?;
    let bytes_b = fs::read(path_b)?;
    let parsed_a = crate::model::parse_bytes(&bytes_a)?;
    let parsed_b = crate::model::parse_bytes(&bytes_b)?;
    Ok(diff_labeled(
        &parsed_a,
        &parsed_b,
        &path_a.to_string_lossy(),
        &path_b.to_string_lossy(),
    ))
}

fn diff_labeled(a: &ParsedSwf, b: &ParsedSwf, label_a: &str, label_b: &str) -> DiffReport {
    let header_divergence = header_diff(a, b);
    let (first_divergence, masked) = tag_diff(a, b);
    let abc_a = a.abc_units();
    let abc_b = b.abc_units();
    let abc_diffs = abc_unit_diffs(a, b);
    let equal = header_divergence.is_none()
        && first_divergence.is_none()
        && abc_diffs.iter().all(|d| d.equal)
        && abc_a.len() == abc_b.len();
    DiffReport {
        a: SideInfo::from_swf(label_a, a),
        b: SideInfo::from_swf(label_b, b),
        equal,
        header_divergence,
        first_divergence,
        masked,
        abc_units_a: abc_a.len(),
        abc_units_b: abc_b.len(),
        abc_diffs,
    }
}

fn header_diff(a: &ParsedSwf, b: &ParsedSwf) -> Option<Divergence> {
    let checks: Vec<(&str, String, String)> = vec![
        ("version", a.version.to_string(), b.version.to_string()),
        (
            "stage_size",
            format!("{:?}", a.stage_size),
            format!("{:?}", b.stage_size),
        ),
        (
            "frame_rate",
            a.frame_rate.to_string(),
            b.frame_rate.to_string(),
        ),
        (
            "num_frames",
            a.num_frames.to_string(),
            b.num_frames.to_string(),
        ),
    ];
    checks
        .into_iter()
        .find(|(_, x, y)| x != y)
        .map(|(field, x, y)| Divergence {
            index: None,
            location: "header".to_owned(),
            code_a: None,
            code_b: None,
            name_a: String::new(),
            name_b: String::new(),
            field: field.to_owned(),
            a: x,
            b: y,
            offset: None,
            byte_a: None,
            byte_b: None,
        })
}

fn tag_diff(a: &ParsedSwf, b: &ParsedSwf) -> (Option<Divergence>, Vec<String>) {
    let mut masked = Vec::new();
    let mut divergence = None;
    for (i, (ta, tb)) in a.tags.iter().zip(b.tags.iter()).enumerate() {
        if ta.payload != tb.payload && ta.canonical_payload == tb.canonical_payload {
            masked.push(format!("tag[{i}] {} volatile fields masked", ta.name));
        }
        if ta.code != tb.code {
            divergence = Some(Divergence {
                index: Some(i),
                location: format!("tag[{i}]"),
                code_a: Some(ta.code),
                code_b: Some(tb.code),
                name_a: ta.name.clone(),
                name_b: tb.name.clone(),
                field: "tag_code".to_owned(),
                a: ta.code.to_string(),
                b: tb.code.to_string(),
                offset: None,
                byte_a: None,
                byte_b: None,
            });
            break;
        }
        if ta.canonical_payload != tb.canonical_payload {
            // Field pinpointing only runs on a real (canonical)
            // difference: volatile-derived fields (e.g. Metadata
            // xml_len from a date text) must not preempt masking.
            divergence =
                Some(named_field_diff(ta, tb, i).unwrap_or_else(|| payload_divergence(ta, tb, i)));
            break;
        }
    }
    if divergence.is_none() && a.tags.len() != b.tags.len() {
        let i = a.tags.len().min(b.tags.len());
        let (code_a, name_a) = a
            .tags
            .get(i)
            .map_or((None, String::new()), |t| (Some(t.code), t.name.clone()));
        let (code_b, name_b) = b
            .tags
            .get(i)
            .map_or((None, String::new()), |t| (Some(t.code), t.name.clone()));
        divergence = Some(Divergence {
            index: Some(i),
            location: format!("tag[{i}]"),
            code_a,
            code_b,
            name_a: name_a.clone(),
            name_b: name_b.clone(),
            field: "tag_count".to_owned(),
            a: format!("{} tags, next: {}", a.tags.len(), name_a),
            b: format!("{} tags, next: {}", b.tags.len(), name_b),
            offset: None,
            byte_a: None,
            byte_b: None,
        });
    }
    (divergence, masked)
}

/// `DoAbc2` name/flags and generic field pinpointing (before payload).
fn named_field_diff(ta: &TagInfo, tb: &TagInfo, index: usize) -> Option<Divergence> {
    if ta.name == "DoAbc2" {
        for key in ["name", "flags"] {
            let (va, vb) = (ta.field(key), tb.field(key));
            if va != vb {
                return Some(field_divergence(
                    ta,
                    tb,
                    index,
                    key,
                    va.unwrap_or(""),
                    vb.unwrap_or(""),
                ));
            }
        }
        return None;
    }
    for ((ka, va), (kb, vb)) in ta.fields.iter().zip(tb.fields.iter()) {
        if ka == kb && va != vb && !VOLATILE_FIELD_KEYS.contains(&ka.as_str()) {
            return Some(field_divergence(ta, tb, index, ka, va, vb));
        }
        if ka != kb {
            break;
        }
    }
    None
}

fn field_divergence(
    ta: &TagInfo,
    tb: &TagInfo,
    index: usize,
    key: &str,
    va: &str,
    vb: &str,
) -> Divergence {
    Divergence {
        index: Some(index),
        location: format!("tag[{index}]"),
        code_a: Some(ta.code),
        code_b: Some(tb.code),
        name_a: ta.name.clone(),
        name_b: tb.name.clone(),
        field: key.to_owned(),
        a: va.to_owned(),
        b: vb.to_owned(),
        offset: None,
        byte_a: None,
        byte_b: None,
    }
}

fn payload_divergence(ta: &TagInfo, tb: &TagInfo, index: usize) -> Divergence {
    let offset = first_byte_diff(&ta.canonical_payload, &tb.canonical_payload);
    let (field, a_text, b_text) = if ta.length != tb.length
        && offset == Some(ta.canonical_payload.len().min(tb.canonical_payload.len()))
    {
        (
            "length".to_owned(),
            ta.length.to_string(),
            tb.length.to_string(),
        )
    } else {
        (
            "payload".to_owned(),
            byte_text(ta, &ta.canonical_payload, offset),
            byte_text(tb, &tb.canonical_payload, offset),
        )
    };
    Divergence {
        index: Some(index),
        location: format!("tag[{index}]"),
        code_a: Some(ta.code),
        code_b: Some(tb.code),
        name_a: ta.name.clone(),
        name_b: tb.name.clone(),
        field,
        a: a_text,
        b: b_text,
        offset,
        byte_a: offset.and_then(|o| ta.canonical_payload.get(o).copied()),
        byte_b: offset.and_then(|o| tb.canonical_payload.get(o).copied()),
    }
}

fn byte_text(_tag: &TagInfo, payload: &[u8], offset: Option<usize>) -> String {
    offset
        .and_then(|o| payload.get(o))
        .map_or_else(|| "<end>".to_owned(), |byte| format!("0x{byte:02x}"))
}

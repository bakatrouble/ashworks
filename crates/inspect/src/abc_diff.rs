//! Per-unit `DoABC` body comparison for [`crate::diff`]: paired ABC
//! units by ordinal, first differing body with byte offsets, and
//! the per-method size table rows.

use crate::model::ParsedSwf;

/// Shared first-difference index (or `Some(min_len)` on length
/// mismatch; `None` when identical).
pub(crate) fn first_byte_diff(a: &[u8], b: &[u8]) -> Option<usize> {
    a.iter()
        .zip(b.iter())
        .position(|(x, y)| x != y)
        .or_else(|| (a.len() != b.len()).then(|| a.len().min(b.len())))
}

/// First differing method body inside one ABC unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BodyDiff {
    /// Body index.
    pub index: usize,
    /// Stable key on side a (or b when a is missing).
    pub key: String,
    /// Method index on side a.
    pub method_a: Option<u32>,
    /// Method index on side b.
    pub method_b: Option<u32>,
    /// Method name on side a.
    pub name_a: Option<String>,
    /// Method name on side b.
    pub name_b: Option<String>,
    /// First differing byte offset within the body record.
    pub offset_in_body: usize,
    /// Absolute offset in side-a ABC payload.
    pub offset_in_abc_a: Option<usize>,
    /// Absolute offset in side-b ABC payload.
    pub offset_in_abc_b: Option<usize>,
    /// Offset within the bytecode (`code` field), when inside it.
    pub offset_in_code: Option<usize>,
    /// Side-a byte at the first difference.
    pub byte_a: Option<u8>,
    /// Side-b byte at the first difference.
    pub byte_b: Option<u8>,
}

/// One row of the per-method size table for an ABC unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MethodSizeRow {
    /// Body index.
    pub index: usize,
    /// Stable key (side a preferred).
    pub key: String,
    /// Method index on side a.
    pub method_a: Option<u32>,
    /// Method index on side b.
    pub method_b: Option<u32>,
    /// Method name on side a.
    pub name_a: Option<String>,
    /// Method name on side b.
    pub name_b: Option<String>,
    /// `code_len` on side a.
    pub code_len_a: Option<usize>,
    /// `code_len` on side b.
    pub code_len_b: Option<usize>,
    /// Total body record length on side a.
    pub total_len_a: Option<usize>,
    /// Total body record length on side b.
    pub total_len_b: Option<usize>,
    /// Whether the raw body bytes are identical.
    pub equal: bool,
}

/// Diff outcome for one paired ABC unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbcUnitDiff {
    /// ABC unit ordinal.
    pub unit: usize,
    /// Tag index on side a.
    pub tag_index_a: Option<usize>,
    /// Tag index on side b.
    pub tag_index_b: Option<usize>,
    /// `DoAbc2` name on side a.
    pub name_a: Option<String>,
    /// `DoAbc2` name on side b.
    pub name_b: Option<String>,
    /// Whether the ABC payloads are byte-identical.
    pub equal: bool,
    /// First differing body, when the walks line up.
    pub first_differing_body: Option<BodyDiff>,
    /// Per-method size table (union of both sides' bodies).
    pub methods: Vec<MethodSizeRow>,
    /// ABC walk error on side a.
    pub error_a: Option<String>,
    /// ABC walk error on side b.
    pub error_b: Option<String>,
}

pub(crate) fn abc_unit_diffs(a: &ParsedSwf, b: &ParsedSwf) -> Vec<AbcUnitDiff> {
    let units_a = a.abc_units();
    let units_b = b.abc_units();
    let count = units_a.len().max(units_b.len());
    let mut out = Vec::new();
    for unit in 0..count {
        let entry_a = units_a.get(unit);
        let entry_b = units_b.get(unit);
        if let Some(diff) = unit_diff(unit, entry_a, entry_b) {
            out.push(diff);
        }
    }
    out
}

fn unit_diff(
    unit: usize,
    entry_a: Option<&(usize, &crate::model::AbcRef)>,
    entry_b: Option<&(usize, &crate::model::AbcRef)>,
) -> Option<AbcUnitDiff> {
    let (tag_a, ref_a) = entry_a.map_or((None, None), |(i, r)| (Some(*i), Some(*r)));
    let (tag_b, ref_b) = entry_b.map_or((None, None), |(i, r)| (Some(*i), Some(*r)));
    let equal = match (ref_a, ref_b) {
        (Some(x), Some(y)) => x.data == y.data,
        _ => false,
    };
    if equal {
        return None;
    }
    let mut diff = AbcUnitDiff {
        unit,
        tag_index_a: tag_a,
        tag_index_b: tag_b,
        name_a: ref_a.and_then(|r| r.name.clone()),
        name_b: ref_b.and_then(|r| r.name.clone()),
        equal: false,
        first_differing_body: None,
        methods: Vec::new(),
        error_a: ref_a.and_then(|r| r.summary.error.clone()),
        error_b: ref_b.and_then(|r| r.summary.error.clone()),
    };
    let (data_a, data_b) = (
        ref_a.map_or(&[][..], |r| &r.data[..]),
        ref_b.map_or(&[][..], |r| &r.data[..]),
    );
    let (sum_a, sum_b) = (
        ref_a.map_or_else(crate::abc_summary::AbcSummary::default, |r| {
            r.summary.clone()
        }),
        ref_b.map_or_else(crate::abc_summary::AbcSummary::default, |r| {
            r.summary.clone()
        }),
    );
    let body_count = sum_a.bodies.len().max(sum_b.bodies.len());
    for index in 0..body_count {
        let body_a = sum_a.bodies.get(index);
        let body_b = sum_b.bodies.get(index);
        let slice_a = body_a.map_or(&[][..], |body| slice_range(data_a, body.offset, body.end()));
        let slice_b = body_b.map_or(&[][..], |body| slice_range(data_b, body.offset, body.end()));
        let row_equal = slice_a == slice_b && body_a.is_some() && body_b.is_some();
        diff.methods.push(MethodSizeRow {
            index,
            key: body_a.map_or_else(
                || body_b.map_or_else(String::new, |x| x.key(unit)),
                |x| x.key(unit),
            ),
            method_a: body_a.map(|x| x.method_index),
            method_b: body_b.map(|x| x.method_index),
            name_a: body_a.and_then(|x| x.method_name.clone()),
            name_b: body_b.and_then(|x| x.method_name.clone()),
            code_len_a: body_a.map(|x| x.code_len),
            code_len_b: body_b.map(|x| x.code_len),
            total_len_a: body_a.map(|x| x.total_len),
            total_len_b: body_b.map(|x| x.total_len),
            equal: row_equal,
        });
        if !row_equal && diff.first_differing_body.is_none() {
            diff.first_differing_body =
                Some(body_diff(unit, index, body_a, body_b, slice_a, slice_b));
        }
    }
    Some(diff)
}

fn slice_range(data: &[u8], start: usize, end: usize) -> &[u8] {
    let start = start.min(data.len());
    let end = end.min(data.len()).max(start);
    &data[start..end]
}

fn body_diff(
    unit: usize,
    index: usize,
    body_a: Option<&crate::abc_summary::AbcBodyRecord>,
    body_b: Option<&crate::abc_summary::AbcBodyRecord>,
    slice_a: &[u8],
    slice_b: &[u8],
) -> BodyDiff {
    let offset = first_byte_diff(slice_a, slice_b).unwrap_or(0);
    let key = body_a.map_or_else(
        || body_b.map_or_else(String::new, |x| x.key(unit)),
        |x| x.key(unit),
    );
    let offset_in_code = match (body_a, body_b) {
        (Some(x), _)
            if offset + x.offset >= x.code_offset
                && offset + x.offset < x.code_offset + x.code_len =>
        {
            Some(offset + x.offset - x.code_offset)
        }
        (_, Some(y))
            if offset + y.offset >= y.code_offset
                && offset + y.offset < y.code_offset + y.code_len =>
        {
            Some(offset + y.offset - y.code_offset)
        }
        _ => None,
    };
    BodyDiff {
        index,
        key,
        method_a: body_a.map(|x| x.method_index),
        method_b: body_b.map(|x| x.method_index),
        name_a: body_a.and_then(|x| x.method_name.clone()),
        name_b: body_b.and_then(|x| x.method_name.clone()),
        offset_in_body: offset,
        offset_in_abc_a: body_a.map(|x| x.offset + offset),
        offset_in_abc_b: body_b.map(|x| x.offset + offset),
        offset_in_code,
        byte_a: slice_a.get(offset).copied(),
        byte_b: slice_b.get(offset).copied(),
    }
}

//! Text/JSON rendering for [`crate::diff::DiffReport`].

use std::fmt::Write as _;

use crate::diff::{AbcUnitDiff, BodyDiff, DiffReport, Divergence, SideInfo};
use crate::json::Value;

fn num(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

fn side_line(side: &SideInfo) -> String {
    format!(
        "{} version={} compression={} file_length={} uncompressed_length={} tag_stream_length={} tags={} stage={:?} frame_rate={} num_frames={}",
        if side.label.is_empty() {
            "-"
        } else {
            &side.label
        },
        side.version,
        side.compression,
        side.file_length,
        side.uncompressed_length,
        side.tag_stream_length,
        side.tag_count,
        side.stage_size,
        side.frame_rate,
        side.num_frames
    )
}

pub(crate) fn divergence_line(div: &Divergence) -> String {
    let mut line = format!(
        "{} field={} a={} b={}",
        div.location, div.field, div.a, div.b
    );
    if let (Some(code_a), Some(code_b)) = (div.code_a, div.code_b) {
        let _ = write!(
            line,
            " code_a={code_a}({}) code_b={code_b}({})",
            div.name_a, div.name_b
        );
    }
    if let Some(offset) = div.offset {
        let _ = write!(
            line,
            " offset={offset} a_byte={} b_byte={}",
            byte_text(div.byte_a),
            byte_text(div.byte_b)
        );
    }
    line
}

fn byte_text(byte: Option<u8>) -> String {
    byte.map_or_else(|| "-".to_owned(), |b| format!("0x{b:02x}"))
}

pub(crate) fn body_line(diff: &BodyDiff) -> String {
    format!(
        "  first_differing_body: {} body={} method_a={} method_b={} name_a={} name_b={} offset_in_body={} offset_in_abc_a={} offset_in_abc_b={} offset_in_code={} a_byte={} b_byte={}",
        diff.key,
        diff.index,
        opt_u32(diff.method_a),
        opt_u32(diff.method_b),
        diff.name_a.as_deref().unwrap_or("-"),
        diff.name_b.as_deref().unwrap_or("-"),
        diff.offset_in_body,
        opt_usize(diff.offset_in_abc_a),
        opt_usize(diff.offset_in_abc_b),
        opt_usize(diff.offset_in_code),
        byte_text(diff.byte_a),
        byte_text(diff.byte_b)
    )
}

fn opt_u32(value: Option<u32>) -> String {
    value.map_or_else(|| "-".to_owned(), |v| v.to_string())
}

fn opt_usize(value: Option<usize>) -> String {
    value.map_or_else(|| "-".to_owned(), |v| v.to_string())
}

fn abc_lines(report: &DiffReport) -> String {
    let mut out = format!(
        "abc_units: a={} b={} differing={}\n",
        report.abc_units_a,
        report.abc_units_b,
        report.abc_diffs.len()
    );
    for unit in &report.abc_diffs {
        let _ = writeln!(
            out,
            "abc{} tag_a={} tag_b={} name_a={} name_b={} equal=false",
            unit.unit,
            opt_usize(unit.tag_index_a),
            opt_usize(unit.tag_index_b),
            unit.name_a.as_deref().unwrap_or("-"),
            unit.name_b.as_deref().unwrap_or("-")
        );
        if let Some(error) = &unit.error_a {
            let _ = writeln!(out, "  error_a: {error}");
        }
        if let Some(error) = &unit.error_b {
            let _ = writeln!(out, "  error_b: {error}");
        }
        if let Some(body) = &unit.first_differing_body {
            out.push_str(&body_line(body));
            out.push('\n');
        }
        out.push_str("  method sizes (body: key code_a/code_b total_a/total_b):\n");
        for row in &unit.methods {
            let _ = writeln!(
                out,
                "    body{} {} code={}/{} total={}/{}{}",
                row.index,
                row.key,
                opt_usize(row.code_len_a),
                opt_usize(row.code_len_b),
                opt_usize(row.total_len_a),
                opt_usize(row.total_len_b),
                if row.equal { "" } else { " DIFFER" }
            );
        }
    }
    out
}

/// Render a diff report as text.
#[must_use]
pub fn render_text(report: &DiffReport) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "equal: {}", report.equal);
    let _ = writeln!(out, "a: {}", side_line(&report.a));
    let _ = writeln!(out, "b: {}", side_line(&report.b));
    match &report.header_divergence {
        Some(div) => {
            let _ = writeln!(out, "header: DIFFERS {}", divergence_line(div));
        }
        None => out.push_str("header: equal (compression/file_length ignored)\n"),
    }
    let _ = writeln!(
        out,
        "tags: a={} b={}",
        report.a.tag_count, report.b.tag_count
    );
    match &report.first_divergence {
        Some(div) => {
            let _ = writeln!(out, "first_divergence: {}", divergence_line(div));
        }
        None => out.push_str("first_divergence: none\n"),
    }
    if report.masked.is_empty() {
        out.push_str("masked: none\n");
    } else {
        let _ = writeln!(out, "masked: {}", report.masked.len());
        for entry in &report.masked {
            let _ = writeln!(out, "  {entry}");
        }
    }
    out.push_str(&abc_lines(report));
    out
}

/// Render a diff report as JSON.
#[must_use]
pub fn render_json(report: &DiffReport) -> String {
    crate::json::render(&report_json(report))
}

fn side_json(side: &SideInfo) -> Value {
    Value::Obj(vec![
        ("label".to_owned(), Value::text(&side.label)),
        ("version".to_owned(), Value::uint(u64::from(side.version))),
        ("compression".to_owned(), Value::text(side.compression)),
        ("file_length".to_owned(), Value::uint(num(side.file_length))),
        (
            "uncompressed_length".to_owned(),
            Value::uint(u64::from(side.uncompressed_length)),
        ),
        (
            "tag_stream_length".to_owned(),
            Value::uint(num(side.tag_stream_length)),
        ),
        (
            "stage_size".to_owned(),
            Value::Arr(vec![
                Value::int(i64::from(side.stage_size.0)),
                Value::int(i64::from(side.stage_size.1)),
                Value::int(i64::from(side.stage_size.2)),
                Value::int(i64::from(side.stage_size.3)),
            ]),
        ),
        (
            "frame_rate".to_owned(),
            Value::Num(side.frame_rate.to_string()),
        ),
        (
            "num_frames".to_owned(),
            Value::uint(u64::from(side.num_frames)),
        ),
        ("tag_count".to_owned(), Value::uint(num(side.tag_count))),
    ])
}

fn divergence_json(div: &Divergence) -> Value {
    Value::Obj(vec![
        ("index".to_owned(), Value::opt_uint(div.index.map(num))),
        ("location".to_owned(), Value::text(&div.location)),
        (
            "code_a".to_owned(),
            Value::opt_uint(div.code_a.map(u64::from)),
        ),
        (
            "code_b".to_owned(),
            Value::opt_uint(div.code_b.map(u64::from)),
        ),
        ("name_a".to_owned(), Value::text(&div.name_a)),
        ("name_b".to_owned(), Value::text(&div.name_b)),
        ("field".to_owned(), Value::text(&div.field)),
        ("a".to_owned(), Value::text(&div.a)),
        ("b".to_owned(), Value::text(&div.b)),
        ("offset".to_owned(), Value::opt_uint(div.offset.map(num))),
        (
            "byte_a".to_owned(),
            Value::opt_uint(div.byte_a.map(u64::from)),
        ),
        (
            "byte_b".to_owned(),
            Value::opt_uint(div.byte_b.map(u64::from)),
        ),
    ])
}

fn opt_divergence_json(div: Option<&Divergence>) -> Value {
    div.map_or(Value::Null, divergence_json)
}

fn body_json(body: &BodyDiff) -> Value {
    Value::Obj(vec![
        ("index".to_owned(), Value::uint(num(body.index))),
        ("key".to_owned(), Value::text(&body.key)),
        (
            "method_a".to_owned(),
            Value::opt_uint(body.method_a.map(u64::from)),
        ),
        (
            "method_b".to_owned(),
            Value::opt_uint(body.method_b.map(u64::from)),
        ),
        ("name_a".to_owned(), Value::opt_text(body.name_a.as_deref())),
        ("name_b".to_owned(), Value::opt_text(body.name_b.as_deref())),
        (
            "offset_in_body".to_owned(),
            Value::uint(num(body.offset_in_body)),
        ),
        (
            "offset_in_abc_a".to_owned(),
            Value::opt_uint(body.offset_in_abc_a.map(num)),
        ),
        (
            "offset_in_abc_b".to_owned(),
            Value::opt_uint(body.offset_in_abc_b.map(num)),
        ),
        (
            "offset_in_code".to_owned(),
            Value::opt_uint(body.offset_in_code.map(num)),
        ),
        (
            "byte_a".to_owned(),
            Value::opt_uint(body.byte_a.map(u64::from)),
        ),
        (
            "byte_b".to_owned(),
            Value::opt_uint(body.byte_b.map(u64::from)),
        ),
    ])
}

fn method_row_json(row: &crate::diff::MethodSizeRow) -> Value {
    Value::Obj(vec![
        ("index".to_owned(), Value::uint(num(row.index))),
        ("key".to_owned(), Value::text(&row.key)),
        (
            "method_a".to_owned(),
            Value::opt_uint(row.method_a.map(u64::from)),
        ),
        (
            "method_b".to_owned(),
            Value::opt_uint(row.method_b.map(u64::from)),
        ),
        ("name_a".to_owned(), Value::opt_text(row.name_a.as_deref())),
        ("name_b".to_owned(), Value::opt_text(row.name_b.as_deref())),
        (
            "code_len_a".to_owned(),
            Value::opt_uint(row.code_len_a.map(num)),
        ),
        (
            "code_len_b".to_owned(),
            Value::opt_uint(row.code_len_b.map(num)),
        ),
        (
            "total_len_a".to_owned(),
            Value::opt_uint(row.total_len_a.map(num)),
        ),
        (
            "total_len_b".to_owned(),
            Value::opt_uint(row.total_len_b.map(num)),
        ),
        ("equal".to_owned(), Value::Bool(row.equal)),
    ])
}

fn unit_json(unit: &AbcUnitDiff) -> Value {
    let body = unit
        .first_differing_body
        .as_ref()
        .map_or(Value::Null, body_json);
    let methods: Vec<Value> = unit.methods.iter().map(method_row_json).collect();
    Value::Obj(vec![
        ("unit".to_owned(), Value::uint(num(unit.unit))),
        (
            "tag_index_a".to_owned(),
            Value::opt_uint(unit.tag_index_a.map(num)),
        ),
        (
            "tag_index_b".to_owned(),
            Value::opt_uint(unit.tag_index_b.map(num)),
        ),
        ("name_a".to_owned(), Value::opt_text(unit.name_a.as_deref())),
        ("name_b".to_owned(), Value::opt_text(unit.name_b.as_deref())),
        ("equal".to_owned(), Value::Bool(unit.equal)),
        ("first_differing_body".to_owned(), body),
        ("methods".to_owned(), Value::Arr(methods)),
        (
            "error_a".to_owned(),
            Value::opt_text(unit.error_a.as_deref()),
        ),
        (
            "error_b".to_owned(),
            Value::opt_text(unit.error_b.as_deref()),
        ),
    ])
}

fn report_json(report: &DiffReport) -> Value {
    let masked: Vec<Value> = report
        .masked
        .iter()
        .map(|entry| Value::text(entry))
        .collect();
    let abc_diffs: Vec<Value> = report.abc_diffs.iter().map(unit_json).collect();
    Value::Obj(vec![
        ("equal".to_owned(), Value::Bool(report.equal)),
        ("a".to_owned(), side_json(&report.a)),
        ("b".to_owned(), side_json(&report.b)),
        (
            "header_divergence".to_owned(),
            opt_divergence_json(report.header_divergence.as_ref()),
        ),
        (
            "first_divergence".to_owned(),
            opt_divergence_json(report.first_divergence.as_ref()),
        ),
        ("masked".to_owned(), Value::Arr(masked)),
        (
            "abc_units_a".to_owned(),
            Value::uint(num(report.abc_units_a)),
        ),
        (
            "abc_units_b".to_owned(),
            Value::uint(num(report.abc_units_b)),
        ),
        ("abc_diffs".to_owned(), Value::Arr(abc_diffs)),
    ])
}

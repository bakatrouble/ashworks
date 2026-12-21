//! `dump` rendering: text (swfdump-inspired line list, not XML) and
//! JSON. Text mode sections are selected by [`DumpOptions`]: with no
//! section flag both sections print; `--json` always prints the full
//! structured form.

use std::fmt::Write as _;

use crate::json::Value;
use crate::model::{AbcRef, ParsedSwf, TagInfo};

/// Which ABC section a text dump prints.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AbcSection {
    /// No ABC section.
    #[default]
    Off,
    /// Header summary plus per-method body sizes.
    Summary,
    /// Order-independent symbolic rendering per ABC unit.
    Symbolic,
    /// Objdump-style disassembly per ABC unit (and AVM1 action
    /// streams), via `ash-avmasm`.
    Disasm,
}

/// Which sections a text dump prints.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DumpOptions {
    /// Print the tag stream section.
    pub tags: bool,
    /// ABC section kind (summary vs symbolic).
    pub abc: AbcSection,
    /// Print JSON instead of text.
    pub json: bool,
}

impl DumpOptions {
    /// Both sections, text.
    #[must_use]
    pub const fn full() -> Self {
        Self {
            tags: true,
            abc: AbcSection::Summary,
            json: false,
        }
    }

    /// `(tags, abc)` section selection for text mode: with no
    /// section flag both sections print (summary form).
    fn sections(self) -> (bool, AbcSection) {
        if self.json {
            (true, AbcSection::Summary)
        } else if self.tags || self.abc != AbcSection::Off {
            (self.tags, self.abc)
        } else {
            (true, AbcSection::Summary)
        }
    }
}

/// Render a dump of `swf` (labelled `label`) in the requested form.
#[must_use]
pub fn render(swf: &ParsedSwf, label: &str, options: DumpOptions) -> String {
    if options.json {
        crate::json::render(&dump_json(swf, label))
    } else {
        render_text(swf, label, options)
    }
}

pub(crate) fn header_lines(swf: &ParsedSwf, label: &str) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "swf: {label}");
    let _ = writeln!(
        out,
        "version: {} compression: {} file_length: {} uncompressed_length: {} tag_stream_length: {}",
        swf.version,
        swf.compression,
        swf.file_length,
        swf.uncompressed_length,
        swf.tag_stream_length
    );
    let _ = writeln!(
        out,
        "stage_size: ({},{})-({},{}) twips frame_rate: {} num_frames: {}",
        swf.stage_size.0,
        swf.stage_size.1,
        swf.stage_size.2,
        swf.stage_size.3,
        swf.frame_rate,
        swf.num_frames
    );
    out
}

fn tag_line(tag: &TagInfo) -> String {
    let mut line = format!(
        "[{}] code={} {} length={} offset={}",
        tag.index, tag.code, tag.name, tag.length, tag.offset
    );
    if !tag.detail.is_empty() {
        let _ = write!(line, " {}", tag.detail);
    }
    line
}

fn abc_lines(swf: &ParsedSwf) -> String {
    let mut out = String::new();
    let units = swf.abc_units();
    let _ = writeln!(out, "abc_units: {}", units.len());
    for (_, reference) in units {
        out.push_str(&abc_header_line(reference));
        for body in &reference.summary.bodies {
            let _ = writeln!(
                out,
                "  {} method={} name={} code_len={} code_offset={} total_len={} offset={} max_stack={} max_regs={}",
                body.key(reference.unit),
                body.method_index,
                body.method_name.as_deref().unwrap_or("-"),
                body.code_len,
                body.code_offset,
                body.total_len,
                body.offset,
                body.max_stack,
                body.max_regs
            );
        }
        if let Some(error) = &reference.summary.error {
            let _ = writeln!(out, "  abc{} error: {error}", reference.unit);
        }
    }
    out
}

pub(crate) fn abc_header_line(reference: &AbcRef) -> String {
    let s = &reference.summary;
    let flags = reference
        .flags
        .map_or_else(|| "-".to_owned(), |f| f.to_string());
    format!(
        "abc{} tag_name={} flags={} minor={} major={} bytes={} pool(ints={} uints={} doubles={} strings={} namespaces={} ns_sets={} multinames={}) counts(methods={} metadata={} classes={} scripts={} bodies={})\n",
        reference.unit,
        reference.name.as_deref().unwrap_or("-"),
        flags,
        s.minor,
        s.major,
        s.len,
        s.pool.ints,
        s.pool.uints,
        s.pool.doubles,
        s.pool.strings,
        s.pool.namespaces,
        s.pool.ns_sets,
        s.pool.multinames,
        s.method_count,
        s.metadata_count,
        s.class_count,
        s.script_count,
        s.body_count
    )
}

fn render_text(swf: &ParsedSwf, label: &str, options: DumpOptions) -> String {
    let (show_tags, abc_section) = options.sections();
    let mut out = header_lines(swf, label);
    if show_tags {
        let _ = writeln!(out, "tags: {}", swf.tags.len());
        for tag in &swf.tags {
            out.push_str(&tag_line(tag));
            out.push('\n');
        }
    }
    match abc_section {
        AbcSection::Symbolic => out.push_str(&abc_symbolic_lines(swf)),
        AbcSection::Disasm => out.push_str(&abc_disasm_lines(swf)),
        AbcSection::Summary => out.push_str(&abc_lines(swf)),
        AbcSection::Off => {}
    }
    out
}

/// Symbolic section: one order-independent rendering per ABC unit.
/// A malformed unit renders an error line (never a panic, never
/// aborts the rest of the dump), mirroring the summary section.
fn abc_symbolic_lines(swf: &ParsedSwf) -> String {
    let mut out = String::new();
    let units = swf.abc_units();
    let _ = writeln!(out, "abc_symbolic_units: {}", units.len());
    for (_, reference) in units {
        match crate::abc_symbolic::render_symbolic_unit(reference) {
            Ok(text) => {
                let _ = writeln!(
                    out,
                    "abc{} tag_name={}",
                    reference.unit,
                    reference.name.as_deref().unwrap_or("-")
                );
                out.push_str(&text);
            }
            Err(e) => {
                let _ = writeln!(out, "abc{} symbolic error: {e}", reference.unit);
            }
        }
    }
    out
}

/// Disassembly section: one objdump-style listing per ABC unit
/// plus one per top-level AVM1 action stream. A malformed unit
/// renders an error line (never a panic, never aborts the rest
/// of the dump), mirroring the symbolic section.
fn abc_disasm_lines(swf: &ParsedSwf) -> String {
    let mut out = String::new();
    let units = swf.abc_units();
    let _ = writeln!(out, "abc_disasm_units: {}", units.len());
    for (_, reference) in units {
        match ash_avmasm::render_avm2_bytes(&reference.data) {
            Ok(text) => {
                let _ = writeln!(
                    out,
                    "abc{} tag_name={}",
                    reference.unit,
                    reference.name.as_deref().unwrap_or("-")
                );
                out.push_str(&text);
            }
            Err(e) => {
                let _ = writeln!(out, "abc{} disasm error: {e}", reference.unit);
            }
        }
    }
    out
}

pub(crate) fn dump_json(swf: &ParsedSwf, label: &str) -> Value {
    let mut root: Vec<(String, Value)> = vec![
        ("file".to_owned(), Value::text(label)),
        ("version".to_owned(), Value::uint(u64::from(swf.version))),
        ("compression".to_owned(), Value::text(swf.compression)),
        ("file_length".to_owned(), Value::uint(num(swf.file_length))),
        (
            "uncompressed_length".to_owned(),
            Value::uint(u64::from(swf.uncompressed_length)),
        ),
        (
            "tag_stream_length".to_owned(),
            Value::uint(num(swf.tag_stream_length)),
        ),
        (
            "stage_size".to_owned(),
            Value::Arr(vec![
                Value::int(i64::from(swf.stage_size.0)),
                Value::int(i64::from(swf.stage_size.1)),
                Value::int(i64::from(swf.stage_size.2)),
                Value::int(i64::from(swf.stage_size.3)),
            ]),
        ),
        (
            "frame_rate".to_owned(),
            Value::Num(swf.frame_rate.to_string()),
        ),
        (
            "num_frames".to_owned(),
            Value::uint(u64::from(swf.num_frames)),
        ),
        ("tag_count".to_owned(), Value::uint(num(swf.tags.len()))),
    ];
    let tags: Vec<Value> = swf.tags.iter().map(tag_json).collect();
    root.push(("tags".to_owned(), Value::Arr(tags)));
    let units: Vec<Value> = swf
        .abc_units()
        .iter()
        .map(|(tag_index, reference)| abc_json(*tag_index, reference))
        .collect();
    root.push(("abc_units".to_owned(), Value::Arr(units)));
    Value::Obj(root)
}

fn num(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

fn tag_json(tag: &TagInfo) -> Value {
    let mut pairs: Vec<(String, Value)> = vec![
        ("index".to_owned(), Value::uint(num(tag.index))),
        ("code".to_owned(), Value::uint(u64::from(tag.code))),
        ("name".to_owned(), Value::text(&tag.name)),
        ("length".to_owned(), Value::uint(num(tag.length))),
        ("offset".to_owned(), Value::uint(num(tag.offset))),
        ("detail".to_owned(), Value::text(&tag.detail)),
    ];
    let fields: Vec<(String, Value)> = tag
        .fields
        .iter()
        .map(|(k, v)| (k.clone(), Value::text(v)))
        .collect();
    pairs.push(("fields".to_owned(), Value::Obj(fields)));
    if let Some(reference) = &tag.abc {
        pairs.push(("abc".to_owned(), abc_json(tag.index, reference)));
    }
    Value::Obj(pairs)
}

fn abc_json(tag_index: usize, reference: &AbcRef) -> Value {
    let s = &reference.summary;
    let methods: Vec<Value> = s
        .methods
        .iter()
        .map(|m| {
            Value::Obj(vec![
                ("index".to_owned(), Value::uint(num(m.index))),
                (
                    "name_index".to_owned(),
                    Value::uint(u64::from(m.name_index)),
                ),
                ("name".to_owned(), Value::opt_text(m.name.as_deref())),
                (
                    "param_count".to_owned(),
                    Value::uint(u64::from(m.param_count)),
                ),
                ("flags".to_owned(), Value::uint(u64::from(m.flags))),
            ])
        })
        .collect();
    let bodies: Vec<Value> = s
        .bodies
        .iter()
        .map(|body| {
            Value::Obj(vec![
                ("index".to_owned(), Value::uint(num(body.index))),
                ("key".to_owned(), Value::text(&body.key(reference.unit))),
                (
                    "method_index".to_owned(),
                    Value::uint(u64::from(body.method_index)),
                ),
                (
                    "method_name".to_owned(),
                    Value::opt_text(body.method_name.as_deref()),
                ),
                ("code_len".to_owned(), Value::uint(num(body.code_len))),
                ("code_offset".to_owned(), Value::uint(num(body.code_offset))),
                ("offset".to_owned(), Value::uint(num(body.offset))),
                ("total_len".to_owned(), Value::uint(num(body.total_len))),
                (
                    "max_stack".to_owned(),
                    Value::uint(u64::from(body.max_stack)),
                ),
                ("max_regs".to_owned(), Value::uint(u64::from(body.max_regs))),
            ])
        })
        .collect();
    Value::Obj(vec![
        ("unit".to_owned(), Value::uint(num(reference.unit))),
        ("tag_index".to_owned(), Value::uint(num(tag_index))),
        (
            "name".to_owned(),
            Value::opt_text(reference.name.as_deref()),
        ),
        (
            "flags".to_owned(),
            Value::opt_uint(reference.flags.map(u64::from)),
        ),
        ("minor".to_owned(), Value::uint(u64::from(s.minor))),
        ("major".to_owned(), Value::uint(u64::from(s.major))),
        ("bytes".to_owned(), Value::uint(num(s.len))),
        (
            "pool".to_owned(),
            Value::Obj(vec![
                ("ints".to_owned(), Value::uint(num(s.pool.ints))),
                ("uints".to_owned(), Value::uint(num(s.pool.uints))),
                ("doubles".to_owned(), Value::uint(num(s.pool.doubles))),
                ("decimals".to_owned(), Value::uint(num(s.pool.decimals))),
                ("strings".to_owned(), Value::uint(num(s.pool.strings))),
                ("namespaces".to_owned(), Value::uint(num(s.pool.namespaces))),
                ("ns_sets".to_owned(), Value::uint(num(s.pool.ns_sets))),
                ("multinames".to_owned(), Value::uint(num(s.pool.multinames))),
            ]),
        ),
        (
            "counts".to_owned(),
            Value::Obj(vec![
                ("methods".to_owned(), Value::uint(num(s.method_count))),
                ("metadata".to_owned(), Value::uint(num(s.metadata_count))),
                ("classes".to_owned(), Value::uint(num(s.class_count))),
                ("scripts".to_owned(), Value::uint(num(s.script_count))),
                ("bodies".to_owned(), Value::uint(num(s.body_count))),
            ]),
        ),
        ("methods".to_owned(), Value::Arr(methods)),
        ("bodies".to_owned(), Value::Arr(bodies)),
        ("error".to_owned(), Value::opt_text(s.error.as_deref())),
    ])
}

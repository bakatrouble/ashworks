//! JSON rendering for SWC dumps and diffs (text forms live in
//! [`crate::swc_render`]).

use flex_swc::SwcCatalog;

use crate::dump::dump_json;
use crate::json::Value;
use crate::swc::{LibraryDiffKind, ParsedSwc, SwcDiffReport};
use crate::swc_render::library_diff_headline;

fn num(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

fn component_json(c: &flex_swc::SwcComponent) -> Value {
    Value::Obj(vec![
        ("class_name".to_owned(), Value::text(&c.class_name)),
        ("name".to_owned(), Value::opt_text(c.name.as_deref())),
        ("uri".to_owned(), Value::opt_text(c.uri.as_deref())),
        ("icon".to_owned(), Value::opt_text(c.icon.as_deref())),
        ("docs".to_owned(), Value::opt_text(c.docs.as_deref())),
        ("preview".to_owned(), Value::opt_text(c.preview.as_deref())),
    ])
}

fn script_json(s: &flex_swc::SwcScript) -> Value {
    Value::Obj(vec![
        ("name".to_owned(), Value::text(&s.name)),
        ("mod".to_owned(), Value::int(s.modtime)),
        (
            "signature_checksum".to_owned(),
            Value::opt_uint(s.signature_checksum.and_then(|v| u64::try_from(v).ok())),
        ),
        (
            "defs".to_owned(),
            Value::Arr(s.defs.iter().map(|d| Value::text(d)).collect()),
        ),
        (
            "deps".to_owned(),
            Value::Arr(
                s.deps
                    .iter()
                    .map(|d| {
                        Value::Obj(vec![
                            ("id".to_owned(), Value::text(&d.id)),
                            ("type".to_owned(), Value::opt_text(d.dep_type.as_deref())),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

fn library_json(l: &flex_swc::SwcLibrary) -> Value {
    let digests: Vec<Value> = l
        .digests
        .iter()
        .map(|d| {
            Value::Obj(vec![
                ("type".to_owned(), Value::text(&d.digest_type)),
                ("signed".to_owned(), Value::Bool(d.signed)),
                ("value".to_owned(), Value::text(&d.value)),
            ])
        })
        .collect();
    Value::Obj(vec![
        ("path".to_owned(), Value::text(&l.path)),
        (
            "scripts".to_owned(),
            Value::Arr(l.scripts.iter().map(script_json).collect()),
        ),
        (
            "externs".to_owned(),
            Value::Arr(l.externs.iter().map(|e| Value::text(e)).collect()),
        ),
        (
            "metadata".to_owned(),
            Value::Arr(l.metadata.iter().map(|m| Value::text(m)).collect()),
        ),
        ("digests".to_owned(), Value::Arr(digests)),
    ])
}

fn catalog_json(catalog: &SwcCatalog) -> Value {
    let mut components: Vec<_> = catalog.components.values().collect();
    components.sort_by(|x, y| x.class_name.cmp(&y.class_name));
    let components: Vec<Value> = components.iter().map(|c| component_json(c)).collect();
    let mut libraries: Vec<_> = catalog.libraries.values().collect();
    libraries.sort_by(|x, y| x.path.cmp(&y.path));
    let libraries: Vec<Value> = libraries.iter().map(|l| library_json(l)).collect();
    let v = &catalog.versions;
    let f = &catalog.features;
    Value::Obj(vec![
        (
            "versions".to_owned(),
            Value::Obj(vec![
                ("swc".to_owned(), Value::opt_text(v.lib_version.as_deref())),
                (
                    "flex".to_owned(),
                    Value::opt_text(v.flex_version.as_deref()),
                ),
                ("build".to_owned(), Value::opt_text(v.flex_build.as_deref())),
                (
                    "minimum".to_owned(),
                    Value::opt_text(v.minimum_version.as_deref()),
                ),
            ]),
        ),
        (
            "features".to_owned(),
            Value::Obj(vec![
                ("debug".to_owned(), Value::Bool(f.debug)),
                ("script_deps".to_owned(), Value::Bool(f.script_deps)),
                ("external_deps".to_owned(), Value::Bool(f.external_deps)),
                ("components".to_owned(), Value::Bool(f.components)),
                ("files".to_owned(), Value::Bool(f.files)),
            ]),
        ),
        ("components".to_owned(), Value::Arr(components)),
        ("libraries".to_owned(), Value::Arr(libraries)),
        (
            "files".to_owned(),
            Value::Arr(
                catalog
                    .files
                    .values()
                    .map(|file| Value::text(&file.path))
                    .collect(),
            ),
        ),
    ])
}

/// Render a SWC dump as JSON.
#[must_use]
pub fn render_dump_json(swc: &ParsedSwc) -> String {
    let entries: Vec<Value> = swc
        .entries
        .iter()
        .map(|e| {
            Value::Obj(vec![
                ("name".to_owned(), Value::text(&e.name)),
                ("size".to_owned(), Value::uint(num(e.size))),
                (
                    "compressed_size".to_owned(),
                    Value::opt_uint(e.compressed_size),
                ),
                ("compression".to_owned(), Value::text(&e.compression)),
            ])
        })
        .collect();
    let catalog = swc.catalog.as_ref().map_or(Value::Null, catalog_json);
    let libraries: Vec<Value> = swc
        .libraries
        .iter()
        .map(|library| match &library.swf {
            Some(swf) => Value::Obj(vec![
                ("path".to_owned(), Value::text(&library.path)),
                (
                    "swf".to_owned(),
                    dump_json(swf, &format!("{}:{}", swc.label, library.path)),
                ),
            ]),
            None => Value::Obj(vec![
                ("path".to_owned(), Value::text(&library.path)),
                (
                    "error".to_owned(),
                    Value::opt_text(library.error.as_deref()),
                ),
            ]),
        })
        .collect();
    crate::json::render(&Value::Obj(vec![
        ("file".to_owned(), Value::text(&swc.label)),
        ("file_length".to_owned(), Value::uint(num(swc.file_length))),
        ("entries".to_owned(), Value::Arr(entries)),
        ("catalog".to_owned(), catalog),
        (
            "catalog_error".to_owned(),
            Value::opt_text(swc.catalog_error.as_deref()),
        ),
        ("libraries".to_owned(), Value::Arr(libraries)),
    ]))
}

fn library_diff_json(library: &crate::swc::LibraryDiff) -> Value {
    let mut pairs: Vec<(String, Value)> = vec![
        ("path".to_owned(), Value::text(&library.path)),
        ("equal".to_owned(), Value::Bool(library.is_equal())),
    ];
    if let LibraryDiffKind::Different(report) = &library.kind {
        pairs.push((
            "first_divergence".to_owned(),
            report
                .first_divergence
                .as_ref()
                .map_or(Value::Null, divergence_json),
        ));
        pairs.push((
            "header_divergence".to_owned(),
            report
                .header_divergence
                .as_ref()
                .map_or(Value::Null, divergence_json),
        ));
        pairs.push((
            "abc_diffs".to_owned(),
            Value::Arr(
                report
                    .abc_diffs
                    .iter()
                    .map(|unit| {
                        let body = unit.first_differing_body.as_ref();
                        Value::Obj(vec![
                            ("unit".to_owned(), Value::uint(num(unit.unit))),
                            (
                                "first_differing_body".to_owned(),
                                body.map_or(Value::Null, |b| {
                                    Value::Obj(vec![
                                        ("index".to_owned(), Value::uint(num(b.index))),
                                        ("key".to_owned(), Value::text(&b.key)),
                                        (
                                            "offset_in_body".to_owned(),
                                            Value::uint(num(b.offset_in_body)),
                                        ),
                                        (
                                            "offset_in_code".to_owned(),
                                            Value::opt_uint(b.offset_in_code.map(num)),
                                        ),
                                    ])
                                }),
                            ),
                        ])
                    })
                    .collect(),
            ),
        ));
        pairs.push((
            "masked".to_owned(),
            Value::Arr(report.masked.iter().map(|m| Value::text(m)).collect()),
        ));
    } else if !library.is_equal() {
        pairs.push((
            "headline".to_owned(),
            Value::text(&library_diff_headline(&library.kind)),
        ));
    }
    Value::Obj(pairs)
}

fn divergence_json(div: &crate::diff::Divergence) -> Value {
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
    ])
}

/// Render a SWC diff report as JSON.
#[must_use]
pub fn render_diff_json(report: &SwcDiffReport) -> String {
    crate::json::render(&Value::Obj(vec![
        ("equal".to_owned(), Value::Bool(report.equal)),
        (
            "a".to_owned(),
            Value::Obj(vec![
                ("label".to_owned(), Value::text(&report.a_label)),
                ("entries".to_owned(), Value::uint(num(report.a_entries))),
                ("libraries".to_owned(), Value::uint(num(report.a_libraries))),
            ]),
        ),
        (
            "b".to_owned(),
            Value::Obj(vec![
                ("label".to_owned(), Value::text(&report.b_label)),
                ("entries".to_owned(), Value::uint(num(report.b_entries))),
                ("libraries".to_owned(), Value::uint(num(report.b_libraries))),
            ]),
        ),
        (
            "catalog_divergence".to_owned(),
            Value::opt_text(report.catalog_divergence.as_deref()),
        ),
        (
            "entry_divergence".to_owned(),
            Value::opt_text(report.entry_divergence.as_deref()),
        ),
        (
            "libraries".to_owned(),
            Value::Arr(report.libraries.iter().map(library_diff_json).collect()),
        ),
    ]))
}

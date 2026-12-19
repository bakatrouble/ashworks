#![expect(
    clippy::format_push_string,
    reason = "emitter assembly mirrors the reference Java StringBuilder appends"
)]
//! JSON document-model emission (`asdoc-model.json`): the full model
//! in deterministic field order, hand-escaped (no serde dependency —
//! the shape is ours, not the reference's; the reference JSON
//! equivalent is `toplevel.xml`).

use crate::asdoc::model::{
    Access, DocComment, Document, Member, Metadata, NamespaceDef, PackageDef, TypeDef,
};

/// Render the document as JSON text (2-space indent, trailing newline).
#[must_use]
pub fn emit_json(doc: &Document) -> String {
    let mut out = String::from("{\n  \"packages\": [");
    let mut first_pkg = true;
    for pkg in &doc.packages {
        if !first_pkg {
            out.push(',');
        }
        first_pkg = false;
        out.push_str("\n    ");
        write_package(&mut out, pkg, 4);
    }
    out.push_str(if doc.packages.is_empty() {
        "]\n}\n"
    } else {
        "\n  ]\n}\n"
    });
    out
}

fn write_package(out: &mut String, pkg: &PackageDef, depth: usize) {
    let pad = " ".repeat(depth);
    let inner = " ".repeat(depth + 2);
    out.push_str("{\n");
    out.push_str(&format!("{inner}\"name\": {},\n", quoted(&pkg.name)));
    out.push_str(&format!("{inner}\"doc\": "));
    write_doc(out, &pkg.doc, depth + 2);
    out.push_str(",\n");
    out.push_str(&format!("{inner}\"types\": ["));
    let mut first = true;
    for ty in &pkg.types {
        if !first {
            out.push(',');
        }
        first = false;
        out.push_str("\n    ");
        write_type(out, ty, depth + 4);
    }
    out.push_str(if pkg.types.is_empty() {
        "],\n"
    } else {
        "\n    ],\n"
    });
    out.push_str(&format!("{inner}\"members\": ["));
    let mut first = true;
    for member in &pkg.members {
        if !first {
            out.push(',');
        }
        first = false;
        out.push_str(&format!("\n      {}", member_json(member, depth + 6)));
    }
    out.push_str(if pkg.members.is_empty() {
        "],\n"
    } else {
        "\n    ],\n"
    });
    out.push_str(&format!("{inner}\"namespaces\": ["));
    let mut first = true;
    for ns in &pkg.namespaces {
        if !first {
            out.push(',');
        }
        first = false;
        out.push_str(&format!("\n      {}", namespace_json(ns, depth + 6)));
    }
    out.push_str(if pkg.namespaces.is_empty() {
        "]\n"
    } else {
        "\n    ]\n"
    });
    out.push_str(&format!("{pad}}}"));
}

fn write_type(out: &mut String, ty: &TypeDef, _depth: usize) {
    out.push('{');
    field(out, true, "name", &quoted(&ty.name));
    field(out, false, "kind", &quoted(ty.kind.as_str()));
    field(out, false, "fullname", &quoted(&ty.fullname()));
    field(out, false, "package", &quoted(&ty.package));
    field(out, false, "access", &quoted(ty.access.as_str()));
    field(out, false, "is_final", &ty.is_final.to_string());
    field(out, false, "is_dynamic", &ty.is_dynamic.to_string());
    field(out, false, "base", &opt_quoted(ty.base.as_deref()));
    field(out, false, "interfaces", &string_array(&ty.interfaces));
    field(out, false, "bases", &string_array(&ty.bases));
    field(out, false, "source_file", &quoted(&ty.source_file));
    field(out, false, "metadata", &metadata_array(&ty.metadata));
    out.push_str(", \"doc\": ");
    write_doc(out, &ty.doc, 0);
    out.push_str(", \"members\": [");
    let mut first = true;
    for member in &ty.members {
        if !first {
            out.push(',');
        }
        first = false;
        out.push(' ');
        out.push_str(&member_json(member, 0));
    }
    out.push_str("] }");
}

fn member_json(member: &Member, _depth: usize) -> String {
    let mut out = String::from("{");
    field(&mut out, true, "name", &quoted(&member.name));
    field(&mut out, false, "kind", &quoted(member.kind.as_str()));
    field(&mut out, false, "access", &quoted(member.access.as_str()));
    field(&mut out, false, "is_static", &member.is_static.to_string());
    field(&mut out, false, "is_final", &member.is_final.to_string());
    field(
        &mut out,
        false,
        "is_override",
        &member.is_override.to_string(),
    );
    field(&mut out, false, "is_const", &member.is_const.to_string());
    field(&mut out, false, "type", &opt_quoted(member.ty.as_deref()));
    field(
        &mut out,
        false,
        "default",
        &opt_quoted(member.default.as_deref()),
    );
    out.push_str(", \"params\": [");
    let mut first = true;
    for param in &member.params {
        if !first {
            out.push_str(", ");
        }
        first = false;
        let mut p = String::from("{");
        field(&mut p, true, "name", &quoted(&param.name));
        field(&mut p, false, "type", &opt_quoted(param.ty.as_deref()));
        field(&mut p, false, "rest", &param.rest.to_string());
        field(
            &mut p,
            false,
            "default",
            &opt_quoted(param.default.as_deref()),
        );
        p.push_str(" }");
        out.push_str(&p);
    }
    out.push(']');
    field(
        &mut out,
        false,
        "metadata",
        &metadata_array(&member.metadata),
    );
    out.push_str(", \"doc\": ");
    let mut doc_text = String::new();
    write_doc(&mut doc_text, &member.doc, 0);
    out.push_str(&doc_text);
    out.push_str(" }");
    out
}

fn namespace_json(ns: &NamespaceDef, _depth: usize) -> String {
    let mut out = String::from("{");
    field(&mut out, true, "name", &quoted(&ns.name));
    field(&mut out, false, "access", &quoted(ns.access.as_str()));
    out.push_str(", \"doc\": ");
    let mut doc_text = String::new();
    write_doc(&mut doc_text, &ns.doc, 0);
    out.push_str(&doc_text);
    out.push_str(" }");
    out
}

fn write_doc(out: &mut String, doc: &DocComment, _depth: usize) {
    out.push('{');
    field(out, true, "description", &quoted(&doc.description));
    out.push_str(", \"tags\": [");
    let mut first = true;
    for tag in &doc.tags {
        if !first {
            out.push_str(", ");
        }
        first = false;
        let mut t = String::from("{");
        field(&mut t, true, "name", &quoted(&tag.name));
        field(&mut t, false, "value", &quoted(&tag.value));
        t.push_str(" }");
        out.push_str(&t);
    }
    out.push_str("] }");
}

fn metadata_array(metadata: &[Metadata]) -> String {
    let items: Vec<String> = metadata
        .iter()
        .map(|meta| {
            let mut out = String::from("{");
            field(&mut out, true, "name", &quoted(&meta.name));
            out.push_str(", \"args\": [");
            let mut first = true;
            for arg in &meta.args {
                if !first {
                    out.push_str(", ");
                }
                first = false;
                let mut a = String::from("{");
                field(&mut a, true, "key", &opt_quoted(arg.key.as_deref()));
                field(&mut a, false, "value", &quoted(&arg.value));
                a.push_str(" }");
                out.push_str(&a);
            }
            out.push_str("] }");
            out
        })
        .collect();
    format!("[{}]", items.join(", "))
}

fn string_array(values: &[String]) -> String {
    let items: Vec<String> = values.iter().map(|v| quoted(v)).collect();
    format!("[{}]", items.join(", "))
}

fn field(out: &mut String, first: bool, name: &str, value: &str) {
    if !first {
        out.push(',');
    }
    out.push_str(&format!(" \"{name}\": {value}"));
}

fn opt_quoted(value: Option<&str>) -> String {
    value.map_or_else(|| "null".to_string(), quoted)
}

/// JSON string literal with control-character escaping.
fn quoted(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Access spelling helper kept public for tests/diagnostics.
#[must_use]
pub fn access_name(access: &Access) -> &str {
    access.as_str()
}

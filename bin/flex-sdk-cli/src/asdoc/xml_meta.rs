#![expect(
    clippy::format_push_string,
    reason = "emitter assembly mirrors the reference Java StringBuilder appends"
)]
//! `<metadata>` block rendering for `toplevel.xml`
//! (`TopLevelGenerator.emitMetadata`, `TopLevelGenerator.java:149-294`).
//! Emits the generic argument sweep (`key='value'`); the reference's
//! specialized metadata attributes and comment-capable blocks are a
//! documented gap (see `docs/workflow/asdoc.md`).

use crate::asdoc::model::DocComment;
use crate::asdoc::xml_genco::{append_tag, esc_attr};

/// Tag emission order (`ClassTable.getAllTags`).
const TAG_ORDER: &[&str] = &[
    "author",
    "copy",
    "default",
    "event",
    "eventType",
    "example",
    "helpid",
    "includeExample",
    "internal",
    "langversion",
    "param",
    "playerversion",
    "productversion",
    "since",
    "return",
    "see",
    "throws",
    "tiptext",
    "toolversion",
    "inheritDoc",
    "private",
    "review",
];

const BOOLEAN_TAGS: &[&str] = &["inheritDoc", "private", "review"];

pub(crate) fn emit_tags(out: &mut String, doc: &DocComment) {
    for name in TAG_ORDER {
        let boolean = BOOLEAN_TAGS.contains(name);
        for tag in doc.tags.iter().filter(|tag| tag.name == *name) {
            let value = if boolean { "" } else { tag.value.as_str() };
            append_tag(out, name, value);
        }
    }
    for tag in &doc.tags {
        if !TAG_ORDER.contains(&tag.name.as_str()) {
            append_tag(out, &tag.name, &tag.value);
        }
    }
}

pub(crate) fn emit_metadata(
    out: &mut String,
    metadata: &[crate::asdoc::model::Metadata],
    owner: &str,
) {
    for meta in metadata {
        out.push_str("\n<metadata>\n\t");
        let mut attrs: Vec<(&str, String)> = vec![("owner", owner.to_string())];
        let mut fallback = format!("<{} owner='{}' ", meta.name, esc_attr(owner));
        for arg in &meta.args {
            if let Some(key) = &arg.key {
                attrs.push((key, arg.value.clone()));
                fallback.push_str(&format!("{}='{}' ", esc_attr(key), esc_attr(&arg.value)));
            } else {
                attrs.push(("value", arg.value.clone()));
                fallback.push_str(&format!("value='{}' ", esc_attr(&arg.value)));
            }
        }
        fallback.push('>');
        out.push_str(&crate::asdoc::xml_genco::open_or(
            &meta.name, &attrs, fallback,
        ));
        out.push_str(&format!("\n\t</{}>\n</metadata>", meta.name));
    }
}

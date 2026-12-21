//! `<metadata>` block rendering for `toplevel.xml`
//! (`TopLevelGenerator.emitMetadata`, `TopLevelGenerator.java:149-294`).
//! Emits the generic argument sweep (`key='value'`); the reference's
//! specialized metadata attributes and comment-capable blocks are a
//! documented gap.

use crate::model::DocComment;
use crate::xml_genco::append_tag;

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

pub(crate) fn emit_metadata(out: &mut String, metadata: &[crate::model::Metadata], owner: &str) {
    for meta in metadata {
        out.push('\n');
        out.push_str(&crate::xml_genco::open_tag("metadata", &[]));
        out.push_str("\n\t");
        let mut attrs: Vec<(&str, String)> = vec![("owner", owner.to_string())];
        for arg in &meta.args {
            if let Some(key) = &arg.key {
                attrs.push((key, arg.value.clone()));
            } else {
                attrs.push(("value", arg.value.clone()));
            }
        }
        out.push_str(&crate::xml_genco::open_tag(&meta.name, &attrs));
        out.push_str("\n\t");
        out.push_str(&crate::xml_genco::close_tag(&meta.name));
        out.push('\n');
        out.push_str(&crate::xml_genco::close_tag("metadata"));
    }
}

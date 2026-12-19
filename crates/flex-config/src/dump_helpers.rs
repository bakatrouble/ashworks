//! Shared dump renderers for the FLEX-316 slice-2 sections
//! (see [`super::sections`]): guarded usage->element switches
//! and element-form replacements. Split from `dump_sections`
//! for the layout cap; application lives in `dump_sections`
//! (compiler arms) and `dump_top` (top-level arms).

use std::fmt::Write as _;

use super::file::usage_block_range;
use super::{Source, Tracked};

pub(crate) fn is_set<T>(tracked: &Tracked<T>) -> bool {
    tracked.source != Source::Defaults
}

/// Usage-form string single -> element form.
pub(crate) fn switch_string(
    out: &mut String,
    name: &str,
    fullname: &str,
    indent: usize,
    value: Option<&Tracked<String>>,
) {
    let Some(tracked) = value else { return };
    if !is_set(tracked) {
        return;
    }
    let Some(block) = usage_block_range(out, fullname) else {
        return;
    };
    let pad = " ".repeat(indent);
    out.replace_range(block, &format!("{pad}<{name}>{}</{name}>\n", tracked.value));
}

/// Element-form value replacement, only when set by a non-default
/// layer (the template's SDK rendering otherwise stands).
pub(crate) fn replace_when_set(out: &mut String, name: &str, value: &str) {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let Some(open_at) = out.find(&open) else {
        return;
    };
    let inner_start = open_at + open.len();
    let Some(close_rel) = out[inner_start..].find(&close) else {
        return;
    };
    let inner_end = inner_start + close_rel;
    if out[inner_start..inner_end].contains('<') {
        return;
    }
    out.replace_range(inner_start..inner_end, value);
}

pub(crate) fn replace_string_when_set(
    out: &mut String,
    name: &str,
    value: Option<&Tracked<String>>,
) {
    if let Some(tracked) = value
        && is_set(tracked)
    {
        replace_when_set(out, name, &tracked.value);
    }
}

pub(crate) fn replace_bool_when_set(out: &mut String, name: &str, tracked: &Tracked<bool>) {
    if is_set(tracked) {
        replace_when_set(out, name, &tracked.value.to_string());
    }
}

/// Element-form replacement scoped after a section marker (the
/// `<metadata>` block: bare names like `<title>` also occur in
/// usage comments elsewhere in the template).
pub(crate) fn replace_in_section(out: &mut String, section_open: &str, name: &str, value: &str) {
    let Some(section_at) = out.find(section_open) else {
        return;
    };
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let Some(rel) = out[section_at..].find(&open) else {
        return;
    };
    let inner_start = section_at + rel + open.len();
    let Some(close_rel) = out[inner_start..].find(&close) else {
        return;
    };
    let inner_end = inner_start + close_rel;
    if out[inner_start..inner_end].contains('<') {
        return;
    }
    out.replace_range(inner_start..inner_end, value);
}

/// Usage-form list -> wrapper element with one child per value.
pub(crate) fn switch_list(
    out: &mut String,
    wrapper: &str,
    child: &str,
    fullname: &str,
    indent: usize,
    tracked: &Tracked<Vec<String>>,
) {
    if !is_set(tracked) || tracked.value.is_empty() {
        return;
    }
    let Some(block) = usage_block_range(out, fullname) else {
        return;
    };
    let pad = " ".repeat(indent);
    let inner_pad = " ".repeat(indent + 3);
    let mut rendered = format!("{pad}<{wrapper}>\n");
    for value in &tracked.value {
        let _ = writeln!(rendered, "{inner_pad}<{child}>{value}</{child}>");
    }
    let _ = writeln!(rendered, "{pad}</{wrapper}>");
    out.replace_range(block, &rendered);
}

/// Usage-form repeated single elements -> one element per value.
pub(crate) fn switch_repeated(
    out: &mut String,
    element: &str,
    fullname: &str,
    indent: usize,
    tracked: &Tracked<Vec<String>>,
) {
    if !is_set(tracked) || tracked.value.is_empty() {
        return;
    }
    let Some(block) = usage_block_range(out, fullname) else {
        return;
    };
    let pad = " ".repeat(indent);
    let mut rendered = String::new();
    for value in &tracked.value {
        let _ = writeln!(rendered, "{pad}<{element}>{value}</{element}>");
    }
    out.replace_range(block, &rendered);
}

/// Usage-form composite blocks -> one block per value, rendered
/// by `render` from the comma-split occurrence parts.
pub(crate) fn switch_composite(
    out: &mut String,
    fullname: &str,
    indent: usize,
    tracked: &Tracked<Vec<String>>,
    render: impl Fn(&[&str], usize) -> String,
) {
    if !is_set(tracked) || tracked.value.is_empty() {
        return;
    }
    let Some(block) = usage_block_range(out, fullname) else {
        return;
    };
    let mut rendered = String::new();
    for value in &tracked.value {
        let parts: Vec<&str> = value.split(',').collect();
        rendered.push_str(&render(&parts, indent));
    }
    out.replace_range(block, &rendered);
}

/// Element-form list (template carries SDK values): replace the
/// wrapper's inner children when set.
pub(crate) fn replace_list_when_set(
    out: &mut String,
    wrapper: &str,
    child: &str,
    indent: usize,
    tracked: &Tracked<Vec<String>>,
) {
    if !is_set(tracked) {
        return;
    }
    let pad = " ".repeat(indent);
    let open = format!("{pad}<{wrapper}>\n");
    let close = format!("{pad}</{wrapper}>\n");
    let (Some(open_at), Some(close_at)) = (out.find(&open), out.find(&close)) else {
        return;
    };
    let inner_pad = " ".repeat(indent + 3);
    let mut inner = String::new();
    for value in &tracked.value {
        let _ = writeln!(inner, "{inner_pad}<{child}>{value}</{child}>");
    }
    out.replace_range(open_at + open.len()..close_at, &inner);
}

pub(crate) fn split_first<'a>(parts: &'a [&'a str]) -> (&'a str, &'a [&'a str]) {
    parts
        .split_first()
        .map_or(("", &[]), |(first, rest)| (*first, rest))
}

/// `<define><name/><value/>*</define>` per occurrence.
pub(crate) fn render_define(parts: &[&str], indent: usize) -> String {
    let pad = " ".repeat(indent);
    let inner = " ".repeat(indent + 3);
    let (name, values) = split_first(parts);
    let mut out = format!("{pad}<define>\n{inner}<name>{name}</name>\n");
    for value in values {
        let _ = writeln!(out, "{inner}<value>{value}</value>");
    }
    let _ = writeln!(out, "{pad}</define>");
    out
}

/// `<frame><label/><classname/>*</frame>` per occurrence.
pub(crate) fn render_frame(parts: &[&str], indent: usize) -> String {
    let pad = " ".repeat(indent);
    let inner = " ".repeat(indent + 3);
    let (label, classnames) = split_first(parts);
    let mut out = format!("{pad}<frame>\n{inner}<label>{label}</label>\n");
    for classname in classnames {
        let _ = writeln!(out, "{inner}<classname>{classname}</classname>");
    }
    let _ = writeln!(out, "{pad}</frame>");
    out
}

/// Composite with a wrapper-named first child and repeated
/// second children (localized metadata, language-range,
/// application-domain): `<wrapper><first/><second/>*</wrapper>`.
pub(crate) fn render_composite(
    wrapper: &'static str,
    first_tag: &'static str,
    second_tag: &'static str,
) -> impl Fn(&[&str], usize) -> String {
    fn build(
        parts: &[&str],
        indent: usize,
        wrapper: &str,
        first_tag: &str,
        second_tag: &str,
    ) -> String {
        let pad = " ".repeat(indent);
        let inner = " ".repeat(indent + 3);
        let (first, rest) = split_first(parts);
        let mut out = format!("{pad}<{wrapper}>\n{inner}<{first_tag}>{first}</{first_tag}>\n");
        for part in rest {
            let _ = writeln!(out, "{inner}<{second_tag}>{part}</{second_tag}>");
        }
        let _ = writeln!(out, "{pad}</{wrapper}>");
        out
    }
    move |parts, indent| build(parts, indent, wrapper, first_tag, second_tag)
}

/// `<namespaces>` element-form block replacement.
pub(crate) fn replace_namespaces(out: &mut String, tracked: &Tracked<Vec<String>>) {
    if !is_set(tracked) {
        return;
    }
    let open = "      <namespaces>\n";
    let close = "      </namespaces>\n";
    let (Some(open_at), Some(close_at)) = (out.find(open), out.find(close)) else {
        return;
    };
    let mut rendered = String::from(open);
    for value in &tracked.value {
        let parts: Vec<&str> = value.split(',').collect();
        let (uri, rest) = split_first(&parts);
        let manifest = rest.first().copied().unwrap_or_default();
        rendered.push_str("         <namespace>\n");
        let _ = writeln!(rendered, "            <uri>{uri}</uri>");
        let _ = writeln!(rendered, "            <manifest>{manifest}</manifest>");
        rendered.push_str("         </namespace>\n");
    }
    rendered.push_str(close);
    out.replace_range(open_at..close_at + close.len(), &rendered);
}

/// Repeated `<runtime-shared-library-path>` element-form blocks:
/// when set, all template blocks collapse to the value's blocks.
pub(crate) fn replace_rsl_paths(out: &mut String, tracked: &Tracked<Vec<String>>) {
    if !is_set(tracked) || tracked.value.is_empty() {
        return;
    }
    let open = "   <runtime-shared-library-path>\n";
    let close = "   </runtime-shared-library-path>\n";
    let Some(first) = out.find(open) else {
        return;
    };
    while let Some(at) = out.find(open) {
        let Some(rel) = out[at..].find(close) else {
            break;
        };
        out.replace_range(at..at + rel + close.len(), "");
    }
    let mut rendered = String::new();
    for value in &tracked.value {
        let parts: Vec<&str> = value.split(',').collect();
        let (path, urls) = split_first(&parts);
        rendered.push_str(open);
        let _ = writeln!(rendered, "      <path-element>{path}</path-element>");
        for url in urls {
            let _ = writeln!(rendered, "      <rsl-url>{url}</rsl-url>");
        }
        rendered.push_str(close);
    }
    out.insert_str(first, &rendered);
}

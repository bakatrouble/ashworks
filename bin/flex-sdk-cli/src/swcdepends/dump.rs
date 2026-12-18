//! `FileConfigurator.formatBuffer` port (`-dump-config`):
//! the `<flex-config>` tree over every non-hidden displayed
//! var, children sorted by short name (`TreeMap`), unset vars
//! rendered as usage comments, set vars with their raw stored
//! (unexpanded) values.

use std::collections::BTreeMap;

use crate::swcdepends::config::{Buffer, VarInfo, var_infos};
use crate::swcdepends::javahash::java_string_cmp;

struct Node {
    fullname: String,
    shortname: String,
    info: Option<VarInfo>,
    /// `(arg_count == 1 ? inline : per-arg)` raw stored values.
    values: Option<Vec<Vec<String>>>,
    children: Option<BTreeMap<String, Node>>,
}

impl Node {
    fn child_config(shortname: &str, fullname: String) -> Self {
        Node {
            fullname,
            shortname: shortname.to_string(),
            info: None,
            values: None,
            children: Some(BTreeMap::new()),
        }
    }
    fn leaf(info: VarInfo, shortname: &str, values: Option<Vec<Vec<String>>>) -> Self {
        Node {
            fullname: info.name.to_string(),
            shortname: shortname.to_string(),
            info: Some(info),
            values,
            children: None,
        }
    }
}

fn class_to_arg_name(type_name: &str) -> &'static str {
    match type_name {
        "Int" => "int",
        "Long" => "long",
        "Bool" => "boolean",
        _ => "string",
    }
}

fn add_node(buf: &Buffer, var: &str, info: &VarInfo, root: &mut Node) {
    let mut name = String::new();
    let mut current: &mut Node = root;
    for token in var.split('.') {
        if name.is_empty() {
            name = token.to_string();
        } else {
            name.push('.');
            name.push_str(token);
        }
        if buf.is_child_config(&name) {
            let children = current.children.get_or_insert_with(BTreeMap::new);
            current = children
                .entry(token.to_string())
                .or_insert_with(|| Node::child_config(token, name.clone()));
        } else {
            let values = buf
                .var_values(var)
                .map(|vals| vals.iter().map(|v| v.args.clone()).collect::<Vec<_>>());
            let children = current.children.get_or_insert_with(BTreeMap::new);
            children.insert(token.to_string(), Node::leaf(*info, token, values));
            return;
        }
    }
}

const PAD: &str = "   ";

/// `FileConfigurator.formatBuffer1`.
fn render(node: &Node, indent: &str, out: &mut dyn std::fmt::Write) {
    let _ = writeln!(out, "{indent}<{}>", node.shortname);
    if let Some(children) = &node.children {
        // TreeMap<String, _> natural order is Java String
        // compareTo over the short-name keys.
        let mut entries: Vec<&Node> = children.values().collect();
        entries.sort_by(|a, b| java_string_cmp(&a.shortname, &b.shortname));
        for child in entries {
            if child.children.is_some() {
                let nested = format!("{indent}{PAD}");
                render(child, &nested, out);
            } else {
                render_leaf(child, indent, out);
            }
        }
    }
    let _ = writeln!(out, "{indent}</{}>", node.shortname);
}

fn render_leaf(node: &Node, indent: &str, out: &mut dyn std::fmt::Write) {
    let Some(info) = &node.info else {
        return;
    };
    let desc = info.description;
    if !desc.is_empty() {
        let _ = writeln!(out, "{indent}{PAD}<!-- {}: {}-->", node.fullname, desc);
    }
    if let Some(values) = &node.values
        && info.is_displayed()
    {
        let mut newline = false;
        for cv_args in values {
            let _ = write!(out, "{indent}{PAD}<{}>", node.shortname);
            for (argc, arg) in cv_args.iter().enumerate() {
                if info.arg_count == 1 {
                    let _ = write!(out, "{arg}");
                    break;
                }
                let argname = info.arg_name(argc);
                newline = true;
                let _ = write!(out, "\n{indent}{PAD}{PAD}<{argname}>{arg}</{argname}>");
            }
            if newline {
                let _ = write!(out, "\n{indent}{PAD}");
            }
            let _ = writeln!(out, "</{}>", node.shortname);
        }
        return;
    }
    let _ = writeln!(out, "{indent}{PAD}<!-- {} usage:", node.fullname);
    let _ = write!(out, "{indent}{PAD}<{}>", node.shortname);
    let mut newline = false;
    let mut i = 0usize;
    loop {
        if info.arg_count == 1 {
            let _ = write!(out, "{}", info.arg_name(i));
            break;
        }
        let argname = info.arg_name(i);
        let _ = write!(
            out,
            "\n{indent}{PAD}{PAD}<{argname}>{}</{argname}>",
            usage_arg_type(info, i)
        );
        newline = true;
        if info.arg_count == -1 {
            if i > 0 {
                let next = info.arg_name(i + 1);
                let found = (0..=i).any(|j| info.arg_name(j) == next);
                if found {
                    break;
                }
            }
        } else if i64::try_from(i).unwrap_or(0) >= i64::from(info.arg_count) {
            break;
        }
        i += 1;
    }
    if newline {
        let _ = write!(out, "\n{indent}{PAD}");
    }
    let _ = writeln!(out, "</{}>", node.shortname);
    let _ = writeln!(out, "{indent}{PAD}-->");
}

fn usage_arg_type(info: &VarInfo, i: usize) -> &'static str {
    let t = info
        .arg_types
        .get(i)
        .or_else(|| info.arg_types.last())
        .copied()
        .unwrap_or("Str");
    class_to_arg_name(t)
}

/// `FileConfigurator.formatBuffer(cfgbuf, "flex-config", ...)`.
#[must_use]
pub fn format_buffer(buf: &Buffer) -> String {
    let mut root = Node {
        fullname: String::new(),
        shortname: "flex-config".to_string(),
        info: None,
        values: None,
        children: Some(BTreeMap::new()),
    };
    for info in var_infos() {
        if info.is_hidden() || !info.is_displayed() {
            continue;
        }
        add_node(buf, info.name, &info, &mut root);
    }
    let mut out = String::new();
    render(&root, "", &mut out);
    out
}

//! `createText()` body generation (delta in `super::text`).

use super::handler::add_handler_decl;
use super::text::{TextChild, TextTree, assign_stmt, call_stmt, ident, member, quoted};
use super::textattrs::{AttrAction, VarKind, classify_attr};
use ash_ast::as3::ast::Attrs;
use ash_ast::as3::ast::{
    Expr, ExprKind, MetaData, MetaItem, Stmt, StmtKind, TypeRef, VarBinding, VarDef,
};
use ash_ids::Symbol;
use std::collections::HashMap;

fn new_expr(class: &str) -> Expr {
    Expr::spanless(ExprKind::New {
        callee: Box::new(ident(class)),
        args: Vec::new(),
    })
}

fn array_expr() -> Expr {
    Expr::spanless(ExprKind::Array(Vec::new()))
}

/// Parse an unquoted carrier fragment (`12`, `-1`, `0.5`) to an
/// expression AST; verbatim raw-text fallback if it does not parse.
fn unquoted_expr(value: &str) -> Expr {
    let src = format!("var __fxg_v = {value};");
    if let Ok(program) = ash_asc_parser::parser::parse(&src)
        && program.statements.len() == 1
        && let Some(StmtKind::Var(def)) = program.statements.first().map(|s| &s.kind)
        && let [binding] = def.bindings.as_slice()
        && let Some(init) = &binding.init
    {
        return init.clone();
    }
    Expr::spanless(ExprKind::Placeholder(value.to_string()))
}

#[derive(Debug, Default)]
struct Vars {
    counts: HashMap<VarKind, usize>,
    img_embeds: usize,
    class_buf: Vec<Stmt>,
}

struct VarInfo {
    element_var: String,
    content_var: Option<String>,
    children_var: Option<&'static str>,
    class: &'static str,
    declared: bool,
}

impl Vars {
    fn set_var(&mut self, kind: VarKind) -> VarInfo {
        let (class, elem_base, content_base, children_var, reusable) = kind.info();
        let count = self.counts.entry(kind).or_insert(0);
        *count += 1;
        let count = *count;
        if reusable {
            VarInfo {
                element_var: elem_base.to_string(),
                content_var: content_base.map(str::to_string),
                children_var,
                class,
                declared: count <= 1,
            }
        } else {
            VarInfo {
                element_var: format!("{elem_base}{count}"),
                content_var: content_base.map(|base| format!("{base}{count}")),
                children_var,
                class,
                declared: true,
            }
        }
    }
}

/// Java `parseSource` (`:1494-1518`): trim, unwrap `@Embed('…')`.
/// Resolver step not ported; ASC resolves relative to the unit.
fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

fn parse_source(source: &str) -> String {
    let trim = java_trim;
    let s = trim(source);
    if let Some(rest) = s.strip_prefix("@Embed(") {
        let s = trim(rest);
        let s = s.strip_suffix(')').map_or(s, trim);
        let s = if s.len() >= 2 && s.starts_with('\'') && s.ends_with('\'') {
            trim(&s[1..s.len() - 1])
        } else {
            s
        };
        s.to_string()
    } else {
        s.to_string()
    }
}

/// Attribute emission in document order, deduped like `Map.put`.
fn generate_attributes(
    node: &TextTree,
    kind: VarKind,
    info: &VarInfo,
    vars: &mut Vars,
    stmts: &mut Vec<Stmt>,
) {
    let mut keys: Vec<String> = Vec::new();
    let mut values: HashMap<String, String> = HashMap::new();
    for (name, value) in &node.attrs {
        if !values.contains_key(name) {
            keys.push(name.clone());
        }
        values.insert(name.clone(), value.clone());
    }
    // Img embed hack (`:988-1018`): [Embed] var + assignment first.
    let mut source_consumed = false;
    if kind == VarKind::Img
        && let Some(raw_source) = values.get("source")
    {
        let resolved = parse_source(raw_source).replace('\\', "/");
        let var = format!("img{}", vars.img_embeds);
        vars.img_embeds += 1;
        let decl = Stmt::new(StmtKind::Var(
            VarDef::new(
                false,
                vec![
                    VarBinding::new(Symbol::intern(&var))
                        .with_type(Some(TypeRef::simple_spanless("Class"))),
                ],
            )
            .with_attrs(Attrs::from_strs(&["private", "static"]))
            .with_metadata(vec![MetaData::new(
                "Embed",
                vec![MetaItem::key_value("source", resolved)],
            )]),
        ));
        vars.class_buf.push(decl);
        stmts.push(assign_stmt(
            member(&ident(&info.element_var), "source"),
            ident(&var),
        ));
        source_consumed = true;
    }
    for name in &keys {
        if source_consumed && name == "source" {
            continue;
        }
        let value = &values[name.as_str()];
        let target = member(&ident(&info.element_var), name);
        match classify_attr(kind, name) {
            AttrAction::DirectQuoted => {
                stmts.push(assign_stmt(target, quoted(value)));
            }
            AttrAction::DirectUnquoted => {
                stmts.push(assign_stmt(target, unquoted_expr(value)));
            }
            AttrAction::Style => {
                stmts.push(call_stmt(
                    &member(&ident(&info.element_var), "setStyle"),
                    &[quoted(name), quoted(value)],
                ));
            }
            AttrAction::Skip => {}
        }
    }
}

fn kind_of(name: &str) -> Option<VarKind> {
    match name {
        "p" => Some(VarKind::Paragraph),
        "div" => Some(VarKind::Div),
        "span" => Some(VarKind::Span),
        "a" => Some(VarKind::Link),
        "tab" => Some(VarKind::Tab),
        "tcy" => Some(VarKind::Tcy),
        "img" => Some(VarKind::Img),
        _ => None,
    }
}

fn flatten_content<'a>(children: &'a [TextChild], out: &mut Vec<&'a TextChild>) {
    for child in children {
        match child {
            TextChild::Elem(node) if node.name == "content" => {
                flatten_content(&node.children, out);
            }
            other => out.push(other),
        }
    }
}

fn is_property_name(name: &str) -> bool {
    matches!(
        name,
        "linkActiveFormat" | "linkHoverFormat" | "linkNormalFormat"
    )
}

/// Java `generateProperties` (`:936-968`): TLF var per property,
/// assigned to parent (via `textFlow` on RichText). `None` gates.
fn generate_properties(
    node: &TextTree,
    parent_var: &str,
    rich_text: bool,
    vars: &mut Vars,
    stmts: &mut Vec<Stmt>,
) -> Option<()> {
    for child in &node.children {
        let TextChild::Elem(prop) = child else {
            continue;
        };
        if !is_property_name(&prop.name) {
            continue;
        }
        let fmt_node = prop.children.iter().find_map(|c| match c {
            TextChild::Elem(e) if e.name == "TextLayoutFormat" => Some(e),
            _ => None,
        })?;
        let info = vars.set_var(VarKind::TextLayoutFormat);
        generate_node(fmt_node, VarKind::TextLayoutFormat, &info, vars, stmts)?;
        let target = if rich_text {
            member(&member(&ident(parent_var), "textFlow"), &prop.name)
        } else {
            member(&ident(parent_var), &prop.name)
        };
        stmts.push(assign_stmt(target, ident(&info.element_var)));
    }
    Some(())
}

/// Text pushes (`:842-847`): whitespace preserved, split at `\n`.
fn push_text_child(info: &VarInfo, text: &str, stmts: &mut Vec<Stmt>) -> Option<()> {
    let content = info.content_var.as_ref()?;
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut start = 0;
    for (i, c) in normalized.char_indices() {
        if c == '\n' && i > start {
            stmts.push(call_stmt(
                &member(&ident(content), "push"),
                &[quoted(&normalized[start..i])],
            ));
            start = i;
        }
    }
    if start < normalized.len() {
        stmts.push(call_stmt(
            &member(&ident(content), "push"),
            &[quoted(&normalized[start..])],
        ));
    }
    Some(())
}

/// Content children (property elements partitioned out).
fn content_children(node: &TextTree, is_text_root: bool) -> Option<Vec<TextChild>> {
    if is_text_root {
        for child in &node.children {
            if let TextChild::Text(t) = child
                && !t
                    .chars()
                    .all(|c| matches!(c, ' ' | '\t' | '\n' | '\x0b' | '\x0c' | '\r'))
            {
                return None;
            }
        }
    }
    Some(
        node.children
            .iter()
            .filter(|c| match c {
                TextChild::Text(_) => !is_text_root,
                // `<filters>` on the text root is a property
                // delegate, not TLF content; nested ones gate.
                TextChild::Elem(e) => {
                    !(is_property_name(&e.name) || (is_text_root && e.name == "filters"))
                }
            })
            .cloned()
            .collect(),
    )
}

/// Java `generateTextVariable`. `None` on contained gates.
fn generate_node(
    node: &TextTree,
    kind: VarKind,
    info: &VarInfo,
    vars: &mut Vars,
    stmts: &mut Vec<Stmt>,
) -> Option<()> {
    if info.declared {
        stmts.push(Stmt::new(StmtKind::Var(VarDef::new(
            false,
            vec![
                VarBinding::new(Symbol::intern(&info.element_var))
                    .with_type(Some(TypeRef::from_printed_spanless(info.class)))
                    .with_init(Some(new_expr(info.class))),
            ],
        ))));
    } else {
        stmts.push(assign_stmt(ident(&info.element_var), new_expr(info.class)));
    }
    if let Some(content) = &info.content_var {
        if info.declared {
            stmts.push(Stmt::new(StmtKind::Var(VarDef::new(
                false,
                vec![
                    VarBinding::new(Symbol::intern(content))
                        .with_type(Some(TypeRef::simple_spanless("Array")))
                        .with_init(Some(array_expr())),
                ],
            ))));
        } else {
            stmts.push(assign_stmt(ident(content), array_expr()));
        }
    }
    generate_attributes(node, kind, info, vars, stmts);
    // Properties before children, except on RichText (after
    // the content assignment, `:801-802,919-922`).
    let is_rich_text = node.name == "RichText";
    if !is_rich_text {
        generate_properties(node, &info.element_var, false, vars, stmts)?;
    }
    // Direct text under a text root: ignorable whitespace is
    // dropped; non-whitespace gates generation (see above).
    let is_text_root = matches!(node.name.as_str(), "RichText" | "TextGraphic");
    let content_owned = content_children(node, is_text_root)?;
    let mut flat: Vec<&TextChild> = Vec::new();
    flatten_content(&content_owned, &mut flat);
    for child in flat {
        match child {
            TextChild::Text(text) => {
                push_text_child(info, text, stmts)?;
            }
            TextChild::Elem(child_node) => {
                if child_node.name == "br" {
                    let content = info.content_var.as_ref()?;
                    stmts.push(call_stmt(
                        &member(&ident(content), "push"),
                        &[new_expr("BreakElement")],
                    ));
                    continue;
                }
                let child_kind = kind_of(&child_node.name)?;
                let child_info = vars.set_var(child_kind);
                let content = info.content_var.as_ref()?;
                generate_node(child_node, child_kind, &child_info, vars, stmts)?;
                stmts.push(call_stmt(
                    &member(&ident(content), "push"),
                    &[ident(&child_info.element_var)],
                ));
            }
        }
    }
    if let (Some(children_var), Some(content)) = (info.children_var, &info.content_var) {
        stmts.push(assign_stmt(
            member(&ident(&info.element_var), children_var),
            ident(content),
        ));
    }
    if is_rich_text {
        generate_properties(node, &info.element_var, true, vars, stmts)?;
    }
    Some(())
}

pub(crate) fn generate_rich_text_statements(root: &TextTree) -> Option<(Vec<Stmt>, Vec<Stmt>)> {
    let mut vars = Vars::default();
    let mut stmts: Vec<Stmt> = Vec::new();
    let info = vars.set_var(VarKind::RichText);
    generate_node(root, VarKind::RichText, &info, &mut vars, &mut stmts)?;
    stmts.push(assign_stmt(
        ident("_richTextComponent"),
        ident("textElement"),
    ));
    stmts.push(call_stmt(&ident("addChild"), &[ident("textElement")]));
    stmts.push(add_handler_decl());
    stmts.push(call_stmt(
        &ident("addEventListener"),
        &[
            member(&ident("Event"), "ADDED_TO_STAGE"),
            ident("addHandler"),
        ],
    ));
    Some((stmts, vars.class_buf))
}

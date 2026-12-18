//! FXG text wrapper generation (`FlexFXG2SWFTranscoder.flexText`
//! port): one generated `SpriteVisualElement` subclass per
//! `RichText`/`TextGraphic` element, building the ATE tree in
//! `createText()`; the SWF side keeps an empty frameless sprite
//! for the element (see `emit::emit_node`).
//!
//! Pinned from reference keep-generated output (Java
//! `flex2.compiler.fxg.FlexFXG2SWFTranscoder`, decompiled):
//! - The `_Text<digits>` class suffix is a per-document counter
//!   (`_Text0`, `_Text1`, … in document order). Phase-out: the
//!   reference appends an unseeded `java.util.Random.nextInt()`, so
//!   reference runs disagree with each other and the port used to
//!   mirror that nondeterminism; deterministic counters keep the
//!   names unique and valid while making output reproducible.
//!   Link-report canonicalization masks these names (blessed names
//!   are Random draws).
//! - Attribute emission is in document order, filtered by Type
//!   property/style classification (see `super::textgen`).
//! - Emission is genco-as3 items with crate-default formatting
//!   (FLEX-232). Delta vs the hand-built wrapper (formatting-
//!   only, same AS3): spaced type colon; braces on the header
//!   line, package contents indented; member blank lines
//!   dropped; setter doc `/** */` becomes `//` lines; shader
//!   import groups with the other imports. String literals:
//!   genco escaping (controls `\uXXXX` not Java's invalid-AS3
//!   `\x<dec>X`; backslash-u doubled, value-faithful); attr
//!   values escaped instead of raw-interpolated into quotes.
//!
//! Contained gates (generation returns no wrapper for the
//! element): blend/filter/mask ("advanced graphics") on the
//! text root, and unknown/nested content elements. Img embeds
//! generate `[Embed]` class vars (see `super::textgen`). The
//! ASC/linker plumbing
//! that compiles wrapper sources and registers their sprites is
//! outside this module (see `FxgTextWrapper` consumers).

use super::textgen::generate_rich_text_body;
use genco_as3::{
    CallItem, ClassItem, CommentItem, ExpressionStatementItem, FormatOptions, FunctionItem,
    NewItem, PackageItem, Parameter, SequenceItem, Tokens, UseNamespaceItem, VariableItem,
};

pub(crate) fn raw(text: &str) -> Tokens {
    let mut tokens = Tokens::new();
    tokens.append(text.to_string());
    tokens
}

pub(crate) fn ident(name: &str) -> Tokens {
    raw(name)
}

pub(crate) fn quoted(value: &str) -> Tokens {
    let mut tokens = Tokens::new();
    tokens.append(genco::tokens::quoted(value));
    tokens
}

pub(crate) fn member(object: &Tokens, name: &str) -> Tokens {
    // NOTE: not genco-as3 `MemberItem`, which parenthesizes
    // the object via `GroupItem` (`(spanElement).content`) on
    // every access; plain member tokens keep the reference
    // shape. Still token-stream emission, no string building.
    let mut tokens = Tokens::new();
    tokens.append(object.clone());
    tokens.append(".");
    tokens.append(name.to_string());
    tokens
}

fn expr_stmt(expression: &Tokens) -> Tokens {
    ExpressionStatementItem::tokens(expression)
}

pub(crate) fn assign_stmt(target: Tokens, value: Tokens) -> Tokens {
    let mut tokens = Tokens::new();
    tokens.append(target);
    tokens.append(" = ");
    tokens.append(value);
    expr_stmt(&tokens)
}

pub(crate) fn call_stmt(callee: &Tokens, arguments: &[Tokens]) -> Tokens {
    expr_stmt(&CallItem::tokens(callee, arguments))
}

fn push_line(tokens: &mut Tokens, item: &Tokens) {
    if !tokens.is_empty() {
        tokens.push();
    }
    tokens.append(item.clone());
}

/// One generated text wrapper class and its AS3 source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FxgTextWrapper {
    pub class_name: String,
    pub qualified_name: String,
    /// Generated unit name: qualified name as path plus `.as`.
    pub unit_name: String,
    pub source: String,
}

/// Owned text-preserving FXG tree (emit tree drops text events).
#[derive(Debug, Clone)]
pub(crate) struct TextTree {
    pub(crate) name: String,
    pub(crate) attrs: Vec<(String, String)>,
    pub(crate) children: Vec<TextChild>,
}

#[derive(Debug, Clone)]
pub(crate) enum TextChild {
    Elem(TextTree),
    Text(String),
}

/// Wrappers for every `RichText`/`TextGraphic` in the main
/// graphic (document order), `_Text<index>` suffixes.
#[must_use]
pub fn fxg_text_wrappers(bytes: &[u8], package: &str, class_name: &str) -> Vec<FxgTextWrapper> {
    let Ok(root) = parse_text_tree(bytes) else {
        return Vec::new();
    };
    let mut roots: Vec<&TextTree> = Vec::new();
    collect_text_roots(&root, &mut roots);
    let mut out = Vec::new();
    for (index, node) in roots.iter().enumerate() {
        let simple = format!("{class_name}_Text{index}");
        let Some(source) = generate_wrapper(node, package, &simple) else {
            continue;
        };
        let qualified = if package.is_empty() {
            simple.clone()
        } else {
            format!("{package}.{simple}")
        };
        let unit_name = format!("{}.as", qualified.replace('.', "/"));
        out.push(FxgTextWrapper {
            class_name: simple,
            qualified_name: qualified,
            unit_name,
            source,
        });
    }
    out
}

fn collect_text_roots<'a>(node: &'a TextTree, out: &mut Vec<&'a TextTree>) {
    match node.name.as_str() {
        "Library" | "Definition" | "Private" | "metadata" => {}
        "RichText" | "TextGraphic" => out.push(node),
        _ => {
            for child in &node.children {
                if let TextChild::Elem(child_node) = child {
                    collect_text_roots(child_node, out);
                }
            }
        }
    }
}

/// PixelBender shader class for a tier-2 `blendMode` (`:460-509`).
fn blend_shader(value: &str) -> Option<&'static str> {
    match value {
        "color" => Some("ColorShader"),
        "colorburn" => Some("ColorBurnShader"),
        "colordodge" => Some("ColorDodgeShader"),
        "exclusion" => Some("ExclusionShader"),
        "hue" => Some("HueShader"),
        "luminosity" => Some("LuminosityShader"),
        "saturation" => Some("SaturationShader"),
        "softlight" => Some("SoftLightShader"),
        _ => None,
    }
}

/// Java `flexText` wrapper assembly. `None` gates: a `mask`
/// child on the root, or a contained body gate. PixelBender
/// blend modes add shader import/`cacheAsBitmap`/`blendShader`.
fn generate_wrapper(node: &TextTree, package: &str, class_name: &str) -> Option<String> {
    let shader = node
        .attrs
        .iter()
        .find(|(k, _)| k == "blendMode")
        .and_then(|(_, v)| blend_shader(v));
    if node.children.iter().any(|c| match c {
        TextChild::Elem(e) => e.name == "mask",
        TextChild::Text(_) => false,
    }) {
        return None;
    }
    let (body, class_buf) = generate_rich_text_body(node)?;
    // Constructor (`FlexFXG2SWFTranscoder.java:591-606` shader arm).
    let mut ctor_stmts: Vec<Tokens> = vec![
        call_stmt(&ident("super"), &[]),
        assign_stmt(
            member(&ident("this"), "nestedSpriteVisualElement"),
            raw("true"),
        ),
    ];
    if let Some(shader) = shader {
        ctor_stmts.push(assign_stmt(
            member(&ident("this"), "cacheAsBitmap"),
            raw("true"),
        ));
        ctor_stmts.push(assign_stmt(
            member(&ident("this"), "blendShader"),
            NewItem::tokens(shader, &[]),
        ));
    }
    ctor_stmts.push(call_stmt(&ident("createText"), &[]));
    let ctor = FunctionItem::tokens(
        "public",
        class_name,
        &[],
        None,
        &SequenceItem::tokens(&ctor_stmts),
    );
    let rich_var = VariableItem::tokens(
        "private",
        false,
        "_richTextComponent",
        Some("RichText"),
        None,
    );
    let create_text = FunctionItem::tokens("private", "createText", &[], Some("void"), &body);
    let mut members = Tokens::new();
    push_line(&mut members, &ctor);
    push_line(&mut members, &rich_var);
    push_line(&mut members, &create_text);
    // Class-scope `[Embed]` vars splice here, before the
    // module-factory override (`FlexFXG2SWFTranscoder.java:636-639`).
    if !class_buf.is_empty() {
        push_line(&mut members, &class_buf);
    }
    push_line(&mut members, &module_factory_override());
    let class = ClassItem::tokens(
        "public",
        class_name,
        Some("SpriteVisualElement"),
        &[],
        &members,
    );
    let mut imports: Vec<&str> = vec![
        "flash.events.Event",
        "flashx.textLayout.elements.*",
        "flashx.textLayout.formats.TextLayoutFormat",
        "mx.core.IFlexModuleFactory",
        "mx.core.mx_internal",
        "spark.components.RichText",
        "spark.core.SpriteVisualElement",
    ];
    let shader_import;
    if let Some(shader) = shader {
        shader_import = format!("mx.graphics.shaderClasses.{shader}");
        imports.push(&shader_import);
    }
    let mut pkg_body = UseNamespaceItem::tokens("mx_internal");
    pkg_body.push();
    pkg_body.append(class);
    let tokens = PackageItem::tokens(package, &imports, &pkg_body);
    FormatOptions::default().format_file(&tokens).ok()
}

fn module_factory_override() -> Tokens {
    let component = ident("_richTextComponent");
    let call = |name: &str, args: &[Tokens]| call_stmt(&member(&component, name), args);
    let stmts: Vec<Tokens> = vec![
        assign_stmt(member(&ident("super"), "moduleFactory"), ident("factory")),
        call("regenerateStyleCache", &[raw("true")]),
        call("styleChanged", &[raw("null")]),
        call("stylesInitialized", &[]),
        call("validateProperties", &[]),
        call("validateSize", &[]),
        call("setLayoutBoundsSize", &[raw("NaN"), raw("NaN")]),
        call("validateDisplayList", &[]),
        call_stmt(&ident("invalidateSize"), &[]),
    ];
    let setter = FunctionItem::tokens(
        "override public",
        "set moduleFactory",
        &[Parameter {
            name: "factory",
            ty: Some("IFlexModuleFactory"),
            default: None,
        }],
        Some("void"),
        &SequenceItem::tokens(&stmts),
    );
    let mut tokens = Tokens::new();
    for line in [
        "@private",
        "Create a module factory override so we do not try to use a RichText's",
        "styles until we have a module factory. The module factory will tell us",
        "which style manager to use.",
    ] {
        push_line(&mut tokens, &CommentItem::tokens(line));
    }
    push_line(&mut tokens, &setter);
    tokens
}

fn local_name(raw: &str) -> &str {
    raw.rsplit(':').next().unwrap_or(raw)
}

fn parse_text_tree(bytes: &[u8]) -> Result<TextTree, String> {
    use quick_xml::Reader;
    use quick_xml::events::Event;
    let text = std::str::from_utf8(bytes).map_err(|e| format!("fxg must be UTF-8: {e}"))?;
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(false);
    let mut buf = Vec::new();
    let mut stack: Vec<TextTree> = Vec::new();
    let mut root: Option<TextTree> = None;
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                stack.push(TextTree {
                    name: local_name(e.name().as_ref()).to_string(),
                    attrs: element_attrs(&e)?,
                    children: Vec::new(),
                });
            }
            Ok(Event::Empty(e)) => {
                let node = TextTree {
                    name: local_name(e.name().as_ref()).to_string(),
                    attrs: element_attrs(&e)?,
                    children: Vec::new(),
                };
                push_node(&mut stack, &mut root, node)?;
            }
            Ok(Event::End(_)) => {
                let node = stack.pop().ok_or_else(|| "unbalanced FXG".to_string())?;
                push_node(&mut stack, &mut root, node)?;
            }
            Ok(Event::Text(e)) => {
                let decoded = quick_xml::escape::unescape(e.as_ref())
                    .map_err(|err| format!("fxg text escape: {err}"))?
                    .into_owned();
                push_text(&mut stack, decoded);
            }
            Ok(Event::CData(e)) => {
                push_text(&mut stack, e.as_ref().to_string());
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => return Err(format!("fxg xml: {e}")),
        }
        buf.clear();
    }
    if !stack.is_empty() {
        return Err("unclosed FXG elements".to_string());
    }
    root.ok_or_else(|| "empty FXG document".to_string())
}

fn push_node(
    stack: &mut [TextTree],
    root: &mut Option<TextTree>,
    node: TextTree,
) -> Result<(), String> {
    if let Some(top) = stack.last_mut() {
        top.children.push(TextChild::Elem(node));
        Ok(())
    } else if root.is_none() {
        *root = Some(node);
        Ok(())
    } else {
        Err("multiple FXG roots".to_string())
    }
}

fn push_text(stack: &mut [TextTree], text: String) {
    // No merging: each parser text event becomes its own child,
    // mirroring Java's per-`characters()` CDATA nodes
    // (`FXGSAXScanner.java:333-340`).
    if let Some(top) = stack.last_mut() {
        top.children.push(TextChild::Text(text));
    }
}

fn element_attrs(e: &quick_xml::events::BytesStart<'_>) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for a in e.attributes() {
        let a = a.map_err(|e| format!("fxg attr: {e}"))?;
        let key = local_name(a.key.as_ref()).to_string();
        if key == "xmlns" || key.starts_with("xmlns:") {
            continue;
        }
        let raw = a.value.into_owned();
        let value = quick_xml::escape::unescape(&raw)
            .map_err(|e| format!("fxg attr escape: {e}"))?
            .into_owned();
        out.push((key, value));
    }
    Ok(out)
}

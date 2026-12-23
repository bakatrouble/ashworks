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
//! - Emission is `ash-ast` construction printed through
//!   `ash-print` with crate-default formatting. Delta vs the
//!   hand-built wrapper (formatting-only, same AS3): spaced type
//!   colon; braces on the header line, package contents
//!   indented; member blank lines dropped; setter doc `/** */`
//!   becomes `//` lines; shader import groups with the other
//!   imports. String literals: canonical AST-printer escaping
//!   (controls `\uXXXX` not Java's invalid-AS3 `\x<dec>X`;
//!   backslash-u doubled, value-faithful); attr values escaped
//!   instead of raw-interpolated into quotes.
//!
//! Contained gates (generation returns no wrapper for the
//! element): blend/filter/mask ("advanced graphics") on the
//! text root, and unknown/nested content elements. Img embeds
//! generate `[Embed]` class vars (see `super::textgen`). The
//! ASC/linker plumbing
//! that compiles wrapper sources and registers their sprites is
//! outside this module (see `FxgTextWrapper` consumers).

use super::text_parse::parse_text_tree;
use super::textgen::generate_rich_text_statements;
use ash_ast::as3::Span;
use ash_ast::as3::ast::{
    AssignOp, Attrs, ClassDef, Expr, ExprKind, FunctionDef, FunctionSig, Import, ImportPath,
    Package, PackageItem, Param, Program, Stmt, StmtKind, TypeRef, VarBinding, VarDef,
};
use ash_ids::Symbol;
use ash_print::as3::{PrintOptions, print_program};

/// Print options: crate defaults (spaced type colon, braces on the
/// header line, indented package contents) with an effectively
/// unbounded width so logical lines never wrap (the old genco
/// emitter never wrapped either).
pub(crate) fn print_options() -> PrintOptions {
    PrintOptions {
        max_width: 1_000_000,
        ..PrintOptions::default()
    }
}

pub(crate) fn ident(name: &str) -> Expr {
    Expr::ident(Symbol::intern(name))
}

pub(crate) fn quoted(value: &str) -> Expr {
    Expr::string(value.to_string())
}

/// Verbatim carrier expression (`true`/`null`/`NaN` in the old
/// token templates): a bare identifier leaf prints the same text.
pub(crate) fn raw(text: &str) -> Expr {
    match text {
        "true" => Expr::boolean(true),
        "null" => Expr::null(),
        _ => Expr::ident(Symbol::intern(text)),
    }
}

pub(crate) fn member(object: &Expr, name: &str) -> Expr {
    Expr::member_name(object.clone(), Symbol::intern(name))
}

pub(crate) fn assign_stmt(target: Expr, value: Expr) -> Stmt {
    Stmt::new(StmtKind::Expr(Expr::spanless(ExprKind::Assign {
        op: AssignOp::Eq,
        target: Box::new(target),
        value: Box::new(value),
    })))
}

pub(crate) fn call_stmt(callee: &Expr, arguments: &[Expr]) -> Stmt {
    Stmt::new(StmtKind::Expr(Expr::call(
        callee.clone(),
        arguments.to_vec(),
    )))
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
    let (body, class_buf) = generate_rich_text_statements(node)?;
    // Constructor (`FlexFXG2SWFTranscoder.java:591-606` shader arm).
    let mut ctor_stmts: Vec<Stmt> = vec![
        Stmt::new(StmtKind::SuperCall {
            args: Vec::new(),
            span: Span::ZERO,
        }),
        assign_stmt(
            member(&Expr::spanless(ExprKind::This), "nestedSpriteVisualElement"),
            raw("true"),
        ),
    ];
    if let Some(shader) = shader {
        ctor_stmts.push(assign_stmt(
            member(&Expr::spanless(ExprKind::This), "cacheAsBitmap"),
            raw("true"),
        ));
        ctor_stmts.push(assign_stmt(
            member(&Expr::spanless(ExprKind::This), "blendShader"),
            Expr::spanless(ExprKind::New {
                callee: Box::new(ident(shader)),
                args: Vec::new(),
            }),
        ));
    }
    ctor_stmts.push(call_stmt(&ident("createText"), &[]));
    let ctor = FunctionDef::new(
        Some(Symbol::intern(class_name)),
        FunctionSig::new(Vec::new(), None),
    )
    .with_attrs(Attrs::from_strs(&["public"]))
    .with_statements(ctor_stmts);
    let rich_var = VarDef::new(
        false,
        vec![
            VarBinding::new(Symbol::intern("_richTextComponent"))
                .with_type(Some(TypeRef::simple_spanless("RichText"))),
        ],
    )
    .with_attrs(Attrs::from_strs(&["private"]));
    let create_text = FunctionDef::new(
        Some(Symbol::intern("createText")),
        FunctionSig::new(Vec::new(), Some(TypeRef::void_spanless())),
    )
    .with_attrs(Attrs::from_strs(&["private"]))
    .with_statements(body);
    let mut members: Vec<Stmt> = vec![
        Stmt::new(StmtKind::Function(ctor)),
        Stmt::new(StmtKind::Var(rich_var)),
        Stmt::new(StmtKind::Function(create_text)),
    ];
    // Class-scope `[Embed]` vars splice here, before the
    // module-factory override (`FlexFXG2SWFTranscoder.java:636-639`).
    members.extend(class_buf);
    members.extend(module_factory_override());
    let class = ClassDef::new(Symbol::intern(class_name), members)
        .with_attrs(Attrs::from_strs(&["public"]))
        .with_base(Some(TypeRef::simple_spanless("SpriteVisualElement")));
    let mut imports: Vec<String> = vec![
        "flash.events.Event".to_string(),
        "flashx.textLayout.elements.*".to_string(),
        "flashx.textLayout.formats.TextLayoutFormat".to_string(),
        "mx.core.IFlexModuleFactory".to_string(),
        "mx.core.mx_internal".to_string(),
        "spark.components.RichText".to_string(),
        "spark.core.SpriteVisualElement".to_string(),
    ];
    if let Some(shader) = shader {
        imports.push(format!("mx.graphics.shaderClasses.{shader}"));
    }
    let mut items: Vec<PackageItem> = imports
        .iter()
        .map(|path| PackageItem::Import(Import::new(ImportPath::parse(path))))
        .collect();
    items.push(PackageItem::Stmt(Box::new(Stmt::new(
        StmtKind::UseNamespace {
            name: Symbol::intern("mx_internal"),
            span: Span::ZERO,
        },
    ))));
    items.push(PackageItem::Stmt(Box::new(Stmt::new(StmtKind::Class(
        class,
    )))));
    let package_name = if package.is_empty() {
        None
    } else {
        Some(Symbol::intern(package))
    };
    let program = Program::new(vec![Package::new(package_name, items)], Vec::new());
    Some(print_program(&program, &print_options()))
}

fn module_factory_override() -> Vec<Stmt> {
    let component = ident("_richTextComponent");
    let call = |name: &str, args: &[Expr]| call_stmt(&member(&component, name), args);
    let stmts: Vec<Stmt> = vec![
        assign_stmt(
            member(&Expr::spanless(ExprKind::Super), "moduleFactory"),
            ident("factory"),
        ),
        call("regenerateStyleCache", &[raw("true")]),
        call("styleChanged", &[raw("null")]),
        call("stylesInitialized", &[]),
        call("validateProperties", &[]),
        call("validateSize", &[]),
        call("setLayoutBoundsSize", &[raw("NaN"), raw("NaN")]),
        call("validateDisplayList", &[]),
        call_stmt(&ident("invalidateSize"), &[]),
    ];
    let setter = FunctionDef::new_setter(
        Symbol::intern("moduleFactory"),
        FunctionSig::new(
            vec![
                Param::new(Symbol::intern("factory"))
                    .with_type(Some(TypeRef::simple_spanless("IFlexModuleFactory"))),
            ],
            Some(TypeRef::void_spanless()),
        ),
    )
    .with_attrs(Attrs::from_strs(&["override", "public"]))
    .with_statements(stmts);
    let mut out: Vec<Stmt> = [
        "@private",
        "Create a module factory override so we do not try to use a RichText's",
        "styles until we have a module factory. The module factory will tell us",
        "which style manager to use.",
    ]
    .iter()
    .map(|line| Stmt::new(StmtKind::Comment(format!("//{line}"))))
    .collect();
    out.push(Stmt::new(StmtKind::Function(setter)));
    out
}

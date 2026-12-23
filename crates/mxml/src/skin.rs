//! Skin-class emitter (hand-rolled port of `media/SkinClass.vm`).
//!
//! The `.vm` template takes ~10 scalar booleans plus
//! `(packageName, className, baseClassName)` and gates small fixed code
//! blocks on them. This module is the same shape as an emitter: the
//! [`SkinFlags`] struct is the template context, [`generate_skin`] the
//! template body, owning every byte — no template engine (see
//!).

use ash_ast::as3::Span;
use ash_ast::as3::ast::{
    AssignOp, Attrs, BinOp, Catch, ClassDef, Expr, ExprKind, FunctionDef, FunctionSig, Import,
    ImportPath, MetaData, Package, PackageItem, Param, Program, Stmt, StmtKind, TypeRef,
    VarBinding, VarDef,
};
use ash_ids::Symbol;
use ash_print::as3::{PrintOptions, print_program};

use crate::r#gen::GenOptions;

/// Template context for `SkinClass.vm`: scalar flags gating fixed blocks.
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the SkinClass.vm template context: one boolean per gated code block"
)]
#[derive(Debug, Clone)]
pub struct SkinFlags {
    /// `packageName` — empty for the top-level package.
    pub package: String,
    /// `className` of the generated skin.
    pub class_name: String,
    /// `baseClassName` the skin extends.
    pub base_class: String,
    /// `needsName`: wrap `name = createUniqueName(this)` in try/catch.
    pub needs_name: bool,
    /// `needsMeasuredWidth`: cache `_measuredWidth`.
    pub needs_measured_width: bool,
    /// `needsMeasuredHeight`: cache `_measuredHeight`.
    pub needs_measured_height: bool,
    /// `needsIBorder` + `needsBorderMetrics`: `borderMetrics` getter.
    pub needs_iborder: bool,
    pub needs_border_metrics: bool,
    /// `needsIFlexDisplayObject`: `measuredWidth/Height` accessors,
    /// `move`, `setActualSize`.
    pub needs_iflexdisplayobject: bool,
    /// `needsMove`: inside the `IFlexDisplayObject` block.
    pub needs_move: bool,
    /// `needsSetActualSize`: inside the `IFlexDisplayObject` block.
    pub needs_set_actual_size: bool,
    /// `needsToString`: `displayObjectToString` override.
    pub needs_to_string: bool,
}

impl SkinFlags {
    /// Minimal skin: plain class shell implementing the skin interfaces.
    #[must_use]
    pub fn minimal(package: &str, class_name: &str, base_class: &str) -> Self {
        SkinFlags {
            package: package.to_string(),
            class_name: class_name.to_string(),
            base_class: base_class.to_string(),
            needs_name: false,
            needs_measured_width: false,
            needs_measured_height: false,
            needs_iborder: false,
            needs_border_metrics: false,
            needs_iflexdisplayobject: false,
            needs_move: false,
            needs_set_actual_size: false,
            needs_to_string: false,
        }
    }
}

/// `GenOptions` view of the flags (package + class name only; the base
/// class and feature flags have no `GenOptions` counterpart).
#[must_use]
pub fn skin_options(flags: &SkinFlags) -> GenOptions {
    GenOptions::new(&flags.package, &flags.class_name)
}

/// Render the skin class (`SkinClass.vm` body) to AS3 text: one
/// `ash-ast` program (package, imports, `[ExcludeClass]` class)
/// printed through `ash-print`. Member order mirrors the template;
/// the printer drops the template's blank separator lines
/// (formatting only).
#[must_use]
pub fn generate_skin(flags: &SkinFlags) -> String {
    let mut members = vec![ctor_member(flags)];
    if flags.needs_iborder && flags.needs_border_metrics {
        members.push(border_member());
    }
    if flags.needs_iflexdisplayobject {
        display_members(flags, &mut members);
    }
    if flags.needs_to_string {
        members.push(to_string_member());
    }
    let class = ClassDef::new(Symbol::intern(&flags.class_name), members)
        .with_attrs(attrs(&["public"]))
        .with_base(Some(ty(&flags.base_class)))
        .with_interfaces(
            ["IBorder", "IFlexAsset", "IFlexDisplayObject"]
                .into_iter()
                .map(ty)
                .collect(),
        )
        .with_metadata(vec![MetaData::new(Symbol::intern("ExcludeClass"), vec![])]);
    let mut imports: Vec<&str> = vec![&flags.base_class];
    if flags.needs_iborder && flags.needs_border_metrics {
        imports.push("mx.core.EdgeMetrics");
    }
    imports.extend([
        "mx.core.IBorder",
        "mx.core.IFlexAsset",
        "mx.core.IFlexDisplayObject",
        "mx.utils.NameUtil",
    ]);
    let mut items: Vec<PackageItem> = imports
        .into_iter()
        .map(|path| PackageItem::Import(Import::new(ImportPath::parse(path))))
        .collect();
    items.push(PackageItem::Stmt(Box::new(Stmt::new(StmtKind::Class(
        class,
    )))));
    let package_name = (!flags.package.is_empty()).then(|| Symbol::intern(&flags.package));
    let program = Program::new(vec![Package::new(package_name, items)], Vec::new());
    print_program(&program, &skin_print_options())
}

fn skin_print_options() -> PrintOptions {
    PrintOptions {
        insert_spaces: true,
        tab_size: 4,
        open_brace_new_line: true,
        indent_package_contents: false,
        insert_space_after_type_colon: false,
        max_width: 1_000_000,
        ..PrintOptions::default()
    }
}

fn attrs(words: &[&str]) -> Attrs {
    Attrs::from_strs(words)
}

fn ty(text: &str) -> TypeRef {
    TypeRef::from_printed_spanless(text)
}

fn sig(params: &[(&str, &str)], ret: Option<&str>) -> FunctionSig {
    FunctionSig::new(
        params
            .iter()
            .map(|(name, param_ty)| Param::new(Symbol::intern(name)).with_type(Some(ty(param_ty))))
            .collect(),
        ret.map(ty),
    )
}

fn ident(name: &str) -> Expr {
    Expr::ident(Symbol::intern(name))
}

fn member(base: Expr, name: &str) -> Expr {
    Expr::member_name(base, Symbol::intern(name))
}

fn call(callee: Expr, args: Vec<Expr>) -> Expr {
    Expr::call(callee, args)
}

fn new_call(callee: Expr, args: Vec<Expr>) -> Expr {
    Expr::spanless(ExprKind::New {
        callee: Box::new(callee),
        args,
    })
}

fn bin(op: BinOp, left: Expr, right: Expr) -> Expr {
    Expr::spanless(ExprKind::Binary {
        op,
        left: Box::new(left),
        right: Box::new(right),
    })
}

fn assign(target: Expr, value: Expr) -> Expr {
    Expr::spanless(ExprKind::Assign {
        op: AssignOp::Eq,
        target: Box::new(target),
        value: Box::new(value),
    })
}

fn expr_stmt(expr: Expr) -> Stmt {
    Stmt::new(StmtKind::Expr(expr))
}

fn ret(expr: Expr) -> Stmt {
    Stmt::new(StmtKind::Return {
        expr: Some(expr),
        span: Span::ZERO,
    })
}

fn block(stmts: Vec<Stmt>) -> Stmt {
    Stmt::new(StmtKind::Block(stmts))
}

/// Constructor (`needsName` try/catch, measured-size cache).
fn ctor_member(flags: &SkinFlags) -> Stmt {
    let mut body = vec![Stmt::new(StmtKind::SuperCall {
        args: Vec::new(),
        span: Span::ZERO,
    })];
    if flags.needs_name {
        body.push(Stmt::new(StmtKind::Try {
            body: Box::new(block(vec![expr_stmt(assign(
                ident("name"),
                call(
                    member(ident("NameUtil"), "createUniqueName"),
                    vec![ident("this")],
                ),
            ))])),
            catches: vec![Catch::new(
                Param::new(Symbol::intern("e")).with_type(Some(ty("Error"))),
                Box::new(block(Vec::new())),
            )],
            finally: None,
        }));
    }
    if flags.needs_measured_width {
        body.push(expr_stmt(assign(ident("_measuredWidth"), ident("width"))));
    }
    if flags.needs_measured_height {
        body.push(expr_stmt(assign(ident("_measuredHeight"), ident("height"))));
    }
    let def = FunctionDef::new(
        Some(Symbol::intern(&flags.class_name)),
        FunctionSig::new(vec![], None),
    )
    .with_attrs(attrs(&["public"]))
    .with_statements(body);
    Stmt::new(StmtKind::Function(def))
}

/// `borderMetrics` getter (`needsIBorder` + `needsBorderMetrics`).
fn border_member() -> Stmt {
    let ceil = |expr: Expr| call(member(ident("Math"), "ceil"), vec![expr]);
    let def = FunctionDef::new_getter(
        Symbol::intern("borderMetrics"),
        sig(&[], Some("EdgeMetrics")),
    )
    .with_attrs(attrs(&["public"]))
    .with_statements(vec![Stmt::new(StmtKind::If {
        cond: bin(BinOp::EqEq, ident("scale9Grid"), Expr::null()),
        then_branch: Box::new(block(vec![ret(member(ident("EdgeMetrics"), "EMPTY"))])),
        else_branch: Some(Box::new(block(vec![ret(new_call(
            ident("EdgeMetrics"),
            vec![
                member(ident("scale9Grid"), "left"),
                member(ident("scale9Grid"), "top"),
                ceil(bin(
                    BinOp::Sub,
                    ident("measuredWidth"),
                    member(ident("scale9Grid"), "right"),
                )),
                ceil(bin(
                    BinOp::Sub,
                    ident("measuredHeight"),
                    member(ident("scale9Grid"), "bottom"),
                )),
            ],
        ))]))),
    })]);
    Stmt::new(StmtKind::Function(def))
}

/// `IFlexDisplayObject` block: measured accessors (height first),
/// `move`, `setActualSize` — appended in emission order.
fn display_members(flags: &SkinFlags, members: &mut Vec<Stmt>) {
    if flags.needs_measured_height {
        measured_pair(members, "_measuredHeight", "measuredHeight");
    }
    if flags.needs_measured_width {
        measured_pair(members, "_measuredWidth", "measuredWidth");
    }
    if flags.needs_move {
        let def = FunctionDef::new(
            Some(Symbol::intern("move")),
            sig(&[("x", "Number"), ("y", "Number")], Some("void")),
        )
        .with_attrs(attrs(&["public"]))
        .with_statements(vec![
            expr_stmt(assign(member(ident("this"), "x"), ident("x"))),
            expr_stmt(assign(member(ident("this"), "y"), ident("y"))),
        ]);
        members.push(Stmt::new(StmtKind::Function(def)));
    }
    if flags.needs_set_actual_size {
        let guard = |prop: &str, param: &str| {
            Stmt::new(StmtKind::If {
                cond: bin(BinOp::BangEq, ident(prop), ident(param)),
                then_branch: Box::new(block(vec![expr_stmt(assign(ident(prop), ident(param)))])),
                else_branch: None,
            })
        };
        let def = FunctionDef::new(
            Some(Symbol::intern("setActualSize")),
            sig(
                &[("newWidth", "Number"), ("newHeight", "Number")],
                Some("void"),
            ),
        )
        .with_attrs(attrs(&["public"]))
        .with_statements(vec![
            guard("width", "newWidth"),
            guard("height", "newHeight"),
        ]);
        members.push(Stmt::new(StmtKind::Function(def)));
    }
}

fn measured_pair(members: &mut Vec<Stmt>, field: &str, getter: &str) {
    let var_def = VarDef::new(
        false,
        vec![VarBinding::new(Symbol::intern(field)).with_type(Some(ty("Number")))],
    )
    .with_attrs(attrs(&["private"]));
    members.push(Stmt::new(StmtKind::Var(var_def)));
    let def = FunctionDef::new_getter(Symbol::intern(getter), sig(&[], Some("Number")))
        .with_attrs(attrs(&["public"]))
        .with_statements(vec![ret(ident(field))]);
    members.push(Stmt::new(StmtKind::Function(def)));
}

/// `toString` override (`needsToString`).
fn to_string_member() -> Stmt {
    let def = FunctionDef::new(Some(Symbol::intern("toString")), sig(&[], Some("String")))
        .with_attrs(attrs(&["override", "public"]))
        .with_statements(vec![ret(call(
            member(ident("NameUtil"), "displayObjectToString"),
            vec![ident("this")],
        ))]);
    Stmt::new(StmtKind::Function(def))
}

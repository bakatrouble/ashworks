//! The `_<Main>_FlexInit` mixin class (`PreLink.codegenFlexInit` port),
//! built as ASTs.

use ash_ast::as3::ast::{
    BinOp, Catch, Expr, ExprKind, ForInit, MetaItem, Package, PackageItem, Param, Program, Stmt,
    StmtKind, TypeRef, UnOp, VarBinding, VarDef,
};
use ash_ids::Symbol;

use super::emit::{
    assign, bin_op, call_stmt, class_stmt, comment_stmt, dotted, expr_stmt, fn_stmt, ident,
    if_block, index_expr, member, metadata, quoted, render_program, super_call, var_stmt,
};

mod consts;
mod services;

pub use consts::{
    DEFAULT_ACCESSIBILITY, DEFAULT_EFFECT_TRIGGERS, DEFAULT_INHERITING_STYLES,
    DEFAULT_REMOTE_ALIASES,
};

use ash_ast::as3::ast::Import;
use ash_ast::as3::ast::ImportPath;
use ash_ast::as3::ast::MetaData;
pub use services::{ServicesConfig, services_block, services_harvest_roots};
use services::{services_imports, services_refs, services_xml_init};

/// Inputs to [`emit_flex_init`].
#[derive(Debug, Clone, Default)]
pub struct FlexInitData {
    pub class_name: String,
    /// `(trigger, event)` pairs (`EffectManager` registration).
    pub effect_triggers: Vec<(String, String)>,
    /// `(class, alias)` pairs (`registerClassAlias` blocks).
    pub remote_aliases: Vec<(String, String)>,
    /// Accessibility implementation classes.
    pub accessibility: Vec<String>,
    /// Inheriting style names.
    pub inheriting_styles: Vec<String>,
    /// Compatibility version line (e.g. `"4.16.0"`); `None` omits it.
    pub compatibility_version: Option<String>,
    /// Services block (`ServerConfig.xml` + channel refs); `None` when
    /// no `-compiler.services` document was readable.
    pub services: Option<ServicesConfig>,
    /// `true` for the `debug()`-only remote-alias leak traces.
    pub debug: bool,
    /// Main definition name (`Configuration.getMainDefinition()`) used
    /// in the debug-only remote-alias leak trace argument array.
    pub main_class: String,
    /// External resource bundle names (`PreLink.processResourceBundleNames`
    /// external arm, `flex2/tools/PreLink.java:848-865`), emitted sorted
    /// as `[ResourceBundle("…")]` metadata before `[Mixin]`
    /// (`codegenResourceBundleMetadata`/`codegenFlexInit`, `:2017-2032,891`).
    pub external_resource_bundles: Vec<String>,
}

/// The `_<Main>_FlexInit` mixin class (mirrors
/// `PreLink.codegenFlexInit`). `mx_internal` effect-trigger calls use the
/// same shape as the reference; the one deliberate deviation from the
/// reference text is `this.`-free bare calls only where the analyzer
/// proves them silent (see module docs).
#[must_use]
pub fn emit_flex_init(data: &FlexInitData) -> String {
    // Package imports interleave the bare `TextFieldFactory;`
    // statement (reference template order preserved).
    let mut items: Vec<PackageItem> = Vec::new();
    let import = |items: &mut Vec<PackageItem>, name: &str| {
        items.push(PackageItem::Import(Import::new(ImportPath::parse(name))));
    };
    for name in [
        "flash.display.DisplayObject",
        "flash.utils.*",
        "mx.core.IFlexModuleFactory",
        "mx.styles.IStyleManager2",
        "mx.events.Request",
        "mx.styles.StyleManagerImpl",
        "mx.managers.systemClasses.ChildManager",
        "mx.core.TextFieldFactory",
    ] {
        import(&mut items, name);
    }
    items.push(PackageItem::Stmt(Box::new(expr_stmt(ident(
        "TextFieldFactory",
    )))));
    import(&mut items, "flash.system.*");
    for class in &data.accessibility {
        import(&mut items, class);
    }
    if !data.remote_aliases.is_empty() {
        for name in [
            "flash.net.registerClassAlias",
            "flash.net.getClassByAlias",
            "mx.managers.SystemManagerGlobals",
            "mx.resources.ResourceManager",
        ] {
            import(&mut items, name);
        }
    }
    for (class, _) in &data.remote_aliases {
        import(&mut items, class);
    }
    if !data.effect_triggers.is_empty() {
        import(&mut items, "mx.effects.EffectManager");
        import(&mut items, "mx.core.mx_internal");
    }
    for name in services_imports(data.services.as_ref()) {
        import(&mut items, &name);
    }

    // Class members: constructor, static init, services refs.
    let mut members: Vec<Stmt> = vec![fn_stmt(
        &data.class_name,
        Vec::new(),
        None,
        &["public"],
        Vec::new(),
        vec![super_call(Vec::new())],
    )];
    members.push(init_function(data));
    members.extend(services_refs(data.services.as_ref()));

    // `codegenResourceBundleMetadata(externalResourceBundleNames)`
    // (PreLink.java:891,2017-2032): sorted `[ResourceBundle]` lines,
    // then `[Mixin]`, wrapping the class.
    let mut externals: Vec<&str> = data
        .external_resource_bundles
        .iter()
        .map(String::as_str)
        .collect();
    externals.sort_unstable();
    externals.dedup();
    let mut class_metadata: Vec<MetaData> = externals
        .iter()
        .map(|bundle| {
            metadata(
                "ResourceBundle",
                vec![MetaItem::positional(bundle.to_string())],
            )
        })
        .collect();
    class_metadata.push(metadata("Mixin", Vec::new()));
    let class = class_stmt(
        &data.class_name,
        None,
        &[],
        &["public"],
        class_metadata,
        members,
    );
    items.push(PackageItem::Stmt(Box::new(class)));
    let program = Program::new(vec![Package::new(None, items)], Vec::new());
    render_program(&program)
}

/// The static `init()` body (`codegenFlexInit` wiring sequence).
fn init_function(data: &FlexInitData) -> Stmt {
    let mut body: Vec<Stmt> = vec![
        expr_stmt(Expr::spanless(ExprKind::New {
            callee: Box::new(ident("ChildManager")),
            args: vec![ident("fbs")],
        })),
        var_stmt(
            "styleManager",
            Some("IStyleManager2"),
            None,
            &[],
            Vec::new(),
        ),
        assign(
            ident("styleManager"),
            Expr::spanless(ExprKind::New {
                callee: Box::new(ident("StyleManagerImpl")),
                args: vec![ident("fbs")],
            }),
        ),
    ];
    for (trigger, event) in &data.effect_triggers {
        body.push(call_stmt(
            Expr::member_qualified(
                ident("EffectManager"),
                "mx_internal",
                "registerEffectTrigger",
            ),
            vec![quoted(trigger), quoted(event)],
        ));
    }
    if !data.accessibility.is_empty() {
        body.push(comment_stmt(
            "//trace(\"Flex accessibility startup: \" + Capabilities.hasAccessibility);",
        ));
        let enables: Vec<Stmt> = data
            .accessibility
            .iter()
            .map(|class| call_stmt(member(dotted(class), "enableAccessibility"), Vec::new()))
            .collect();
        body.push(if_block(
            member(ident("Capabilities"), "hasAccessibility"),
            enables,
        ));
    }
    for (class, alias) in &data.remote_aliases {
        body.extend(remote_alias_block(data, class, alias));
    }
    if !data.inheriting_styles.is_empty() {
        body.push(var_stmt(
            "styleNames",
            Some("Array"),
            Some(Expr::spanless(ExprKind::Array(
                data.inheriting_styles.iter().map(|n| quoted(n)).collect(),
            ))),
            &[],
            Vec::new(),
        ));
        body.push(Stmt::new(StmtKind::For {
            init: Some(ForInit::Var(VarDef::new(
                false,
                vec![
                    VarBinding::new(Symbol::intern("i"))
                        .with_type(Some(TypeRef::simple_spanless("int")))
                        .with_init(Some(Expr::number("0"))),
                ],
            ))),
            cond: Some(bin_op(
                BinOp::Lt,
                ident("i"),
                member(ident("styleNames"), "length"),
            )),
            step: Some(Expr::spanless(ExprKind::Unary {
                op: UnOp::PostInc,
                operand: Box::new(ident("i")),
            })),
            body: Box::new(call_stmt(
                member(ident("styleManager"), "registerInheritingStyle"),
                vec![index_expr(ident("styleNames"), ident("i"))],
            )),
        }));
    }
    if let Some(xml_init) = services_xml_init(data.services.as_ref()) {
        body.push(xml_init);
    }
    fn_stmt(
        "init",
        vec![
            Param::new(Symbol::intern("fbs"))
                .with_type(Some(TypeRef::simple_spanless("IFlexModuleFactory"))),
        ],
        Some("void"),
        &["public", "static"],
        Vec::new(),
        body,
    )
}

/// Debug-only remote-alias leak trace (`codegenRemoteClassAliases`
/// debug arm): present in both the try and catch bodies.
fn debug_leak_trace(data: &FlexInitData, class: &str) -> Option<Stmt> {
    if !data.debug {
        return None;
    }
    let args = Expr::spanless(ExprKind::Array(vec![
        quoted(class),
        quoted(&data.main_class),
        quoted(&data.class_name),
    ]));
    let get_string = Expr::call(
        member(
            Expr::call(member(ident("ResourceManager"), "getInstance"), Vec::new()),
            "getString",
        ),
        vec![quoted("core"), quoted("remoteClassMemoryLeak"), args],
    );
    Some(if_block(
        bin_op(
            BinOp::BangEq,
            ident("fbs"),
            index_expr(
                member(ident("SystemManagerGlobals"), "topLevelSystemManagers"),
                Expr::number("0"),
            ),
        ),
        vec![call_stmt(ident("trace"), vec![get_string])],
    ))
}

/// One `[RemoteClass]` alias registration (`codegenRemoteClassAliases`):
/// comment, guarded register in `try`, unconditional register in `catch`.
fn remote_alias_block(data: &FlexInitData, class: &str, alias: &str) -> Vec<Stmt> {
    let register = |alias: &str, class: &str| {
        call_stmt(
            dotted("flash.net.registerClassAlias"),
            vec![quoted(alias), dotted(class)],
        )
    };
    let mut try_body: Vec<Stmt> = vec![register(alias, class)];
    if let Some(trace) = debug_leak_trace(data, class) {
        try_body.push(trace);
    }
    let guarded = if_block(
        bin_op(
            BinOp::BangEq,
            Expr::call(dotted("flash.net.getClassByAlias"), vec![quoted(alias)]),
            dotted(class),
        ),
        try_body,
    );
    let mut catch_body: Vec<Stmt> = vec![register(alias, class)];
    if let Some(trace) = debug_leak_trace(data, class) {
        catch_body.push(trace);
    }
    let try_stmt = Stmt::new(StmtKind::Try {
        body: Box::new(Stmt::new(StmtKind::Block(vec![guarded]))),
        catches: vec![Catch::new(
            Param::new(Symbol::intern("e")).with_type(Some(TypeRef::simple_spanless("Error"))),
            Box::new(Stmt::new(StmtKind::Block(catch_body))),
        )],
        finally: None,
    });
    vec![comment_stmt(&format!("//{class}")), try_stmt]
}

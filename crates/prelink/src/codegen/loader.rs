//! The SystemManager / FlexModuleFactory loader subclass
//! (`codegenModuleFactory` port), built as ASTs.

use ash_ast::as3::ast::{BinOp, Expr, ExprKind, Param, Stmt, StmtKind};
use ash_ids::Symbol;

use super::FrameInfo;
use super::emit::{
    assign, bin_op, class_stmt, expr_stmt, fn_stmt, ident, index_expr, line_comment, member,
    metadata, package_program, quoted, render_program, super_call, var_stmt,
};
use super::loader_create::{call_in_context_params, call_in_context_stmts, loader_create_stmts};

#[path = "loader_factory.rs"]
mod factory;
#[path = "loader_info.rs"]
mod info;
#[path = "loader_security.rs"]
mod security;

/// Which loader base the factory emitter targets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoaderKind {
    /// Application roots: `extends mx.managers.SystemManager`.
    SystemManager,
    /// Module / CSS roots: `extends mx.core.FlexModuleFactory`.
    ModuleFactory,
    /// Library (SWC) roots with fonts: `extends flash.display.Sprite`
    /// with its own create/callInContext stubs
    /// (`CompcPreLink.codegenRootClass` shape).
    SpriteFactory,
    /// A factory class named by `[Frame(factoryClass=…)]` metadata
    /// (Java `TypeTable.getLoaderClass`): the loader extends it
    /// verbatim.
    Named(String),
}

impl LoaderKind {
    fn base(&self) -> std::borrow::Cow<'_, str> {
        match self {
            LoaderKind::SystemManager => "mx.managers.SystemManager".into(),
            LoaderKind::ModuleFactory => "mx.core.FlexModuleFactory".into(),
            LoaderKind::SpriteFactory => "flash.display.Sprite".into(),
            LoaderKind::Named(name) => name.as_str().into(),
        }
    }
}

/// Inputs to [`emit_loader`].
#[derive(Debug, Clone)]
pub struct LoaderData {
    pub class_name: String,
    pub kind: LoaderKind,
    pub main_class: String,
    pub mixins: Vec<String>,
    pub locales: Vec<String>,
    pub resource_bundles: Vec<String>,
    /// `@font-face` declarations (empty omits the embedded-font block:
    /// registry imports, `create()` registration, `info()` fonts entry).
    pub fonts: Vec<ash_mxml::r#gen::FontFaceInfo>,
    pub frames: Vec<FrameInfo>,
    /// `preloader` info value (`None` omits the key — the CSS-factory
    /// shape: Java puts the entry only when root attributes exist).
    pub preloader: Option<String>,
    /// Preloader class import (Java imports it whenever a preloader
    /// class resolves — the default even for CSS factories, whose
    /// `info()` carries no `preloader` entry).
    pub preloader_import: Option<String>,
    /// `runtimeDPIProvider` root-attribute class import (Java order:
    /// after the base import, before the preloader import).
    pub runtime_dpi_provider_import: Option<String>,
    /// Class-valued `splashScreenImage` root-attribute import (Java
    /// order: after the preloader import,
    /// `PreLink.codegenImports`, `PreLink.java:2088-2094`).
    pub splash_screen_image: Option<String>,
    /// `@Embed(…)`-valued `splashScreenImage` carrier prop name:
    /// `info()` carries it unquoted (`PreLink.java:2219-2220`) and
    /// the class import above is suppressed (`:2088-2094`).
    pub splash_screen_image_embed_name: Option<String>,
    /// `AtEmbed.codegenEmbedVar()` text emitted on the loader class
    /// after `create()` (`PreLink.java:1906,2153-2160`).
    pub splash_screen_image_embed_var: Option<String>,
    /// `qualifiedTypeSelectors` (compatibility >= 4.0): when false,
    /// Java imports `mx.styles.StyleManager` + `mx.core.mx_internal`
    /// after the FlexVersion import, before the base import.
    pub qualified_type_selectors: bool,
    /// Library (SWC) compilation: with fonts present, Java emits a
    /// leading `import flash.events.Event` (no semicolon).
    pub is_library: bool,
    pub compatibility_version: Option<String>,
    /// Required (contributing) RSL URL groups for `info()` `cdRsls`
    /// (one inner list per SWC, load order).
    pub cd_rsls: Vec<Vec<super::LoaderRsl>>,
    /// Unused RSL URL groups for `info()` `placeholderRsls`.
    pub placeholder_rsls: Vec<Vec<super::LoaderRsl>>,
    /// Bare `-runtime-shared-libraries` URLs for the trailing `rsls`
    /// info entry (`{url: "…", size: -1}` objects).
    pub rsls: Vec<String>,
    /// Root application-default attributes (`info()` string entries).
    pub defaults: super::LoaderDefaults,
}

/// `codegenCompatibilityCall` statement (`PreLink.java:1810-1825`):
/// empty for an unset or current compatibility version.
pub(super) fn compatibility_statement(data: &LoaderData) -> Option<Stmt> {
    let version = super::compatibility_assignment(data.compatibility_version.as_deref())?;
    Some(assign(
        member(ident("FlexVersion"), "compatibilityVersionString"),
        quoted(version),
    ))
}

/// Parse a pre-rendered carrier declaration (splash `@Embed` var
/// text) into member statements; verbatim raw-text fallback.
fn carrier_members(text: &str) -> Vec<Stmt> {
    if let Ok(program) = ash_asc_parser::parser::parse(text)
        && program.packages.is_empty()
        && !program.statements.is_empty()
    {
        return program.statements;
    }
    vec![Stmt::new(StmtKind::Placeholder(
        text.trim_end().to_string(),
    ))]
}

/// The SystemManager / FlexModuleFactory subclass (mirrors
/// `PreLink.codegenModuleFactory` with `isLibraryCompile=false`).
/// Reference-faithful. The bare inherited references
/// (`addEventListener`, the `allowDomainsInNewRSLs` /
/// `allowInsecureDomainsInNewRSLs` getters, and the `ISWFContext`
/// import/implements) resolve against provisioned framework
/// symbols: the SWC catalog in production, minimal stubs in the
/// hermetic generated-unit tests (`tests/generated_units.rs`). The
/// `frames` map only carries `-frames.frame` entries (root-frame
/// labels are linker layout, owned by `flex-linker`).
#[must_use]
pub fn emit_loader(data: &LoaderData) -> String {
    if data.kind == LoaderKind::SpriteFactory {
        return factory::emit_sprite_factory(data);
    }
    let base = data.kind.base();
    let mut imports = factory::loader_imports(data, &base);
    let mut members: Vec<Stmt> = Vec::new();
    if !data.cd_rsls.is_empty() || !data.placeholder_rsls.is_empty() {
        // `codegenLinkInCrossDomainRSLItem`: force the link. The
        // reference template writes the import inside the class
        // body; the AST form imports at package level (same link).
        members.push(line_comment(
            "Cause the CrossDomainRSLItem class to be linked into this application.",
        ));
        imports.push("mx.core.CrossDomainRSLItem".to_string());
        members.push(expr_stmt(ident("CrossDomainRSLItem")));
    }
    // Constructor (`codegenCompatibilityCall`, PreLink.java:1810-1825).
    let mut ctor_body: Vec<Stmt> = Vec::new();
    if let Some(stmt) = compatibility_statement(data) {
        ctor_body.push(stmt);
    }
    ctor_body.push(super_call(Vec::new()));
    members.push(fn_stmt(
        &data.class_name,
        Vec::new(),
        None,
        &["public"],
        Vec::new(),
        ctor_body,
    ));
    members.push(fn_stmt(
        "callInContext",
        call_in_context_params(),
        Some("*"),
        &["override", "public"],
        Vec::new(),
        call_in_context_stmts(),
    ));
    members.push(fn_stmt(
        "create",
        vec![Param::new(Symbol::intern("... params"))],
        Some("Object"),
        &["override", "public"],
        Vec::new(),
        loader_create_stmts(
            data,
            var_stmt(
                "mainClassName",
                Some("String"),
                Some(Expr::spanless(ExprKind::Conditional {
                    cond: Box::new(bin_op(
                        BinOp::EqEq,
                        member(ident("params"), "length"),
                        Expr::number("0"),
                    )),
                    then_branch: Box::new(quoted(&data.main_class)),
                    else_branch: Box::new(Expr::call(
                        ident("String"),
                        vec![index_expr(ident("params"), Expr::number("0"))],
                    )),
                })),
                &[],
                Vec::new(),
            ),
            true,
        ),
    ));
    // `codegenEmbeddedApplicaitonAttributes` (PreLink.java:1906,
    // :2153-2160): the splash `@Embed` carrier var sits between
    // `create()` and `info()`.
    if let Some(var) = &data.splash_screen_image_embed_var {
        members.extend(carrier_members(var));
    }
    members.extend(info::loader_info(data));
    members.extend(security::security_wrappers());
    let class = class_stmt(
        &data.class_name,
        Some(&base),
        &["IFlexModuleFactory", "ISWFContext"],
        &["public"],
        vec![metadata("ExcludeClass", Vec::new())],
        members,
    );
    render_program(&package_program(None, &imports, vec![class]))
}

/// The fonts-present library root source of
/// `CompcPreLink.codegenRootClass` (`CompcPreLink.java:367-393`):
/// `PreLink.codegenModuleFactory("flash.display.Sprite", root,
/// null, …, fonts, …, configuration, null, swcContext, true)`
/// (`CompcPreLink.java:376-393`, `PreLink.java:1834-1933`).
///
/// `fonts` is a `(family, bold, italic)` list — the port's
/// `DefineTag` list (`PreLink.java:1572-1627`). `preloader_import`
/// is the class Java's `getPreloaderClass` selects when root
/// attributes are null (`PreLink.java:2110-2129`); the other null
/// arguments of that call stay empty by the Java rule rather than
/// by a stub.
#[must_use]
pub fn emit_library_root_factory(
    root_class: &str,
    fonts: &[(String, bool, bool)],
    preloader_import: Option<&str>,
    compatibility_version: Option<&str>,
    qualified_type_selectors: bool,
) -> String {
    emit_loader(&LoaderData {
        class_name: root_class.to_string(),
        kind: LoaderKind::SpriteFactory,
        main_class: String::new(),
        mixins: Vec::new(),
        locales: Vec::new(),
        resource_bundles: Vec::new(),
        fonts: fonts
            .iter()
            .map(|(family, bold, italic)| ash_mxml::r#gen::FontFaceInfo {
                family: family.clone(),
                bold: *bold,
                italic: *italic,
            })
            .collect(),
        frames: Vec::new(),
        preloader: None,
        preloader_import: preloader_import.map(str::to_string),
        runtime_dpi_provider_import: None,
        splash_screen_image: None,
        splash_screen_image_embed_name: None,
        splash_screen_image_embed_var: None,
        qualified_type_selectors,
        is_library: true,
        compatibility_version: compatibility_version.map(str::to_string),
        cd_rsls: Vec::new(),
        placeholder_rsls: Vec::new(),
        rsls: Vec::new(),
        defaults: super::LoaderDefaults::default(),
    })
}

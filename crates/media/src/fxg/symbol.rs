//! FXG symbol-class mapping (`FXGSymbolClass` + `FlexResourceResolver`).
//!
//! Java map: `FlexFXG2SWFTranscoder.transcode(FXGNode, package, class)`
//! (`modules/compiler/src/java/flex2/compiler/fxg/
//! FlexFXG2SWFTranscoder.java:121-186`) returns an `FXGSymbolClass`
//! (`FXGSymbolClass.java:33-147`): the generated wrapper class identity,
//! its AS3 source, the root `DefineSprite`, and additional symbol
//! classes for child nodes that need AS3 (text wrappers, luminosity
//! masks). External bitmap resources resolve through
//! `FlexResourceResolver` (`FlexResourceResolver.java:35-77`), the
//! bridge from the compiler's `SinglePathResolver` to fxgutils'
//! `FXGResourceResolver`.
//!
//! [`transcode_fxg`] (classify) stays the shape-prototype entry; this
//! module is the symbol-class-shaped transcode the FXGCompiler path
//! consumes.

use super::emit::state::source_key;
use super::emit::{FxgSwf, fxg_to_swf_with_images};
use super::text::fxg_text_wrappers;
use super::tree::{FxgNode, parse_fxg_tree};
use ash_ast::as3::ast::Stmt;
use std::path::PathBuf;

/// Java `FXGSymbolClass` (`FXGSymbolClass.java:33-147`): maps one SWF
/// symbol (usually a `DefineSprite`) to a generated AS3 class.
#[derive(Debug, Clone, Default)]
pub struct FxgSymbolClass {
    /// `packageName` (`FXGSymbolClass.java:38,83-97`); empty is the
    /// top-level package.
    pub package_name: String,
    /// `className` (`FXGSymbolClass.java:39,102-113`).
    pub class_name: String,
    /// `generatedSource` (`FXGSymbolClass.java:40,118-129`).
    pub generated_source: Option<String>,
    /// `symbol` (`FXGSymbolClass.java:41,134-145`): the SWF-side build
    /// for the mapped `DefineSprite` (`null` for text-only additions,
    /// whose sprite is the empty frameless group in the parent build).
    pub symbol: Option<FxgSwf>,
    /// `DefineSprite.name` override from the graphic's `className`
    /// attribute (`FlexFXG2SWFTranscoder.java:137-138` sets
    /// `sprite.name = graphicNode.className` when present).
    pub symbol_name: Option<String>,
    /// `additionalSymbolClasses` (`FXGSymbolClass.java:43,52-67`).
    pub additional_symbol_classes: Vec<FxgSymbolClass>,
}

impl FxgSymbolClass {
    /// `getQualifiedClassName` (`FXGSymbolClass.java:72-78`): package
    /// plus separator when a package is present, bare class otherwise.
    #[must_use]
    pub fn qualified_class_name(&self) -> String {
        if self.package_name.is_empty() {
            self.class_name.clone()
        } else {
            format!("{}.{}", self.package_name, self.class_name)
        }
    }

    /// `addAdditionalSymbolClass` (`FXGSymbolClass.java:52-58`).
    pub fn add_additional_symbol_class(&mut self, symbol_class: FxgSymbolClass) {
        self.additional_symbol_classes.push(symbol_class);
    }
}

/// Java `FlexResourceResolver` (`FlexResourceResolver.java:35-77`):
/// resolves FXG-relative resources against one root directory (the
/// `SinglePathResolver` behind it in the reference).
#[derive(Debug, Clone)]
pub struct FlexResourceResolver {
    root: PathBuf,
}

impl FlexResourceResolver {
    /// New resolver rooted at `root` (the embed context directory).
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// `resolve` (`FlexResourceResolver.java:55-62`): the resolved
    /// file's name, or `None` when it does not resolve. A `file:`
    /// prefix is stripped first, mirroring `AbstractTranscoder.resolve`
    /// (`AbstractTranscoder.java:156-162`).
    #[must_use]
    pub fn resolve(&self, relative: &str) -> Option<String> {
        let relative = relative.strip_prefix("file:").unwrap_or(relative);
        let path = PathBuf::from(relative);
        let joined = if path.is_absolute() {
            path
        } else {
            self.root.join(path)
        };
        joined
            .is_file()
            .then(|| joined.to_string_lossy().into_owned())
    }

    /// `openStream(String)` (`FlexResourceResolver.java:64-71`): the
    /// resolved file's bytes, or `None` when it does not resolve.
    #[must_use]
    pub fn open_stream(&self, path: &str) -> Option<Vec<u8>> {
        let resolved = self.resolve(path)?;
        std::fs::read(resolved).ok()
    }
}

/// Transcode one FXG document to its symbol class
/// (`FlexFXG2SWFTranscoder.transcode`, `FlexFXG2SWFTranscoder.java:121-186`).
///
/// `package`/`class_name` name the generated wrapper class. External
/// `BitmapImage`/`BitmapFill` sources (Java `parseSource`: `@Embed(...)`
/// or a raw relative path) resolve through `resolver`
/// (`FlexResourceResolver.java:55-71`) into the image payloads the
/// emitter consumes; unresolved sources gate their leaf in the build,
/// exactly as a missing image does in [`fxg_to_swf_with_images`].
///
/// The root generated source mirrors the reference template body
/// (`FlexFXG2SWFTranscoder.java:140-180`): `SpriteVisualElement`
/// unless the graphic declares `baseClassName`
/// (`GraphicNode.java:40,82,369-373`), `viewWidth`/`viewHeight`
/// assignments when the attributes parse (the reference checks
/// `Double.isNaN`, `:163-167`). Alpha-mask constructor lines
/// (`:169-174`) need the mask display-list index the emitter assigns
/// during `mask()` (`:221-237`); this port does not track that index,
/// so masked graphics keep the plain constructor (remaining gap).
pub fn transcode_fxg_symbol_class(
    bytes: &[u8],
    shape_id_base: u16,
    package: &str,
    class_name: &str,
    resolver: Option<&FlexResourceResolver>,
) -> Result<FxgSymbolClass, String> {
    let root = parse_fxg_tree(bytes)?;
    if root.name != "Graphic" {
        return Err(format!("expected FXG Graphic root, saw {}", root.name));
    }
    let mut images: Vec<(String, Vec<u8>)> = Vec::new();
    if let Some(resolver) = resolver {
        collect_embed_images(&root, resolver, &mut images);
    }
    let build = fxg_to_swf_with_images(bytes, shape_id_base, &images)?;
    let generated_source = graphic_class_source(&root, package, class_name);
    let mut symbol_class = FxgSymbolClass {
        package_name: package.to_string(),
        class_name: class_name.to_string(),
        generated_source: Some(generated_source),
        symbol: Some(build),
        symbol_name: root.attr("className").map(str::to_string),
        additional_symbol_classes: Vec::new(),
    };
    // Text children need AS3 symbol classes linked to the sprite
    // (`FlexFXG2SWFTranscoder.java:58-69` class doc; additional
    // classes recorded with `addAdditionalSymbolClass`,
    // `FXGSymbolClass.java:52-58`).
    for wrapper in fxg_text_wrappers(bytes, package, class_name) {
        let (pkg, short) = split_qualified(&wrapper.qualified_name, package);
        symbol_class.add_additional_symbol_class(FxgSymbolClass {
            package_name: pkg,
            class_name: short,
            generated_source: Some(wrapper.source),
            symbol: None,
            symbol_name: None,
            additional_symbol_classes: Vec::new(),
        });
    }
    Ok(symbol_class)
}

fn split_qualified(qualified: &str, fallback_package: &str) -> (String, String) {
    qualified.rsplit_once('.').map_or_else(
        || (fallback_package.to_string(), qualified.to_string()),
        |(pkg, short)| (pkg.to_string(), short.to_string()),
    )
}

/// Collect `@Embed('…')` image payloads from `BitmapImage` /
/// `BitmapGraphic` / `BitmapFill` `source` attributes, resolved
/// through the resource resolver (document order, deduplicated).
fn collect_embed_images(
    node: &FxgNode,
    resolver: &FlexResourceResolver,
    images: &mut Vec<(String, Vec<u8>)>,
) {
    if (matches!(node.name.as_str(), "BitmapImage" | "BitmapGraphic") || node.name == "BitmapFill")
        && let Some(key) = node.attr("source").and_then(source_key)
        && !images.iter().any(|(k, _)| k == &key)
        && let Some(bytes) = resolver
            .resolve(&key)
            .and_then(|resolved| resolver.open_stream(&resolved))
    {
        images.push((key, bytes));
    }
    for child in &node.children {
        collect_embed_images(child, resolver, images);
    }
}

/// Root wrapper source (`FlexFXG2SWFTranscoder.java:140-180`),
/// built as an AST program (sibling `text.rs` pattern).
fn graphic_class_source(root: &FxgNode, package: &str, class_name: &str) -> String {
    use ash_ast::as3::Span;
    use ash_ast::as3::ast::{
        Attrs, ClassDef, FunctionDef, FunctionSig, Import, ImportPath, Package, PackageItem,
        Program, Stmt, StmtKind, TypeRef,
    };
    use ash_ids::Symbol;
    use ash_print::as3::{PrintOptions, print_program};

    // Default arm extends the short imported name; an explicit
    // `baseClassName` is imported and extended verbatim (reference
    // template shape preserved).
    let (import, base) = match root.attr("baseClassName") {
        Some(base) => (base, base),
        None => ("spark.core.SpriteVisualElement", "SpriteVisualElement"),
    };
    let mut ctor_stmts: Vec<Stmt> = vec![Stmt::new(StmtKind::SuperCall {
        args: Vec::new(),
        span: Span::ZERO,
    })];
    for attr in ["viewWidth", "viewHeight"] {
        if let Some(stmt) = view_size_stmt(root, attr) {
            ctor_stmts.push(stmt);
        }
    }
    let ctor = FunctionDef::new(
        Some(Symbol::intern(class_name)),
        FunctionSig::new(Vec::new(), None),
    )
    .with_attrs(Attrs::from_strs(&["public"]))
    .with_statements(ctor_stmts);
    let class = ClassDef::new(
        Symbol::intern(class_name),
        vec![Stmt::new(StmtKind::Function(ctor))],
    )
    .with_attrs(Attrs::from_strs(&["public"]))
    .with_base(Some(TypeRef::from_printed_spanless(base)));
    let package_name = if package.is_empty() {
        None
    } else {
        Some(Symbol::intern(package))
    };
    let program = Program::new(
        vec![Package::new(
            package_name,
            vec![
                PackageItem::Import(Import::new(ImportPath::parse(import))),
                PackageItem::Stmt(Box::new(Stmt::new(StmtKind::Class(class)))),
            ],
        )],
        Vec::new(),
    );
    print_program(
        &program,
        &PrintOptions {
            max_width: 1_000_000,
            ..PrintOptions::default()
        },
    )
}

fn view_size_stmt(root: &FxgNode, attr: &str) -> Option<Stmt> {
    use ash_ast::as3::ast::{AssignOp, Expr, ExprKind, Stmt, StmtKind};
    use ash_ids::Symbol;
    let value = root.attr(attr)?;
    let parsed: f64 = value.trim().parse().ok()?;
    if !parsed.is_finite() {
        return None;
    }
    let rendered = parsed.to_string();
    Some(Stmt::new(StmtKind::Expr(Expr::spanless(
        ExprKind::Assign {
            op: AssignOp::Eq,
            target: Box::new(Expr::ident(Symbol::intern(attr))),
            value: Box::new(Expr::number(rendered)),
        },
    ))))
}

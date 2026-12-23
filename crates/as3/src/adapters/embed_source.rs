//! Generated-source substitution for content-baking embed transcoders.

use ash_resolve::CompilationUnit;

pub(crate) use super::embed_source_fonts::loader_font_records;
use super::embed_source_fonts::swf_stage_twips;
use ash_ast::as3::ast::AssignOp;

/// Generated-source substitution for content-baking transcoders,
/// mirroring `XMLTranscoder.generateSource` and
/// `MovieTranscoder.generateTopLevelLoaderSource`. `None` keeps the
/// generic `EmbedClass.vm` carrier (also when the file is unreadable —
/// the checker already diagnosed it).
/// The `systemFont` family an embed declares, if any.
/// Whether an embed asset is a PBJ (Shader) asset — mirrors the
/// `flex-as3` embed parse2 detection (`mimeType=application/x-pbj`,
/// or a `.pbj` source with no mimeType).
pub(crate) fn is_pbj_asset(asset: &crate::embed::EmbedAsset) -> bool {
    let mime = asset
        .embed_map
        .iter()
        .find(|(k, _)| k == "mimeType")
        .map(|(_, v)| v.as_str());
    match mime {
        Some(mime) => mime.eq_ignore_ascii_case("application/x-pbj"),
        None => asset
            .source
            .rsplit('.')
            .next()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("pbj")),
    }
}

pub(crate) fn system_font_family(asset: &crate::embed::EmbedAsset) -> Option<&str> {
    asset
        .embed_map
        .iter()
        .find(|(k, _)| k == "systemFont")
        .map(|(_, v)| v.as_str())
}

/// Resolve a `systemFont` embed (`JREFontManager` lookup) to an
/// on-disk font file path. Bold/italic come from the `fontWeight` /
/// `fontStyle` args when present, else the generated var-name suffix
/// (`_bold_italic` / `_bold_normal` / `_medium_italic`).
pub(crate) fn resolve_system_font(asset: &crate::embed::EmbedAsset) -> Option<String> {
    let family = system_font_family(asset)?;
    let short = asset.asset_class.rsplit('.').next().unwrap_or("");
    // `FontTranscoder.getFontStyle` statics (`FontTranscoder.java:425-465`):
    // `bold` prefix or int weight >= 700; equals `italic`/`oblique`.
    let bold = asset
        .embed_map
        .iter()
        .find(|(k, _)| k == "fontWeight")
        .is_some_and(|(_, v)| ash_media::is_bold(Some(v.as_str())))
        || short.ends_with("_bold_italic")
        || short.ends_with("_bold_normal");
    let italic = asset
        .embed_map
        .iter()
        .find(|(k, _)| k == "fontStyle")
        .is_some_and(|(_, v)| ash_media::is_italic(Some(v.as_str())))
        || short.ends_with("_italic");
    ash_media::find_system_font(family, bold, italic)?.path
}

/// Embed args for a resolved `systemFont` asset: the `systemFont`
/// entry becomes the staging `source` (the resolved file path).
pub(crate) fn system_font_embed_entries(
    asset: &crate::embed::EmbedAsset,
    path: &str,
) -> Vec<(ash_ids::Symbol, String)> {
    asset
        .embed_map
        .iter()
        .map(|(k, v)| {
            if k == "systemFont" {
                (ash_ids::Symbol::intern("source"), path.to_string())
            } else {
                (ash_ids::Symbol::intern(k), v.clone())
            }
        })
        .collect()
}

/// Whether `qname` is a `systemFont` embed the system lookup cannot
/// resolve (the recorded asset and its carrier drop out entirely,
/// like the pre-resolution source-less path).
pub(crate) fn is_unresolved_system_font(embed: &crate::embed::EmbedExtension, qname: &str) -> bool {
    embed
        .assets
        .iter()
        .find(|a| a.asset_class == qname)
        .is_some_and(|a| system_font_family(a).is_some() && resolve_system_font(a).is_none())
}

pub(crate) fn special_embed_source(
    unit: &CompilationUnit,
    embed: &crate::embed::EmbedExtension,
    qname: &str,
    code: &str,
) -> Option<String> {
    let asset = embed.assets.iter().find(|a| a.asset_class == qname)?;
    let mime = asset
        .embed_map
        .iter()
        .find(|(k, _)| k == "mimeType")
        .map(|(_, v)| v.to_ascii_lowercase());
    let ext = asset
        .source
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let base = std::path::Path::new(&unit.source_name)
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."));
    let short = asset
        .asset_class
        .rsplit('.')
        .next()
        .unwrap_or(&asset.asset_class);
    if let Some(family) = system_font_family(asset) {
        // `FontTranscoder` system-font branch: the carrier's
        // `systemFont=` param becomes the resolved file `source=`.
        let path = resolve_system_font(asset)?;
        return Some(code.replace(
            &format!("systemFont=\"{family}\""),
            &format!("source=\"{path}\""),
        ));
    }
    if mime.as_deref() == Some("text/xml") || (mime.is_none() && ext == "xml") {
        let bytes = std::fs::read(base.join(&asset.source)).ok()?;
        let text = String::from_utf8_lossy(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes));
        return Some(xml_embed_source(&asset.package, short, &text));
    }
    let is_flash = mime.as_deref() == Some("application/x-shockwave-flash")
        || (mime.is_none() && ext == "swf");
    let has_font = asset
        .embed_map
        .iter()
        .any(|(k, _)| k == "fontName" || k == "fontFamily");
    // `symbol` may ride as a named arg instead of the `source#symbol`
    // split `asset.symbol` carries.
    let has_symbol = asset.symbol.is_some() || asset.embed_map.iter().any(|(k, _)| k == "symbol");
    if is_flash && !has_symbol && !has_font {
        let bytes = std::fs::read(base.join(&asset.source)).ok()?;
        let (width, height) = swf_stage_twips(&bytes)?;
        let resolved = asset.source.replace('\\', "/");
        return Some(top_level_swf_loader_source(
            &asset.package,
            short,
            width,
            height,
            &resolved,
        ));
    }
    None
}

/// XML embed carrier (`XMLTranscoder.generateSource` shape): the
/// file text rides as an E4X `XML` literal, parsed to an AST node
/// (verbatim raw-text fallback for unparsable text).
fn xml_embed_source(package: &str, class: &str, text: &str) -> String {
    use ash_ast::as3::ast::{
        Attrs, ClassDef, Expr, ExprKind, Package, PackageItem, Program, Stmt, StmtKind, TypeRef,
        VarBinding, VarDef,
    };
    use ash_ids::Symbol;
    use ash_print::as3::{PrintOptions, print_program};

    let init = {
        let src = format!("var __xml = {text};");
        match ash_asc_parser::parser::parse(&src)
            .ok()
            .and_then(|program| program.statements.into_iter().next())
        {
            Some(Stmt {
                kind: StmtKind::Var(def),
                ..
            }) if def.bindings.len() == 1 => def
                .bindings
                .into_iter()
                .next()
                .and_then(|b| b.init)
                .unwrap_or_else(|| Expr::spanless(ExprKind::Placeholder(text.to_string()))),
            _ => Expr::spanless(ExprKind::Placeholder(text.to_string())),
        }
    };
    let var = VarDef::new(
        false,
        vec![
            VarBinding::new(Symbol::intern("data"))
                .with_type(Some(TypeRef::simple_spanless("XML")))
                .with_init(Some(init)),
        ],
    )
    .with_attrs(Attrs::from_strs(&["public", "static"]));
    let class_stmt = Stmt::new(StmtKind::Class(
        ClassDef::new(Symbol::intern(class), vec![Stmt::new(StmtKind::Var(var))])
            .with_attrs(Attrs::from_strs(&["public"])),
    ));
    let package_name = if package.is_empty() {
        None
    } else {
        Some(Symbol::intern(package))
    };
    let program = Program::new(
        vec![Package::new(
            package_name,
            vec![PackageItem::Stmt(Box::new(class_stmt))],
        )],
        Vec::new(),
    );
    print_program(
        &program,
        &PrintOptions {
            indent_package_contents: false,
            open_brace_new_line: true,
            insert_space_after_type_colon: false,
            max_width: 1_000_000,
            ..PrintOptions::default()
        },
    )
}

/// `MovieTranscoder.generateTopLevelLoaderSource` (MovieTranscoder.java:292-330).
/// The raw stage rectangle width/height are twips; the `/20` division is
/// emitted *in the generated ActionScript*, not precomputed in Rust.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "flat MovieTranscoder loader template walk (single emission sequence)"
)]
pub fn top_level_swf_loader_source(
    package: &str,
    class: &str,
    width_twips: i32,
    height_twips: i32,
    resolved_source: &str,
) -> String {
    use ash_ast::as3::Span;
    use ash_ast::as3::ast::{
        Attrs, BinOp, ClassDef, Expr, ExprKind, FunctionDef, FunctionSig, Import, ImportPath,
        MetaData, MetaItem, Package, PackageItem, Program, Stmt, StmtKind, TypeRef, VarBinding,
        VarDef,
    };
    use ash_ids::Symbol;
    use ash_print::as3::{PrintOptions, print_program};

    let ident = |name: &str| Expr::ident(Symbol::intern(name));
    let div20 = |twips: i32| {
        Expr::spanless(ExprKind::Binary {
            op: BinOp::Div,
            left: Box::new(Expr::number(twips.to_string())),
            right: Box::new(Expr::number("20")),
        })
    };
    let assign = |target: Expr, value: Expr| {
        Stmt::new(StmtKind::Expr(Expr::spanless(ExprKind::Assign {
            op: AssignOp::Eq,
            target: Box::new(target),
            value: Box::new(value),
        })))
    };
    let ctor = FunctionDef::new(
        Some(Symbol::intern(class)),
        FunctionSig::new(Vec::new(), None),
    )
    .with_attrs(Attrs::from_strs(&["public"]))
    .with_statements(vec![
        Stmt::new(StmtKind::SuperCall {
            args: Vec::new(),
            span: Span::ZERO,
        }),
        assign(ident("initialWidth"), div20(width_twips)),
        assign(ident("initialHeight"), div20(height_twips)),
    ]);
    let getter = FunctionDef::new_getter(
        Symbol::intern("movieClipData"),
        FunctionSig::new(Vec::new(), Some(TypeRef::simple_spanless("ByteArray"))),
    )
    .with_attrs(Attrs::from_strs(&["override", "public"]))
    .with_statements(vec![
        Stmt::new(StmtKind::If {
            cond: Expr::spanless(ExprKind::Binary {
                op: BinOp::EqEq,
                left: Box::new(ident("bytes")),
                right: Box::new(Expr::null()),
            }),
            then_branch: Box::new(Stmt::new(StmtKind::Block(vec![assign(
                ident("bytes"),
                Expr::call(
                    ident("ByteArray"),
                    vec![Expr::spanless(ExprKind::New {
                        callee: Box::new(ident("dataClass")),
                        args: Vec::new(),
                    })],
                ),
            )]))),
            else_branch: None,
        }),
        Stmt::new(StmtKind::Return {
            expr: Some(ident("bytes")),
            span: Span::ZERO,
        }),
    ]);
    let bytes_var = VarDef::new(
        false,
        vec![
            VarBinding::new(Symbol::intern("bytes"))
                .with_type(Some(TypeRef::simple_spanless("ByteArray")))
                .with_init(Some(Expr::null())),
        ],
    )
    .with_attrs(Attrs::from_strs(&["private", "static"]));
    let data_var = VarDef::new(
        false,
        vec![
            VarBinding::new(Symbol::intern("dataClass"))
                .with_type(Some(TypeRef::simple_spanless("Class"))),
        ],
    )
    .with_attrs(Attrs::from_strs(&["public"]))
    .with_metadata(vec![MetaData::new(
        "Embed",
        vec![
            MetaItem::key_value("_resolvedSource", resolved_source.to_string()),
            MetaItem::key_value("mimeType", "application/octet-stream"),
        ],
    )]);
    let class_def = ClassDef::new(
        Symbol::intern(class),
        vec![
            Stmt::new(StmtKind::Function(ctor)),
            Stmt::new(StmtKind::Var(bytes_var)),
            Stmt::new(StmtKind::Function(getter)),
            Stmt::new(StmtKind::Var(data_var)),
        ],
    )
    .with_attrs(Attrs::from_strs(&["public"]))
    .with_base(Some(TypeRef::simple_spanless("MovieClipLoaderAsset")));
    let package_name = if package.is_empty() {
        None
    } else {
        Some(Symbol::intern(package))
    };
    let program = Program::new(
        vec![Package::new(
            package_name,
            vec![
                PackageItem::Import(Import::new(ImportPath::parse(
                    "mx.core.MovieClipLoaderAsset",
                ))),
                PackageItem::Import(Import::new(ImportPath::parse("flash.utils.ByteArray"))),
                PackageItem::Stmt(Box::new(Stmt::new(StmtKind::Class(class_def)))),
            ],
        )],
        Vec::new(),
    );
    print_program(
        &program,
        &PrintOptions {
            indent_package_contents: false,
            open_brace_new_line: true,
            insert_space_after_type_colon: false,
            max_width: 1_000_000,
            ..PrintOptions::default()
        },
    )
}

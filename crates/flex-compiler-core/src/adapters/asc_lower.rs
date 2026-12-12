//! ASC lowering onto the `flex-as3` mini AST plus the shared `generate` tail.

use super::fail;
use crate::{CompilationUnit, CompileError, Source, Stage};

/// Map a driver [`Stage`] onto the `flex-as3` extension phase.
/// Driver-only stages (`Preprocess`, `Postprocess`, resolve steps) need no
/// extension call and map to `None`.
pub(super) fn as3_phase(stage: Stage) -> Option<flex_as3::passes::Phase> {
    use flex_as3::passes::Phase as P;
    match stage {
        Stage::Parse1 => Some(P::Parse1),
        Stage::Parse2 => Some(P::Parse2),
        Stage::Analyze1 => Some(P::Analyze1),
        Stage::Analyze2 => Some(P::Analyze2),
        Stage::Analyze3 => Some(P::Analyze3),
        Stage::Analyze4 => Some(P::Analyze4),
        Stage::Generate => Some(P::Generate),
        _ => None,
    }
}

/// Lower an `asc-frontend` program onto the `flex-as3` mini AST so the real
/// extension passes can run over real declarations.
///
/// Covers packages, top-level classes/interfaces, superclasses, implemented
/// interfaces, package imports, and class-level metadata names. Member bodies
/// stay opaque — [`lower_full`] is the real lowering (members, types,
/// metadata, initializers) the `generate` tail runs on.
#[must_use]
pub fn lower_asc_program(program: &asc_frontend::ast::Program) -> flex_as3::ast::Program {
    use asc_frontend::ast::PackageItem;
    let mut out = flex_as3::ast::Program {
        classes: Vec::new(),
    };
    for pkg in &program.packages {
        let package = pkg.name.clone().unwrap_or_default();
        let imports: Vec<String> = pkg
            .items
            .iter()
            .filter_map(|item| match item {
                PackageItem::Import(import) => Some(import.path.clone()),
                PackageItem::Stmt(_) => None,
            })
            .collect();
        for item in &pkg.items {
            let PackageItem::Stmt(stmt) = item else {
                continue;
            };
            lower_stmt(stmt, &package, &imports, &mut out);
        }
    }
    for stmt in &program.statements {
        lower_stmt(stmt, "", &[], &mut out);
    }
    out
}

fn lower_stmt(
    stmt: &asc_frontend::ast::Stmt,
    package: &str,
    imports: &[String],
    out: &mut flex_as3::ast::Program,
) {
    use asc_frontend::ast::Stmt;
    match stmt {
        Stmt::Class(class) => {
            let mut def = flex_as3::ast::ClassDef::new(&class.name);
            def.package = package.to_string();
            def.super_class = class
                .base
                .as_ref()
                .map(asc_frontend::ast::TypeExpression::qualified);
            def.interfaces = class
                .interfaces
                .iter()
                .map(asc_frontend::ast::TypeExpression::qualified)
                .collect();
            def.imports = imports.to_vec();
            def.metadata = class
                .attrs
                .iter()
                .map(|attr| flex_as3::ast::Metadata::plain(attr))
                .collect();
            out.classes.push(def);
        }
        Stmt::Interface(iface) => {
            let mut def = flex_as3::ast::ClassDef::new(&iface.name);
            def.package = package.to_string();
            def.interfaces = iface
                .bases
                .iter()
                .map(asc_frontend::ast::TypeExpression::qualified)
                .collect();
            def.imports = imports.to_vec();
            out.classes.push(def);
        }
        _ => {}
    }
}

/// Real lowering for the `generate` tail: every member with its type,
/// modifiers, re-collected metadata and initializer (the parser drops
/// `[...]` blocks, so the source text goes along for the rescrape).
/// See `flex-as3::lowering::lower_typed`.
#[must_use]
pub fn lower_full(
    program: &asc_frontend::ast::Program,
    source_text: &str,
) -> flex_as3::ast::Program {
    flex_as3::lowering::lower_typed(program, source_text)
}

/// Mirror mini-program rewrites onto a cloned real tree so generated
/// method bodies reach the ABC emitter. `program` is the parsed unit,
/// `mini` the post-pass lowered program, `plans` the finished extension
/// state. Pure tree surgery: untouched members keep their exact nodes.
pub fn rewrite_program(
    program: &mut asc_frontend::ast::Program,
    mini: &flex_as3::ast::Program,
    plans: &flex_as3::rewrite::Plans<'_>,
) -> Result<(), String> {
    flex_as3::rewrite::apply(program, mini, plans).map_err(|err| err.to_string())
}

/// Run the eight real `flex-as3` extension passes for one phase over a
/// lowered program. `Level::Error` diagnostics become the returned `Err`.
pub(super) fn run_as3_extensions(
    phase: flex_as3::passes::Phase,
    program: &mut flex_as3::ast::Program,
) -> Result<(), String> {
    use flex_as3::passes::Extension;
    let mut signature = flex_as3::signature::SignatureExtension::default();
    let mut embed = flex_as3::embed::EmbedExtension::new();
    let mut style = flex_as3::style::StyleExtension::new();
    let mut host = flex_as3::host_component::HostComponentExtension::default();
    let mut skin_part = flex_as3::skin_part::SkinPartExtension::new();
    let mut bindable = flex_as3::binding::BindableExtension::new();
    let mut databinding = flex_as3::databinding::DataBindingExtension::new();
    let mut managed = flex_as3::managed::ManagedExtension::new();
    let mut refs: [&mut dyn Extension; 8] = [
        &mut signature,
        &mut embed,
        &mut style,
        &mut host,
        &mut skin_part,
        &mut bindable,
        &mut databinding,
        &mut managed,
    ];
    let types = flex_as3::lowering::build_class_infos(program);
    let diags = flex_as3::passes::run_phase(&mut refs, phase, program, &types);
    let errors: Vec<String> = diags
        .iter()
        .filter(|diag| diag.level == flex_as3::passes::Level::Error)
        .map(|diag| diag.msg.clone())
        .collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

/// Record the `[Embed]` extension's outputs on the unit: each embed's
/// synthetic class is a dependency (the reference links the generated
/// asset class from the document), and the generated asset sources are
/// kept for the prelink to compile.
fn record_embeds(unit: &mut CompilationUnit, embed: &flex_as3::embed::EmbedExtension) {
    for asset in &embed.assets {
        unit.add_dependency(asset.asset_class.clone());
        unit.embeds.push(crate::UnitEmbed {
            class_name: asset.asset_class.clone(),
            args: asset.embed_map.clone(),
        });
    }
    for (qname, code) in &embed.generated {
        if !unit.embed_classes.iter().any(|(name, _)| name == qname) {
            // Default-package asset classes come out as a bare `{` block;
            // the source needs the `package` keyword to declare the class.
            let code = match code.strip_prefix('{') {
                Some(rest) => format!("package {{{rest}"),
                None => code.clone(),
            };
            // Transcoders that bake file content into the generated
            // source (`XMLTranscoder`, `MovieTranscoder` whole-SWF)
            // replace the generic carrier here, beside the file.
            let code = special_embed_source(unit, embed, qname).unwrap_or(code);
            unit.embed_classes.push((qname.clone(), code));
        }
    }
}

/// Generated-source substitution for content-baking transcoders,
/// mirroring `XMLTranscoder.generateSource` and
/// `MovieTranscoder.generateTopLevelLoaderSource`. `None` keeps the
/// generic `EmbedClass.vm` carrier (also when the file is unreadable —
/// the checker already diagnosed it).
fn special_embed_source(
    unit: &CompilationUnit,
    embed: &flex_as3::embed::EmbedExtension,
    qname: &str,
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
    if mime.as_deref() == Some("text/xml") || (mime.is_none() && ext == "xml") {
        let bytes = std::fs::read(base.join(&asset.source)).ok()?;
        let text = String::from_utf8_lossy(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes));
        return Some(format!(
            "package {} {{ public class {} {{ public static var data:XML = {}; }} }}",
            asset.package, short, text
        ));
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
        let (width, height) = swf_stage_px(&bytes)?;
        let resolved = asset.source.replace('\\', "/");
        return Some(format!(
            "package {}\n{{\nimport mx.core.MovieClipLoaderAsset;\n\
             import flash.utils.ByteArray;\n\n\
             public class {} extends MovieClipLoaderAsset\n{{\n\
             \tpublic function {}()\n\t{{\n\t\tsuper();\n\
             \t\tinitialWidth={width};\n\t\tinitialHeight={height};\n\t}}\n\
             \tprivate static var bytes:ByteArray = null;\n\n\
             \toverride public function get movieClipData():ByteArray\n\t{{\n\
             \t\tif (bytes == null)\n\t\t{{\n\
             \t\t\tbytes = ByteArray( new dataClass() );\n\t\t}}\n\
             \t\treturn bytes;\n\t}}\n\n\
             \t[Embed(_resolvedSource='{resolved}', mimeType='application/octet-stream')]\n\
             \tpublic var dataClass:Class;\n}}\n}}\n",
            asset.package, short, short
        ));
    }
    None
}

/// Stage size in pixels (`MovieTranscoder.getSwfSize`: twips / 20).
fn swf_stage_px(bytes: &[u8]) -> Option<(i32, i32)> {
    let buf = swf::decompress_swf(bytes).ok()?;
    let movie = swf::parse_swf(&buf).ok()?;
    let size = movie.header.stage_size();
    Some((
        (size.x_max.get() - size.x_min.get()) / 20,
        (size.y_max.get() - size.y_min.get()) / 20,
    ))
}

/// Drop synthetic `[Embed]` asset classes from the patched tree before
/// ABC emission: the rewrite merges them so later passes can see them,
/// but Java compiles each generated asset source as its own unit (the
/// prelink loop over `unit.embed_classes`), so the host unit's ABC must
/// not also define them. Classes the user wrote are never stripped.
fn strip_embed_classes(
    patched: &mut asc_frontend::ast::Program,
    original: &asc_frontend::ast::Program,
    unit: &CompilationUnit,
) {
    if unit.embed_classes.is_empty() {
        return;
    }
    let generated: std::collections::HashSet<&str> = unit
        .embed_classes
        .iter()
        .map(|(qname, _)| qname.as_str())
        .collect();
    let user: std::collections::HashSet<String> = class_qnames(original).into_iter().collect();
    let strip = |qname: &str| generated.contains(qname) && !user.contains(qname);
    for package in &mut patched.packages {
        let pkg = package.name.as_deref().unwrap_or("");
        package.items.retain(|item| match item {
            asc_frontend::ast::PackageItem::Stmt(stmt) => match stmt.as_ref() {
                asc_frontend::ast::Stmt::Class(c) => !strip(&qualified(pkg, &c.name)),
                _ => true,
            },
            asc_frontend::ast::PackageItem::Import(_) => true,
        });
    }
    patched.statements.retain(|stmt| match stmt {
        asc_frontend::ast::Stmt::Class(c) => !strip(&c.name),
        _ => true,
    });
}

fn qualified(package: &str, name: &str) -> String {
    if package.is_empty() {
        name.to_string()
    } else {
        format!("{package}.{name}")
    }
}

fn class_qnames(program: &asc_frontend::ast::Program) -> Vec<String> {
    let mut out = Vec::new();
    for package in &program.packages {
        let pkg = package.name.as_deref().unwrap_or("");
        for item in &package.items {
            if let asc_frontend::ast::PackageItem::Stmt(stmt) = item
                && let asc_frontend::ast::Stmt::Class(c) = stmt.as_ref()
            {
                out.push(qualified(pkg, &c.name));
            }
        }
    }
    for stmt in &program.statements {
        if let asc_frontend::ast::Stmt::Class(c) = stmt {
            out.push(c.name.clone());
        }
    }
    out
}

/// Shared `generate` tail: run all eight `flex-as3` extension passes over
/// the really-lowered program, mirror the rewrites (real method bodies)
/// onto a cloned real tree, then emit ABC bytes from the patched tree
/// into the unit. Every adapter ends here, so all link input is genuine
/// ABC, never UTF-8 renders. `program_text` is the exact source the
/// program parsed from (the parser drops `[...]` blocks, so the passes
/// re-collect metadata from it).
pub(super) fn finish_generate(
    source: &Source,
    unit: &mut CompilationUnit,
    program: &asc_frontend::ast::Program,
    program_text: &str,
) -> Result<(), CompileError> {
    finish_generate_with(
        source,
        unit,
        program,
        program_text,
        crate::abc_emit::EmitOptions::default(),
    )
}

/// [`finish_generate`] with explicit emission options (the ASC
/// adapter's `-compiler.debug` / `keep-as3-metadata` slice).
pub(super) fn finish_generate_with(
    source: &Source,
    unit: &mut CompilationUnit,
    program: &asc_frontend::ast::Program,
    program_text: &str,
    opts: crate::abc_emit::EmitOptions,
) -> Result<(), CompileError> {
    let mut lowered = lower_full(program, program_text);
    let types = flex_as3::lowering::build_class_infos(&lowered);
    let (state, diags) = flex_as3::run_all_phases(&mut lowered, &types);
    let errors: Vec<String> = diags
        .iter()
        .filter(|diag| diag.level == flex_as3::passes::Level::Error)
        .map(|diag| diag.msg.clone())
        .collect();
    if !errors.is_empty() {
        return Err(fail(source, Stage::Generate, errors.join("; ")));
    }
    record_embeds(unit, &state.embed);
    // Forward-reference census (mirrors the joint-compile name walk): the
    // driver reads this unit's references to mark other units' classes as
    // placeholders before their `generate` runs.
    unit.defined_classes = abc::emitter::refs::defined_classes(program);
    unit.referenced_names = abc::emitter::refs::referenced_names(program);
    let placeholders: std::collections::HashSet<String> =
        unit.placeholders.iter().cloned().collect();
    let mut patched = program.clone();
    rewrite_program(&mut patched, &lowered, &flex_as3::plans_of(&state))
        .map_err(|message| fail(source, Stage::Generate, message))?;
    strip_embed_classes(&mut patched, program, unit);
    let bytes =
        crate::abc_emit::emit_program_abc_with_placeholders_opts(&patched, placeholders, opts)
            .map_err(|message| fail(source, Stage::Generate, message))?;
    unit.context.set("abc.bytes", bytes.len().to_string());
    unit.bytes = Some(bytes);
    Ok(())
}

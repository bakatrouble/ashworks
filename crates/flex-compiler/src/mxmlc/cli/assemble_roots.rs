//! Forced link roots for the assemble phase (split from `assemble` for the
//! layout cap): `-frames.frame` classes, `[Frame]` extra classes, generated
//! loader classes (`CompilationUnit.loaderClass`) and `-includes`.

use super::drive::Driven;

/// Forced link roots: `-frames.frame` classes (frame export), the `[Frame]`
/// extra classes of the compiled units, and `-includes` (mxmlc spelling of
/// compc `-include-classes`, like Java's `getIncludeClasses`), colon-folded
/// like the catalog defs.
#[expect(
    clippy::cognitive_complexity,
    reason = "forced root inventory mirrors the sequential link-root stages; splitting would scatter one call site"
)]
pub(crate) fn extra_link_roots(
    driven: &Driven,
    request: &super::compile::CompileRequest<'_>,
) -> Vec<String> {
    let args = request.args;
    let target = request.target;
    let mut extra_roots: Vec<String> = Vec::new();
    for frame in &driven.frames {
        extra_roots.extend(frame.classes.iter().cloned());
    }
    for unit in &driven.link_input.units {
        for class in unit.defs.extra_classes() {
            let class = class.to_string();
            if !extra_roots.contains(&class) {
                extra_roots.push(class);
            }
        }
        // `FlexMovie.buildFrames` recurses through `unit.loaderClass` before
        // building the unit's own frame (`FlexMovie.java:130-133`), so the
        // generated factory is a frame-class root even though it is not an
        // `extraClass` (`SyntaxTreeEvaluator.java:574-581`).
        if let Some(factory) = unit
            .context
            .get("frame.loader_class")
            .or_else(|| unit.context.get("mxml.frame_factory"))
            .filter(|class| !class.is_empty())
            && !extra_roots.iter().any(|root| root == factory)
        {
            extra_roots.push(factory.to_string());
        }
    }
    for value in &args.swc_rsl.includes {
        for piece in value.split(',') {
            let piece = piece.trim();
            if !piece.is_empty() {
                let colon = flex_ids::QName::parse_any(piece).colon().to_string();
                if !extra_roots.contains(&colon) {
                    extra_roots.push(colon);
                }
            }
        }
    }
    // `-compiler.include-libraries`: every catalog def of the named
    // SWCs is a forced root (`CompilerSwcContext.load:105-114` adds the
    // include group's script map to `includes`).
    for def in super::drive_keep_config::include_library_defs(request) {
        if !extra_roots.contains(&def) {
            extra_roots.push(def);
        }
    }
    // A stylesheet main boots through its generated module factory
    // (`FlexBootstrap::preloaded`), which no other unit references.
    if target.to_ascii_lowercase().ends_with(".css") {
        for unit in &driven.link_input.units {
            for def in unit.defs.definitions() {
                let def = def.to_string();
                if def.ends_with("_mx_core_FlexModuleFactory") && !extra_roots.contains(&def) {
                    extra_roots.push(def);
                }
            }
        }
    }
    // Force-link bytecode-only generated classes (PreLink.java:2667-2670).
    extra_roots.extend(super::closure::forced_generated_roots(
        &driven.link_input.units,
    ));
    extra_roots
}

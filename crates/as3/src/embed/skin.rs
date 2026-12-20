//! Skin-class link dependency collection.
//!
//! Java `EmbedSkinClassEvaluator` visits every `[Embed]` metadata node in
//! parse1 — not just class-level ones — and adds each `skinClass` value to
//! the unit's inheritance dependencies, so the skin class is parsed and
//! linked. A sourceless skin embed stages no asset of its own; this
//! dependency is what pulls the skin class into the compile.

use crate::ast::Program;

/// Record class-level `[Embed]` refs and the `skinClass` of every `[Embed]`
/// metadata node (class- or member-level) into the corresponding lists.
pub(super) fn collect(
    program: &Program,
    class_embeds: &mut Vec<String>,
    skin_classes: &mut Vec<String>,
) {
    for class in &program.classes {
        let embed_meta = class.metadata.iter().chain(
            class
                .members
                .iter()
                .filter_map(|member| match member {
                    crate::ast::Member::Var(v) => Some(v.metadata.iter()),
                    _ => None,
                })
                .flatten(),
        );
        for meta in embed_meta {
            if meta.id == "Embed"
                && let Some(skin) = meta.value("skinClass")
            {
                skin_classes.push(skin.to_string());
            }
        }
        if class.metadata.iter().any(|m| m.id == "Embed") {
            class_embeds.push(class.name.clone());
        }
    }
}

/// Java `SkinTranscoder.doTranscode`/`generateSource`
/// (`SkinTranscoder.java:66-77,87-108`) for `[Embed(skinClass)]`: look up
/// the base skin class info and render `SkinClass.vm` with the flags the
/// reference derives from `TypeAnalyzer.analyzeClass`. The emitter itself
/// lives in `flex-mxml` (the hand-rolled `SkinClass.vm` port).
pub(super) fn generate(
    package: &str,
    class_name: &str,
    skin_class: &str,
    chains: &[(String, Option<String>)],
    types: &std::collections::HashMap<String, crate::passes::ClassInfo>,
) -> String {
    let short = skin_class.rsplit(['.', ':']).next().unwrap_or(skin_class);
    // Skin class info plus ancestors along the in-program chain:
    // Java asks with `inherited=true`
    // (`ClassInfo.definesGetter(name, true)`,
    // `ClassInfo.java:99-109`; `definesFunction`,
    // `ClassInfo.java:87-97`). `build_class_infos` already flattens
    // inheritance for driver-supplied tables; the walk also covers
    // externally supplied per-class maps.
    let infos = skin_info_chain(skin_class, short, chains, types);
    let implements = |name: &str| infos.iter().any(|info| info.implements(name));
    let defines_getter = |name: &str| infos.iter().any(|info| info.defines_getter(name));
    let defines_function = |name: &str| infos.iter().any(|info| info.defines_function(name));
    // `flexMovieClipOrSprite`: `extendsClass(FlexMovieClip|FlexSprite)`
    // (SkinTranscoder.java:100-103), which also matches the class
    // itself (`ClassInfo.java:217-227`).
    let flex_sprite = matches!(short, "FlexMovieClip" | "FlexSprite")
        || chain_reaches_flex_sprite(skin_class, short, chains);
    let flags = flex_mxml::skin::SkinFlags {
        package: package.to_string(),
        class_name: class_name.to_string(),
        base_class: skin_class.to_string(),
        needs_name: !flex_sprite,
        needs_to_string: !flex_sprite,
        // Getters only (`SkinTranscoder.java:93-97`): a var/function
        // named `borderMetrics` does not satisfy `definesGetter`.
        needs_measured_width: !defines_getter("measuredWidth"),
        needs_measured_height: !defines_getter("measuredHeight"),
        needs_iborder: !implements("mx.core.IBorder"),
        needs_border_metrics: !defines_getter("borderMetrics"),
        needs_iflexdisplayobject: !implements("mx.core.IFlexDisplayObject"),
        // Functions only (`SkinTranscoder.java:98-99`).
        needs_move: !defines_function("move"),
        needs_set_actual_size: !defines_function("setActualSize"),
    };
    flex_mxml::skin::generate_skin(&flags)
}

/// Lookup by full dotted name, short name, or colon form.
fn lookup<'a>(
    types: &'a std::collections::HashMap<String, crate::passes::ClassInfo>,
    name: &str,
) -> Option<&'a crate::passes::ClassInfo> {
    let short = name.rsplit(['.', ':']).next().unwrap_or(name);
    types
        .get(name)
        .or_else(|| types.get(short))
        .or_else(|| types.get(&name.replace('.', ":")))
        .or_else(|| types.get(&name.replace(':', ".")))
}

/// Skin info + ancestor infos along `chains` (cycle-capped).
fn skin_info_chain<'a>(
    skin_class: &str,
    short: &str,
    chains: &[(String, Option<String>)],
    types: &'a std::collections::HashMap<String, crate::passes::ClassInfo>,
) -> Vec<&'a crate::passes::ClassInfo> {
    let mut infos = Vec::new();
    if let Some(info) = lookup(types, skin_class) {
        infos.push(info);
    }
    let mut current = chains
        .iter()
        .find(|(name, _)| name == short || name == skin_class)
        .and_then(|(_, base)| base.clone());
    let mut seen = 0;
    while let Some(base) = current {
        seen += 1;
        if seen > 64 {
            break;
        }
        if let Some(info) = lookup(types, &base)
            && !infos.iter().any(|existing| std::ptr::eq(*existing, info))
        {
            infos.push(info);
        }
        let base_short = base.rsplit(['.', ':']).next().unwrap_or(&base).to_string();
        current = chains
            .iter()
            .find(|(name, _)| *name == base || *name == base_short)
            .and_then(|(_, sup)| sup.clone());
    }
    infos
}

/// Whether the superclass chain reaches `FlexMovieClip`/`FlexSprite`
/// by name (`extendsClass` over the in-program chain).
fn chain_reaches_flex_sprite(
    skin_class: &str,
    short: &str,
    chains: &[(String, Option<String>)],
) -> bool {
    let mut current = chains
        .iter()
        .find(|(name, _)| name == short || name == skin_class)
        .and_then(|(_, base)| base.clone());
    let mut seen = 0;
    while let Some(base) = current {
        seen += 1;
        if seen > 64 {
            break;
        }
        let base_short = base.rsplit(['.', ':']).next().unwrap_or(&base);
        if matches!(base_short, "FlexMovieClip" | "FlexSprite") {
            return true;
        }
        current = chains
            .iter()
            .find(|(name, _)| *name == base || *name == base_short)
            .and_then(|(_, sup)| sup.clone());
    }
    false
}

/// Immutable `(class, superclass)` census captured before the mutable
/// parse2 walk so skin subclasses can resolve their base chain.
pub(super) fn class_chains(program: &Program) -> Vec<(String, Option<String>)> {
    program
        .classes
        .iter()
        .map(|c| (c.name.clone(), c.super_class.clone()))
        .collect()
}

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

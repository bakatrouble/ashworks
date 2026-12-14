//! `[Embed(skinClass)]` link dependency (Java `EmbedSkinClassEvaluator`).

use crate::CompilationUnit;

/// Add each `[Embed(skinClass="...")]` skin class to the unit's inheritance
/// deps, so the skin class links even though a sourceless skin embed stages
/// no asset of its own.
pub(super) fn record_skin_deps(unit: &mut CompilationUnit, skins: &[String]) {
    for skin in skins {
        // Java `EmbedSkinClassEvaluator.java:60` adds the skin class to the
        // unit's `inheritance` set, so it is a `pre` edge (and drives the
        // reference's class emission order), not a plain dependency.
        unit.add_dependency_kinded(skin.clone(), "i");
    }
}

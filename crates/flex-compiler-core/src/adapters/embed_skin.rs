//! `[Embed(skinClass)]` link dependency (Java `EmbedSkinClassEvaluator`).

use crate::CompilationUnit;

/// Add each `[Embed(skinClass="...")]` skin class to the unit's inheritance
/// deps, so the skin class links even though a sourceless skin embed stages
/// no asset of its own.
pub(super) fn record_skin_deps(unit: &mut CompilationUnit, skins: &[String]) {
    for skin in skins {
        unit.add_dependency(skin.clone());
    }
}

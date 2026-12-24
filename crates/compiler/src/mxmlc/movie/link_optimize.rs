//! Stage 4/5b optimizer run for [`super::link::link_movie_reported`]
//! plus the final-id seed for staged asset defines (split from
//! `link` for the layout cap).

use crate::mxmlc::cli::xfl_renumber::max_define_id;
use crate::mxmlc::staging::FrameEntry;

use super::link::{movie_shake_roots, optimize_frames};

/// First final character id for staged asset defines: above any
/// pre-staged XFL `defs()` characters (empty on non-XFL paths,
/// keeping the historical id assignment there).
pub(super) fn seeded_asset_first_id(defs_tags: &[swf::Tag<'_>]) -> u16 {
    max_define_id(defs_tags).saturating_add(1).max(1)
}

/// Inputs of [`run_optimize_stage`].
pub(super) struct OptimizeStage<'a, 'b> {
    pub(super) loader_merged: &'a mut Option<super::frame_abcs::FrameAbcs>,
    pub(super) merged: &'a mut super::frame_abcs::FrameAbcs,
    pub(super) extra_abcs: &'a mut [Option<super::frame_abcs::FrameAbcs>],
    pub(super) bootstrap: &'a ash_linker::FlexBootstrap,
    pub(super) assets: &'b super::asset_block::AssetBlock<'b>,
    pub(super) extra_frames: &'a [FrameEntry],
    pub(super) registration: &'a ash_linker::RegistrationOutputs,
    pub(super) has_rsl: bool,
    pub(super) optimizer: Option<&'a ash_abc_core::OptimizeConfig>,
    pub(super) jobs: usize,
}

/// Stage 4/5b: shake roots, then the explicit optimizer when
/// configured (`None` => byte-identical output, empty reports).
pub(super) fn run_optimize_stage(
    inputs: &mut OptimizeStage<'_, '_>,
) -> Vec<ash_abc_core::OptimizeReport> {
    let shake_roots = movie_shake_roots(
        inputs.bootstrap,
        inputs.assets,
        inputs.extra_frames,
        inputs.registration,
        inputs.has_rsl,
        inputs.bootstrap.loader_class.is_some() || inputs.loader_merged.is_some(),
        inputs.loader_merged.is_some()
            || !inputs.merged.extra.is_empty()
            || inputs.extra_abcs.iter().any(Option::is_some),
    );
    let mut reports: Vec<ash_abc_core::OptimizeReport> = Vec::new();
    if let Some(config) = inputs.optimizer {
        optimize_frames(
            &mut *inputs.loader_merged,
            &mut *inputs.merged,
            &mut *inputs.extra_abcs,
            *config,
            inputs.jobs,
            &shake_roots,
            &mut reports,
        );
    }
    reports
}

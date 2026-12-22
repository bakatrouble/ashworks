//! Reproducible SWF emission: default volatile stamps
//! derive from the reproducible epoch, never the wall clock, pid,
//! or run, so two emissions of the same spec are byte-identical.

use ash_linker::link::minimal_abc_bytes;
use ash_linker::movie::{
    FlexFrame, FlexMovieConfig, FlexMovieSpec, current_metadata_date, current_product_date,
    debug_id, emit_movie,
};
use ash_swc::write::dostime::medium_date;
use ash_swc::write::dostime::repro_epoch_millis;

fn spec(debug: bool) -> FlexMovieSpec<'static> {
    FlexMovieSpec {
        config: FlexMovieConfig {
            debug,
            ..FlexMovieConfig::default()
        },
        top_level_class: Some("Main".to_string()),
        frames: vec![FlexFrame::app_frame(
            "Main",
            "frame1",
            minimal_abc_bytes(),
            vec![],
        )],
    }
}

#[test]
fn default_emission_is_byte_identical_across_runs() {
    for debug in [false, true] {
        let a = emit_movie(spec(debug)).expect("emit a");
        let b = emit_movie(spec(debug)).expect("emit b");
        assert_eq!(a, b, "debug={debug}: repeated emission diverged");
    }
}

#[test]
fn volatile_stamps_are_the_reproducible_epoch() {
    let epoch = repro_epoch_millis();
    assert_eq!(current_product_date(), u64::try_from(epoch).unwrap_or(0));
    assert_eq!(current_metadata_date(), medium_date(epoch));
    assert_eq!(debug_id(), [0u8; 16], "DebugId must be the neutral zero");
}

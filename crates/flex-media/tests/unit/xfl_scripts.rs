//! Frame-script surfacing tests (`Lowerer::symbol_frame_scripts`):
//! read-only `Frame.script` exposure for the compiler lane's
//! timeline-class generation; sprite gating unchanged.

use super::xfl::{frame_with, layer_with, symbol_with, timeline_with};

#[test]
fn frame_scripts_surface_in_frame_order() {
    // Mirrors paired sparkle (EyeMakeup): frame-0 script with
    // stop()/shineTimer() + function decls, frame-94 script
    // gotoAndStop(1). Surfacing is read-only: gating unchanged.
    let mut f0 = frame_with(vec![], 0, None);
    f0.script = Some(
        "import flash.events.TimerEvent;\nstop();\nshineTimer();\n\
         function shineTimer():void {}\nfunction getRandomInt(max) { return 0; }"
            .to_string(),
    );
    let mut f94 = frame_with(vec![], 94, Some("motion"));
    f94.script = Some("gotoAndStop(1);".to_string());
    let sparkle_like = symbol_with(
        "sparkle",
        timeline_with(vec![layer_with(
            "Shine",
            flex_xfl::LayerType::Normal,
            vec![f0, f94],
        )]),
    );
    let plain = symbol_with(
        "Plain",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![], 0, None)],
        )]),
    );
    let symbols = vec![sparkle_like, plain];
    let lowerer = flex_media::Lowerer::new(&symbols);
    let scripts = lowerer.symbol_frame_scripts(&symbols[0]);
    assert_eq!(scripts.len(), 2);
    assert_eq!(scripts[0].frame_index, 0);
    assert!(scripts[0].source.contains("stop();"));
    assert!(scripts[0].source.contains("shineTimer();"));
    assert_eq!(
        scripts[1],
        flex_media::FrameScript {
            frame_index: 94,
            source: "gotoAndStop(1);".to_string(),
        }
    );
    assert!(lowerer.symbol_frame_scripts(&symbols[1]).is_empty());
    // Gating unchanged: scripted/tweened timelines still gate.
    let mut gated = flex_media::Lowerer::new(&symbols);
    assert!(gated.symbol_sprite(&symbols[0]).is_none());
}

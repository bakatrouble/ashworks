//! Splash asset frame placement: the splash `@Embed` rides the
//! generated loader unit, so its define lands on the loader frame
//! (`SimpleMovie.exportUnitOnFrame`, `SimpleMovie.java:258-284`).

use super::movie_assets::{link_inputs_with, reachable_of};
use flex_compiler::mxmlc::movie::link::link_movie;

/// Per-frame `(binary defines, SymbolClass links)` of an emitted
/// movie, split at `ShowFrame` (owned summaries; tags borrow the
/// decompressed buffer).
type FrameSummary = (Vec<(u16, Vec<u8>)>, Vec<(u16, String)>);

fn frame_summaries(bytes: &[u8]) -> Vec<FrameSummary> {
    let buf = swf::decompress_swf(bytes).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    let mut frames = vec![(Vec::new(), Vec::new())];
    for tag in &movie.tags {
        let current = frames.last_mut().expect("frame");
        match tag {
            swf::Tag::DefineBinaryData(data) => {
                current.0.push((data.id, data.data.to_vec()));
            }
            swf::Tag::SymbolClass(links) => {
                current.1.extend(
                    links
                        .iter()
                        .map(|link| (link.id, link.class_name.to_string_lossy(swf::UTF_8))),
                );
            }
            swf::Tag::ShowFrame => frames.push((Vec::new(), Vec::new())),
            _ => {}
        }
    }
    frames
}

#[test]
fn splash_embed_defines_on_loader_frame_and_app_embed_binds_it() {
    // Reference `SimpleMovie.exportUnitOnFrame` (reached per frame from
    // `FlexMovie.java:219-229`): the splash embed rides the generated
    // loader unit, so its define lands on frame 1; an app embed with
    // identical bytes defines nothing new (`MovieEncoder.define`'s
    // movie-wide `done` set) but still binds the shared id on frame 2.
    let payload = b"shared-image-bytes".to_vec();
    let mut loader_unit = flex_linker::LinkUnit::new(
        "_Main_mx_managers_SystemManager.as",
        &["_Main_mx_managers_SystemManager"],
        flex_linker::minimal_abc_bytes(),
        false,
    );
    loader_unit.embeds.push(flex_linker::EmbedAsset::new(
        "splash.Img",
        flex_linker::AssetKind::Binary,
        payload.clone(),
    ));
    let mut app_unit = flex_linker::LinkUnit::new(
        "Main.mxml",
        &["Main"],
        flex_linker::minimal_abc_bytes(),
        true,
    );
    app_unit.embeds.push(flex_linker::EmbedAsset::new(
        "app.Img",
        flex_linker::AssetKind::Binary,
        payload,
    ));
    let units = vec![loader_unit, app_unit];
    let bootstrap =
        flex_linker::FlexBootstrap::preloaded("Main", "_Main_mx_managers_SystemManager");
    let empty: &[flex_linker::FrameworkScript] = &[];
    let bytes = link_movie(link_inputs_with(
        &units,
        &bootstrap,
        empty,
        &reachable_of(&units),
    ))
    .expect("link");
    let frames = frame_summaries(&bytes);
    assert_eq!(frames[0].0, vec![(1, b"shared-image-bytes".to_vec())]);
    assert!(&frames[1].0.is_empty(), "frame 2 defines nothing new");
    assert!(
        &frames[0]
            .1
            .iter()
            .any(|(id, name)| *id == 1 && name.ends_with("splash.Img")),
        "frame 1 binds the splash class: {:?}",
        frames[0].1
    );
    assert!(
        &frames[1]
            .1
            .iter()
            .any(|(id, name)| *id == 1 && name.ends_with("app.Img")),
        "frame 2 binds the app class to the shared id: {:?}",
        frames[1].1
    );
}

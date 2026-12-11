//! Cursor-staging tests driven through the public movie link entry point.

use super::movie_assets::{
    asset_flexlib, export_assets, framework_with, link_inputs_with, linked_set, reachable_of,
    swf_tag, tiny_swf, write_asset_swc,
};
use mxmlc_cli::movie::link::link_movie;

#[test]
fn wanted_cursors_follow_the_frame_shape() {
    // Single-frame apps bind no cursors in any blessed case.
    let single = flex_linker::FlexBootstrap::single_frame("ButtonTests");
    let single_units = vec![flex_linker::LinkUnit::new(
        "ButtonTests",
        &["ButtonTests"],
        flex_linker::minimal_abc_bytes(),
        true,
    )];
    let empty: &[flex_linker::FrameworkScript] = &[];
    let bytes = link_movie(link_inputs_with(
        &single_units,
        &single,
        empty,
        &reachable_of(&single_units),
    ))
    .expect("link");
    assert!(export_assets(&bytes).is_empty());
    // Two-frame apps export BusyCursor (all 8 two-frame blessed cases).
    // DragManager linked (spark-hello-world) adds the drag cursors in
    // reference export order around BusyCursor.
    let dir = asset_flexlib(&[]);
    std::fs::create_dir_all(dir.join("projects").join("framework").join("assets"))
        .expect("create assets dir");
    let cursor_swfs: Vec<(&str, u16)> = vec![
        ("mx.skins.cursor.BusyCursor", 1),
        ("mx.skins.cursor.DragLink", 2),
        ("mx.skins.cursor.DragReject", 3),
        ("mx.skins.cursor.DragMove", 4),
        ("mx.skins.cursor.DragCopy", 5),
    ];
    let mut tags = Vec::new();
    let mut exports = Vec::new();
    for (symbol, id) in &cursor_swfs {
        let mut shape = id.to_le_bytes().to_vec();
        // Empty RECT + empty fill/line style arrays + empty style bits +
        // end-shape record.
        shape.extend_from_slice(&[0x00, 0x00, 0x00, 0x00, 0x00]);
        tags.push(swf_tag(2, &shape)); // DefineShape
        exports.push((*id, *symbol));
    }
    let count = u16::try_from(exports.len()).expect("tiny fixture");
    let mut export_body = count.to_le_bytes().to_vec();
    for (id, symbol) in &exports {
        export_body.extend_from_slice(&id.to_le_bytes());
        export_body.extend_from_slice(symbol.as_bytes());
        export_body.push(0);
    }
    tags.push(swf_tag(56, &export_body)); // ExportAssets
    std::fs::write(
        dir.join("projects")
            .join("framework")
            .join("assets")
            .join("Assets.swf"),
        tiny_swf(&tags),
    )
    .expect("write Assets.swf");
    write_asset_swc(&dir, "cursor.swc", &[]);
    let preloaded =
        flex_linker::FlexBootstrap::preloaded("Test", "_Test_mx_managers_SystemManager");
    let units = vec![flex_linker::LinkUnit::new(
        "Test",
        &["Test"],
        flex_linker::minimal_abc_bytes(),
        true,
    )];
    let framework = vec![framework_with(&dir, "cursor.swc", &[])];
    let bytes = link_movie(link_inputs_with(
        &units,
        &preloaded,
        &framework,
        &reachable_of(&units),
    ))
    .expect("link");
    assert_eq!(
        export_assets(&bytes),
        vec!["mx.skins.cursor.BusyCursor".to_string()]
    );
    // DragManager linked (spark-hello-world) adds the drag cursors in
    // reference export order around BusyCursor.
    let drag = linked_set(&["mx.managers:DragManager"]);
    let drag_defs: Vec<&str> = drag.iter().map(String::as_str).collect();
    let drag_framework = vec![framework_with(&dir, "cursor.swc", &drag_defs)];
    let bytes = link_movie(link_inputs_with(
        &units,
        &preloaded,
        &drag_framework,
        &reachable_of(&units),
    ))
    .expect("link");
    assert_eq!(
        export_assets(&bytes),
        vec![
            "mx.skins.cursor.DragLink".to_string(),
            "mx.skins.cursor.DragReject".to_string(),
            "mx.skins.cursor.DragMove".to_string(),
            "mx.skins.cursor.BusyCursor".to_string(),
            "mx.skins.cursor.DragCopy".to_string(),
        ]
    );
    std::fs::remove_dir_all(&dir).ok();
}

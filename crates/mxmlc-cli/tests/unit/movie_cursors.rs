//! Cursor-staging tests driven through the public movie link entry point.

use super::movie_assets::{
    asset_flexlib, export_assets, framework_with, link_inputs_with, linked_set, reachable_of,
    swf_tag, tiny_swf, write_asset_swc,
};
use mxmlc_cli::movie::link::link_movie;

/// Resolved `Assets.swf` source the production staging derives for
/// this fixture: no SWC in the fixture flexlib carries an
/// `Assets.swf` entry, so staging falls back to the loose file
/// (`LocalFile.getName()`, `LocalFile.java:54-63`) at
/// `<flexlib>/projects/framework/assets/Assets.swf` — the path
/// [`framework_assets_swf`] reads. The generated class names hash
/// this string (`AtEmbed.java:210-213,484-488`); the temp-dir path
/// makes the JDK bucket walk below fixture-derived, not hard-coded.
fn fixture_resolved_source(dir: &std::path::Path) -> String {
    dir.join("projects/framework/assets/Assets.swf")
        .to_string_lossy()
        .replace('\\', "/")
}

/// Expected cursor export order: Java `Assets` map bucket walk
/// (`Assets.java:42`, initial capacity 4) over the generated class
/// names at `styles_embed_classes` entries, mapped back to symbols
/// — the `wanted_cursor_symbols` rule, recomputed here from the
/// fixture's actual resolved source.
fn walk_order(symbols: &[&str], resolved_source: &str, styles_embed_classes: usize) -> Vec<String> {
    let names: Vec<String> = symbols
        .iter()
        .map(|symbol| flex_linker::cursor_embed_class_name(symbol, resolved_source))
        .collect();
    let capacity = flex_linker::hashset_capacity_from(4, styles_embed_classes);
    flex_linker::hashset_order_with_capacity(names.clone(), capacity)
        .into_iter()
        .map(|name| {
            let index = names.iter().position(|n| n == &name).unwrap_or(usize::MAX);
            symbols[index].to_string()
        })
        .collect()
}

const CURSOR_SYMBOLS: [&str; 5] = [
    "mx.skins.cursor.BusyCursor",
    "mx.skins.cursor.DragLink",
    "mx.skins.cursor.DragReject",
    "mx.skins.cursor.DragMove",
    "mx.skins.cursor.DragCopy",
];

/// `_Test_Styles` unit whose generated embed classes number `n`. They are
/// the entries Java inserts into the unit's `Assets` map, whose capacity
/// orders the staged symbols (`EmbedUtil.java:119-127`, `Assets.java:42`).
fn styles_unit_with_embeds(n: usize) -> flex_linker::LinkUnit {
    let mut unit = flex_linker::LinkUnit::new(
        "_Test_Styles.as",
        &["_Test_Styles"],
        flex_linker::minimal_abc_bytes(),
        false,
    );
    unit.embeds = (0..n)
        .map(|i| {
            flex_linker::EmbedAsset::new(
                &format!("_class_embed_css_dep{i}"),
                flex_linker::AssetKind::Binary,
                b"dep".to_vec(),
            )
            .unexported()
        })
        .collect();
    unit
}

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
    // DragManager linked adds the drag cursors in reference export
    // order around BusyCursor.
    let dir = cursor_flexlib();
    let preloaded =
        flex_linker::FlexBootstrap::preloaded("Test", "_Test_mx_managers_SystemManager");
    // The generated `_Styles` unit is what binds the cursor embeds in
    // the reference; without one (AS `ModuleBase` roots) none export.
    let units = vec![
        flex_linker::LinkUnit::new("Test", &["Test"], flex_linker::minimal_abc_bytes(), true),
        styles_unit_with_embeds(0),
    ];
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
    // DragManager linked adds the drag cursors. The Java asset map's
    // table capacity grows with the number of generated embed classes
    // (`Assets.java:42`), so the export order is the JDK bucket walk
    // over the generated class names at that capacity — derived from
    // the fixture's resolved source (see `walk_order`).
    let drag = linked_set(&["mx.managers:DragManager"]);
    let mut all_defs: Vec<String> = drag.iter().cloned().collect();
    all_defs.extend((0..52).map(|i| format!("dep{i}")));
    let drag_defs: Vec<&str> = all_defs.iter().map(String::as_str).collect();
    let drag_framework = vec![framework_with(&dir, "cursor.swc", &drag_defs)];
    let drag_units = vec![units[0].clone(), styles_unit_with_embeds(52)];
    let bytes = link_movie(link_inputs_with(
        &drag_units,
        &preloaded,
        &drag_framework,
        &reachable_of(&drag_units),
    ))
    .expect("link");
    assert_eq!(
        export_assets(&bytes),
        walk_order(&CURSOR_SYMBOLS, &fixture_resolved_source(&dir), 52)
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// Flexlib whose framework `Assets.swf` carries the five cursor shapes.
fn cursor_flexlib() -> std::path::PathBuf {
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
    dir
}

#[test]
fn embed_unit_cursor_copies_yield_to_wanted_order() {
    // The generated `_class_embed_css_…` units register their symbols
    // as unit embeds (compile order); staging must still emit each
    // cursor once, at its wanted (bucket) position — at the smaller
    // asset-map capacity BusyCursor precedes the drag cursors.
    let dir = cursor_flexlib();
    let swf_bytes = std::fs::read(
        dir.join("projects")
            .join("framework")
            .join("assets")
            .join("Assets.swf"),
    )
    .expect("assets swf");
    let mut units = vec![
        flex_linker::LinkUnit::new("Test", &["Test"], flex_linker::minimal_abc_bytes(), true),
        styles_unit_with_embeds(40),
    ];
    let resolved = fixture_resolved_source(&dir);
    for symbol in [
        "mx.skins.cursor.DragMove",
        "mx.skins.cursor.DragCopy",
        "mx.skins.cursor.DragLink",
        "mx.skins.cursor.DragReject",
        "mx.skins.cursor.BusyCursor",
    ] {
        let class_name = flex_linker::cursor_embed_class_name(symbol, &resolved);
        let mut unit = flex_linker::LinkUnit::new(
            &format!("{class_name}.as"),
            &[class_name.as_str()],
            flex_linker::minimal_abc_bytes(),
            false,
        );
        unit.embeds = vec![flex_linker::EmbedAsset::new(
            &class_name,
            flex_linker::AssetKind::SwfSymbol {
                symbol: symbol.to_string(),
                scale9: None,
            },
            swf_bytes.clone(),
        )];
        units.push(unit);
        if symbol == "mx.skins.cursor.DragMove" {
            // A non-cursor unit embed interleaved after the first
            // cursor copy (`__brokenImage` shape): the wanted copies
            // splice in at the first removed copy's slot.
            let mut other = flex_linker::LinkUnit::new(
                "Other.as",
                &["com.example.Other"],
                flex_linker::minimal_abc_bytes(),
                false,
            );
            other.embeds = vec![flex_linker::EmbedAsset::new(
                "com.example.Other",
                flex_linker::AssetKind::Binary,
                b"other".to_vec(),
            )];
            units.push(other);
        }
    }
    let preloaded =
        flex_linker::FlexBootstrap::preloaded("Test", "_Test_mx_managers_SystemManager");
    let owned_defs: Vec<String> = (0..40).map(|i| format!("dep{i}")).collect();
    let borrowed_defs: Vec<&str> = owned_defs.iter().map(String::as_str).collect();
    let framework = vec![framework_with(&dir, "cursor.swc", &borrowed_defs)];
    let bytes = link_movie(link_inputs_with(
        &units,
        &preloaded,
        &framework,
        &reachable_of(&units),
    ))
    .expect("link");
    // Wanted copies splice in at the first removed copy's slot
    // (bucket order at 40 embed classes), the interleaved unit
    // embed trails them in the exported partition.
    let mut expected = walk_order(&CURSOR_SYMBOLS, &resolved, 40);
    expected.push("com.example.Other".to_string());
    assert_eq!(export_assets(&bytes), expected);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn cursor_map_capacity_follows_styles_reference_set() {
    // The Java asset map is sized by the `_Styles` source's generated
    // embed declarations, which the port approximates with the unit's
    // reference set. A small recorded-embed count alone undersizes the
    // table and changes the bucket walk; the reference set restores it.
    let dir = cursor_flexlib();
    let preloaded =
        flex_linker::FlexBootstrap::preloaded("Test", "_Test_mx_managers_SystemManager");
    let drag = linked_set(&["mx.managers:DragManager"]);
    let mut all_defs: Vec<String> = drag.iter().cloned().collect();
    all_defs.extend((0..40).map(|i| format!("dep{i}")));
    let drag_defs: Vec<&str> = all_defs.iter().map(String::as_str).collect();
    let framework = vec![framework_with(&dir, "cursor.swc", &drag_defs)];

    let mut styles = styles_unit_with_embeds(5);
    styles.references = (0..40).map(|i| format!("dep{i}")).collect();
    let units = vec![
        flex_linker::LinkUnit::new("Test", &["Test"], flex_linker::minimal_abc_bytes(), true),
        styles,
    ];
    let bytes = link_movie(link_inputs_with(
        &units,
        &preloaded,
        &framework,
        &reachable_of(&units),
    ))
    .expect("link");
    assert_eq!(
        export_assets(&bytes),
        walk_order(&CURSOR_SYMBOLS, &fixture_resolved_source(&dir), 40)
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn named_swf_symbol_exports_without_a_name_carveout() {
    // Java exports every `Assets.swf` symbol embed whose DefineTag carries a
    // name (`SimpleMovie.java:267-283`; TagDecoder.java:491-492 sets the
    // name from ExportAssets). Whether the class is staged is decided by the
    // compiled link closure (`StyleDef.vm:45-47`, `EmbedUtil.java:119-127`),
    // never by the symbol's literal name. A plain named symbol must follow
    // the same rule as a cursor.
    let dir = asset_flexlib(&[]);
    let assets_dir = dir.join("projects").join("framework").join("assets");
    std::fs::create_dir_all(&assets_dir).expect("create assets dir");
    let symbols: [(&str, u16); 2] = [("mx.skins.cursor.BusyCursor", 1), ("__brokenImage", 2)];
    let mut tags = Vec::new();
    let mut exports = Vec::new();
    for (symbol, id) in symbols {
        let mut shape = id.to_le_bytes().to_vec();
        shape.extend_from_slice(&[0x00, 0x00, 0x00, 0x00, 0x00]);
        tags.push(swf_tag(2, &shape));
        exports.push((id, symbol));
    }
    let count = u16::try_from(exports.len()).expect("tiny fixture");
    let mut export_body = count.to_le_bytes().to_vec();
    for (id, symbol) in exports {
        export_body.extend_from_slice(&id.to_le_bytes());
        export_body.extend_from_slice(symbol.as_bytes());
        export_body.push(0);
    }
    tags.push(swf_tag(56, &export_body));
    std::fs::write(assets_dir.join("Assets.swf"), tiny_swf(&tags)).expect("write Assets.swf");
    write_asset_swc(&dir, "cursor.swc", &[]);

    let resolved = fixture_resolved_source(&dir);
    let class_names: Vec<String> = symbols
        .iter()
        .map(|(symbol, _)| flex_linker::cursor_embed_class_name(symbol, &resolved))
        .collect();
    let class_refs: Vec<&str> = class_names.iter().map(String::as_str).collect();
    let mut styles = flex_linker::LinkUnit::new(
        "_Test_Styles.as",
        &class_refs,
        flex_linker::minimal_abc_bytes(),
        false,
    );
    styles.definitions = class_names.clone();
    let units = vec![
        flex_linker::LinkUnit::new("Test", &["Test"], flex_linker::minimal_abc_bytes(), true),
        styles,
    ];
    let preloaded =
        flex_linker::FlexBootstrap::preloaded("Test", "_Test_mx_managers_SystemManager");
    let framework = vec![framework_with(&dir, "cursor.swc", &[])];
    let bytes = link_movie(link_inputs_with(
        &units,
        &preloaded,
        &framework,
        &reachable_of(&units),
    ))
    .expect("link");
    let exported = export_assets(&bytes);
    assert!(
        exported.contains(&"mx.skins.cursor.BusyCursor".to_string()),
        "named cursor still exports: {exported:?}"
    );
    assert!(
        exported.contains(&"__brokenImage".to_string()),
        "any named SWF symbol in the closure exports: {exported:?}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn preloaded_without_styles_exports_no_cursors() {
    // AS `ModuleBase` resource-module shape: preloaded factory frame
    // but no generated `_Styles` unit — no cursor assets bind.
    let dir = cursor_flexlib();
    let preloaded = flex_linker::FlexBootstrap::preloaded("Test", "Test_mx_core_FlexModuleFactory");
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
    assert!(export_assets(&bytes).is_empty());
    std::fs::remove_dir_all(&dir).ok();
}

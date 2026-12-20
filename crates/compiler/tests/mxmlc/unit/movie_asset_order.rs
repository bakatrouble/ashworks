//! Staged-asset define/export order follows the recorded-order
//! `DependencyWalker` visit order (`FlexMovie.java:219-229`,
//! `SimpleMovie.java:258-284`, `Frame.java:115-123`): derived
//! `Assets.swf` symbols (CSS cursor embeds owned by their generated
//! embed-class units, the mxml `__brokenImage` carrier owned by its
//! framework script) and shader `DefineBinaryData` assets (owned by
//! their `*_ShaderClass` scripts) export in owning-unit visit order,
//! interleaved — not grouped by staging source. The walker order
//! itself is pinned with golden values in `flex-linker`'s
//! `emission_order` tests; here the expected export order is the
//! walker's owner-filtered visit sequence for this fixture.

use super::movie_assets::{
    asset_flexlib, export_assets, framework_with, link_inputs_with, reachable_of, swf_tag, tiny_swf,
};
use flex_compiler::mxmlc::movie::link::link_movie;

const CURSOR_SYMBOLS: [&str; 5] = [
    "mx.skins.cursor.BusyCursor",
    "mx.skins.cursor.DragLink",
    "mx.skins.cursor.DragReject",
    "mx.skins.cursor.DragMove",
    "mx.skins.cursor.DragCopy",
];
const LUMINOSITY: &str = "mx.graphics.shaderClasses.LuminosityShader_ShaderClass";
const MASK: &str = "mx.graphics.shaderClasses.LuminosityMaskShader_ShaderClass";
const CARRIER: &str = "spark.skins.spark:ImageSkin__embed_mxml_Assets_swf___brokenImage_123456";

/// Flexlib whose loose `Assets.swf` carries the five cursor shapes
/// plus a `__brokenImage` shape (ids 1..=5 cursors, 6 broken image).
fn flexlib_with_assets() -> std::path::PathBuf {
    let dir = asset_flexlib(&[(1, LUMINOSITY, b"lum"), (2, MASK, b"mask")]);
    let assets_dir = dir.join("projects").join("framework").join("assets");
    std::fs::create_dir_all(&assets_dir).expect("create assets dir");
    let mut tags = Vec::new();
    let mut exports: Vec<(u16, &str)> = Vec::new();
    for (index, symbol) in CURSOR_SYMBOLS.iter().enumerate() {
        let id = u16::try_from(index + 1).expect("tiny fixture id");
        let mut shape = id.to_le_bytes().to_vec();
        shape.extend_from_slice(&[0x00, 0x00, 0x00, 0x00, 0x00]);
        tags.push(swf_tag(2, &shape));
        exports.push((id, symbol));
    }
    let mut broken = 6u16.to_le_bytes().to_vec();
    broken.extend_from_slice(&[0x00, 0x00, 0x00, 0x00, 0x00]);
    tags.push(swf_tag(2, &broken));
    exports.push((6, "__brokenImage"));
    let count = u16::try_from(exports.len()).expect("tiny fixture");
    let mut export_body = count.to_le_bytes().to_vec();
    for (id, symbol) in &exports {
        export_body.extend_from_slice(&id.to_le_bytes());
        export_body.extend_from_slice(symbol.as_bytes());
        export_body.push(0);
    }
    tags.push(swf_tag(56, &export_body));
    std::fs::write(assets_dir.join("Assets.swf"), tiny_swf(&tags)).expect("write Assets.swf");
    dir
}

#[test]
fn staged_assets_export_in_recorded_walker_order() {
    let dir = flexlib_with_assets();
    // The production staging resolves the loose Assets.swf (the
    // fixture SWC carries no Assets.swf entry), so the generated
    // embed class names hash this path (see `movie_cursors`).
    let resolved = dir
        .join("projects/framework/assets/Assets.swf")
        .to_string_lossy()
        .replace('\\', "/");
    let embed_classes: Vec<String> = CURSOR_SYMBOLS
        .iter()
        .map(|symbol| flex_linker::cursor_embed_class_name(symbol, &resolved))
        .collect();

    let mut root = flex_linker::LinkUnit::new(
        "Test.mxml",
        &["Test"],
        flex_linker::minimal_abc_bytes(),
        true,
    );
    root.extra_classes = vec!["_Test_Styles".to_string()];
    root.references = vec![flex_ids::QName::parse_any("_Test_Styles")];
    let mut styles = flex_linker::LinkUnit::new(
        "_Test_Styles.as",
        &["_Test_Styles"],
        flex_linker::minimal_abc_bytes(),
        false,
    );
    // 46 fillers + 5 embed classes + 2 shader classes + the carrier:
    // 54 dependency names, mirroring the `_HelloWorld_Styles` shape.
    styles.references = (0..46)
        .map(|i| flex_ids::QName::parse_any(&format!("dep{i}")))
        .collect();
    styles.references.extend(
        embed_classes
            .iter()
            .map(|class| flex_ids::QName::parse_any(class)),
    );
    styles.references.push(flex_ids::QName::parse_any(
        "mx.graphics.shaderClasses:LuminosityShader_ShaderClass",
    ));
    styles.references.push(flex_ids::QName::parse_any(
        "mx.graphics.shaderClasses:LuminosityMaskShader_ShaderClass",
    ));
    styles.references.push(flex_ids::QName::parse_any(CARRIER));
    let mut units = vec![root, styles];
    for class in &embed_classes {
        let mut unit = flex_linker::LinkUnit::new(
            &format!("{class}.as"),
            &[class.as_str()],
            flex_linker::minimal_abc_bytes(),
            false,
        );
        unit.inherits = vec![flex_ids::QName::parse_any("mx.core.SpriteAsset")];
        units.push(unit);
    }
    let mut sprite_owned: Vec<String> = vec!["mx.core:SpriteAsset".to_string()];
    sprite_owned.extend((0..46).map(|i| format!("dep{i}")));
    let sprite_defs: Vec<&str> = sprite_owned.iter().map(String::as_str).collect();
    let framework = vec![
        framework_with(&dir, "assets.swc", &sprite_defs),
        framework_with(
            &dir,
            "assets.swc",
            &["mx.graphics.shaderClasses:LuminosityShader_ShaderClass"],
        ),
        framework_with(
            &dir,
            "assets.swc",
            &["mx.graphics.shaderClasses:LuminosityMaskShader_ShaderClass"],
        ),
        framework_with(&dir, "assets.swc", &[CARRIER]),
    ];
    let preloaded =
        flex_linker::FlexBootstrap::preloaded("Test", "_Test_mx_managers_SystemManager");
    let bytes = link_movie(link_inputs_with(
        &units,
        &preloaded,
        &framework,
        &reachable_of(&units),
    ))
    .expect("link");

    // Expected: owning-unit visit order in the recorded-order walk
    // (loader seed resolves nowhere; app seeds are the root def plus
    // its extra classes, mirroring `frame_seeds`).
    let loader_seeds = vec!["_Test_mx_managers_SystemManager".to_string()];
    let app_seeds = vec!["Test".to_string(), "_Test_Styles".to_string()];
    let (loader_order, app_order) =
        flex_linker::emission_order(&units, &framework, &loader_seeds, &app_seeds);
    assert!(loader_order.is_empty(), "loader seed resolves nowhere");
    let mut expected: Vec<String> = Vec::new();
    for node in &app_order {
        match node {
            flex_linker::EmitNode::Unit(index) if *index >= 2 => {
                let symbol = CURSOR_SYMBOLS[index - 2];
                expected.push(symbol.to_string());
            }
            flex_linker::EmitNode::Framework(1) => expected.push(LUMINOSITY.to_string()),
            flex_linker::EmitNode::Framework(2) => expected.push(MASK.to_string()),
            flex_linker::EmitNode::Framework(3) => expected.push("__brokenImage".to_string()),
            _ => {}
        }
    }
    assert_eq!(expected.len(), 8, "walker reaches every asset owner");
    assert_eq!(export_assets(&bytes), expected);
    std::fs::remove_dir_all(&dir).ok();
}

//! Framework mxml-embed staging: an `Assets.swf` symbol whose
//! `<Owner>__embed_mxml_Assets_swf__…` embed class is a linked
//! framework script stages under that class name (the
//! `spark-hello-world` `__brokenImage` shape:
//! `spark.skins.spark.ImageSkin__embed_mxml_Assets_swf___brokenImage_…`
//! in `spark.swc`, driven by the `_HelloWorld_Styles` → `ImageSkin`
//! closure; `SimpleMovie.java:267-283`, `EmbedUtil.java:119-127`).

use super::movie_assets::{
    asset_flexlib, export_assets, framework_with, link_inputs_with, reachable_of, swf_tag,
    tiny_swf, write_asset_swc,
};
use flex_compiler::mxmlc::movie::link::link_movie;

fn symbol_class_names(bytes: &[u8]) -> Vec<String> {
    let buf = swf::decompress_swf(bytes).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    let mut out = Vec::new();
    for tag in &movie.tags {
        if let swf::Tag::SymbolClass(links) = tag {
            for link in links {
                out.push(link.class_name.to_string_lossy(swf::UTF_8));
            }
        }
    }
    out
}

#[test]
fn framework_mxml_embed_class_stages_its_assets_swf_symbol() {
    let dir = asset_flexlib(&[]);
    let assets_dir = dir.join("projects").join("framework").join("assets");
    std::fs::create_dir_all(&assets_dir).expect("create assets dir");
    // Fixture `Assets.swf` carrying only the `__brokenImage` shape.
    let mut shape = 2u16.to_le_bytes().to_vec();
    shape.extend_from_slice(&[0x00, 0x00, 0x00, 0x00, 0x00]);
    let mut export_body = 1u16.to_le_bytes().to_vec();
    export_body.extend_from_slice(&2u16.to_le_bytes());
    export_body.extend_from_slice(b"__brokenImage");
    export_body.push(0);
    let tags = vec![swf_tag(2, &shape), swf_tag(56, &export_body)];
    std::fs::write(assets_dir.join("Assets.swf"), tiny_swf(&tags)).expect("write Assets.swf");
    write_asset_swc(&dir, "cursor.swc", &[]);

    let embed_def = "spark.skins.spark:ImageSkin__embed_mxml_Assets_swf___brokenImage_616927703";
    let framework = vec![framework_with(&dir, "cursor.swc", &[embed_def])];
    let units = vec![
        flex_linker::LinkUnit::new("Test", &["Test"], flex_linker::minimal_abc_bytes(), true),
        flex_linker::LinkUnit::new(
            "_Test_Styles.as",
            &["_Test_Styles"],
            flex_linker::minimal_abc_bytes(),
            false,
        ),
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
    assert_eq!(export_assets(&bytes), vec!["__brokenImage".to_string()]);
    assert!(
        symbol_class_names(&bytes).contains(
            &"spark.skins.spark.ImageSkin__embed_mxml_Assets_swf___brokenImage_616927703"
                .to_string()
        ),
        "binds under the framework embed class: {:?}",
        symbol_class_names(&bytes)
    );
    std::fs::remove_dir_all(&dir).ok();
}

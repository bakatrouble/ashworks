//! Blessed asset-block parity tests.
use crate::link_common::{
    SHADER_PBJ_DIR, WIPE_PBJ_DIR, assert_exports_match_blessed, assert_movie_matches_blessed,
    blessed_swf, fixture_bytes, framework_shader_assets, harness_config, pbj_asset,
    swf_symbol_asset, tag_sizes,
};
use flex_linker::link::{FlexBootstrap, link_flex_movie};
use flex_media::class_embed_css_name;
use std::collections::HashSet;

fn assets_swf() -> Option<Vec<u8>> {
    if let Some(bytes) = fixture_bytes("frameworks/projects/framework/assets/Assets.swf") {
        Some(bytes)
    } else {
        eprintln!("skip: Assets.swf absent");
        None
    }
}

/// Resolved `Assets.swf` source behind the blessed cursor class
/// names: the `VirtualZipFile` name `<framework.swc>$Assets.swf`
/// (`VirtualZipFile.java:187-188`) at the fixture flexlib that
/// carries `framework.swc` (same roots as [`fixture_bytes`], bin
/// root first). At the bless flexlib its Java hash is `298482229`,
/// so the derived names match the blessed `SymbolClass` entries
/// byte-exact (`AtEmbed.java:210-213,484-488`).
fn blessed_assets_resolved_source() -> String {
    let roots = [
        "/home/user/Applications/apache-flex-sdk-4.16.1-bin".to_string(),
        format!(
            "{}/../../apache-flex-sdk-4.16.1-src",
            env!("CARGO_MANIFEST_DIR")
        ),
    ];
    let root = roots
        .iter()
        .find(|root| {
            std::path::Path::new(&format!("{root}/frameworks/libs/framework.swc")).exists()
        })
        .unwrap_or(&roots[0]);
    format!("{root}/frameworks/libs/framework.swc$Assets.swf").replace('\\', "/")
}

fn shader_assets(with_mask: bool) -> Option<Vec<flex_linker::link::EmbedAsset>> {
    let mut assets = framework_shader_assets()?;
    if with_mask {
        assets.push(
            pbj_asset(
                "mx.graphics.shaderClasses.LuminosityMaskShader_ShaderClass",
                &format!("{SHADER_PBJ_DIR}/LuminosityMaskFilter.pbj"),
            )
            .expect("mask pbj"),
        );
    }
    Some(assets)
}

fn link_assets(assets: &[flex_linker::link::EmbedAsset], bootstrap: &FlexBootstrap, case: &str) {
    let bytes = link_flex_movie(
        &[],
        &harness_config(),
        None,
        &HashSet::new(),
        None,
        assets,
        bootstrap,
    )
    .unwrap_or_else(|e| panic!("link {case} assets: {e:?}"));
    assert_movie_matches_blessed(case, &bytes);
    assert_exports_match_blessed(case, &bytes);
}

#[test]
fn blessed_spark_button_parity() {
    let Some(assets) = shader_assets(true) else {
        eprintln!("skip: shader PBJs absent");
        return;
    };
    link_assets(
        &assets,
        &FlexBootstrap::single_frame("ButtonTests"),
        "spark-button",
    );
}

#[test]
fn blessed_halo_button_parity() {
    let Some(assets) = shader_assets(false) else {
        eprintln!("skip: shader PBJs absent");
        return;
    };
    link_assets(
        &assets,
        &FlexBootstrap::single_frame("ButtonTests"),
        "halo-button",
    );
}

#[test]
fn blessed_spark_cobalt_css_parity() {
    let Some(assets_swf) = assets_swf() else {
        return;
    };
    let Some(shader_assets) = shader_assets(false) else {
        eprintln!("skip: shader PBJs absent");
        return;
    };
    let resolved = blessed_assets_resolved_source();
    let mut assets = vec![swf_symbol_asset(
        &class_embed_css_name("Assets.swf", "mx.skins.cursor.BusyCursor", &resolved),
        "mx.skins.cursor.BusyCursor",
        &assets_swf,
    )];
    assets.extend(shader_assets);
    link_assets(
        &assets,
        &FlexBootstrap::preloaded("spark_cobalt", "spark_cobalt_mx_core_FlexModuleFactory"),
        "spark-cobalt-css",
    );
}

#[test]
fn blessed_ant_test_app_parity() {
    let Some(assets_swf) = assets_swf() else {
        return;
    };
    let Some(shader_assets) = shader_assets(true) else {
        eprintln!("skip: shader PBJs absent");
        return;
    };
    let resolved = blessed_assets_resolved_source();
    let mut assets = vec![swf_symbol_asset(
        &class_embed_css_name("Assets.swf", "mx.skins.cursor.BusyCursor", &resolved),
        "mx.skins.cursor.BusyCursor",
        &assets_swf,
    )];
    assets.extend(shader_assets);
    link_assets(
        &assets,
        &FlexBootstrap::preloaded("Test", "_Test_mx_managers_SystemManager"),
        "ant-test-app",
    );
}

#[test]
fn blessed_spark_hello_world_parity() {
    let Some(assets_swf) = assets_swf() else {
        return;
    };
    // NOTE: assets are staged in declaration order (8 framework
    // PBJs, 5 wipe PBJs, brokenImage bits, LuminosityMask PBJ
    // last); blessed comparisons are definition-order-insensitive
    // (see link_common).
    let Some(shader_assets) = shader_assets(false) else {
        eprintln!("skip: shader PBJs absent");
        return;
    };
    let resolved = blessed_assets_resolved_source();
    let mut assets = Vec::new();
    for symbol in [
        "mx.skins.cursor.DragLink",
        "mx.skins.cursor.DragReject",
        "mx.skins.cursor.DragMove",
        "mx.skins.cursor.BusyCursor",
        "mx.skins.cursor.DragCopy",
    ] {
        assets.push(swf_symbol_asset(
            &class_embed_css_name("Assets.swf", symbol, &resolved),
            symbol,
            &assets_swf,
        ));
    }
    assets.extend(shader_assets);
    for (class, file) in [
        ("spark.effects.Wipe_WipeLeftShaderClass", "WipeLeft.pbj"),
        ("spark.effects.Wipe_WipeDownShaderClass", "WipeDown.pbj"),
        ("spark.effects.Wipe_WipeUpShaderClass", "WipeUp.pbj"),
        ("spark.effects.Wipe_WipeRightShaderClass", "WipeRight.pbj"),
        (
            "spark.effects.CrossFade_CrossFadeShaderClass",
            "CrossFade.pbj",
        ),
    ] {
        assets.push(pbj_asset(class, &format!("{WIPE_PBJ_DIR}/{file}")).expect("wipe pbj"));
    }
    assets.push(swf_symbol_asset(
        "spark.skins.spark.ImageSkin__embed_mxml_Assets_swf___brokenImage_616927703",
        "__brokenImage",
        &assets_swf,
    ));
    assets.push(
        pbj_asset(
            "mx.graphics.shaderClasses.LuminosityMaskShader_ShaderClass",
            &format!("{SHADER_PBJ_DIR}/LuminosityMaskFilter.pbj"),
        )
        .expect("mask pbj"),
    );
    link_assets(
        &assets,
        &FlexBootstrap::preloaded("HelloWorld", "_HelloWorld_mx_managers_SystemManager"),
        "spark-hello-world",
    );
}

#[test]
fn blessed_theme_css_matches_cobalt_frame2() {
    // Same asset block as cobalt (frame-2 define / export / symbol
    // subsequences must match blessed cobalt's).
    for case in [
        "spark-desert-css",
        "spark-graphite-css",
        "spark-sage-css",
        "spark-sky-css",
        "basictests-css",
    ] {
        let blessed = blessed_swf(case).expect("blessed css swf");
        let cobalt = blessed_swf("spark-cobalt-css").expect("blessed cobalt swf");
        // Frame-1 loader shells differ per theme (labels/roots); find
        // frame 2 by the second FrameLabel.
        let frame2 = |bytes: &[u8]| {
            let tags = tag_sizes(bytes);
            let labels: Vec<usize> = tags
                .iter()
                .enumerate()
                .filter(|(_, (n, _))| n == "FrameLabel")
                .map(|(i, _)| i)
                .collect();
            assert_eq!(labels.len(), 2, "{case}: expected 2 frames");
            tags[labels[1]..].to_vec()
        };
        let ours = frame2(&blessed);
        let reference = frame2(&cobalt);
        // Labels differ by theme name (same length except graphite);
        // the asset define/export/symbol tail must be identical
        // (DoAbc2 payload sizes excluded: stub vs merged ABC).
        let tail = |tags: Vec<(String, usize)>| {
            tags.into_iter()
                .skip_while(|(n, _)| n != "DefineShape")
                .map(|(n, s)| if n == "DoAbc2" { (n, 0usize) } else { (n, s) })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            tail(ours),
            tail(reference),
            "{case}: frame-2 asset block differs from cobalt's"
        );
    }
}

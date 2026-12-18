//! Slice 24: `emit_asset_tags_with_jobs` at `jobs > 1`
//! precomputes font glyph conversion (`to_swf_font`)
//! concurrently and replays the serial emit loop, so tag
//! streams, bindings/exports/grids/licenses and font
//! names match serial byte-for-byte — including duplicate
//! full-face fonts with different aliases/classes (emit
//! still runs per occurrence; prepare dedup does not
//! merge occurrences) and distinct fonts. `jobs = 0/1`
//! is the exact serial path.

use std::path::PathBuf;

use flex_linker::{
    AssetKind, EmbedAsset, PreparedAsset, emit_asset_tags, emit_asset_tags_with_jobs,
    prepare_assets_with_jobs,
};

fn sdk_font(rel: &str) -> Vec<u8> {
    let path: PathBuf = {
        let mut path = crate::manifest_dir();
        path.push("..");
        path.push("..");
        path.push("apache-flex-sdk-4.16.1-src");
        path.push(rel);
        path
    };
    std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

const ROBOTO: &str =
    "frameworks/projects/mobiletheme/src/spark/skins/android4/assets/fonts/Roboto-Regular.ttf";
const OPENSANS: &str =
    "frameworks/projects/framework/asdoc/en_US/mx/effects/examples/assets/OpenSans-Regular.ttf";

fn font_full_asset(class: &str, alias: Option<&str>, bytes: Vec<u8>) -> EmbedAsset {
    EmbedAsset::new(
        class,
        AssetKind::Font {
            face_index: 0,
            unicode_range: None,
            full_charset: false,
            define_font3: true,
            define_font4_passthrough: false,
            alias: alias.map(str::to_string),
            declared_style: None,
        },
        bytes,
    )
}

fn run_emit(
    assets: &[EmbedAsset],
    prepared: &[PreparedAsset],
    font_names: &[String],
    jobs: usize,
) -> (Result<(), String>, String) {
    let (mut tags, mut bindings, mut exports, mut grids, mut licenses, mut extra, mut next_id) = (
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        1u16,
    );
    let result = if jobs == 0 {
        emit_asset_tags(
            prepared,
            assets,
            font_names,
            &mut tags,
            &mut bindings,
            &mut exports,
            &mut grids,
            &mut licenses,
            &mut extra,
            &mut next_id,
        )
    } else {
        emit_asset_tags_with_jobs(
            prepared,
            assets,
            font_names,
            &mut tags,
            &mut bindings,
            &mut exports,
            &mut grids,
            &mut licenses,
            &mut extra,
            &mut next_id,
            jobs,
        )
    };
    let err = result.map_err(|e| e.to_string()).err();
    let state = format!(
        "tags={tags:?} bindings={bindings:?} exports={exports:?} grids={grids:?} \
         licenses={licenses:?} extra={extra:?} next_id={next_id}"
    );
    (err.map_or_else(|| Ok(()), Err), state)
}

fn rich_script() -> (Vec<EmbedAsset>, Vec<PreparedAsset>, Vec<String>) {
    let roboto = sdk_font(ROBOTO);
    let opensans = sdk_font(OPENSANS);
    let assets = vec![
        // Three full-face occurrences of one face (prepare dedups
        // the transcode; emit still stamps three tags).
        font_full_asset("A_font", None, roboto.clone()),
        font_full_asset("B_font", Some("AliasB"), roboto.clone()),
        font_full_asset("C_font", None, roboto),
        // A distinct face.
        font_full_asset("D_font", None, opensans),
        // A non-font asset interleaved (id allocation order).
        EmbedAsset::new(
            "A_img",
            AssetKind::Png {
                compress: false,
                quality: None,
                scale9: None,
                smoothing: false,
            },
            PIXEL_PNG.to_vec(),
        ),
    ];
    let (prepared, names) = prepare_assets_with_jobs(&assets, 32).expect("prepare");
    (assets, prepared, names)
}

const PIXEL_PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0,
    0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240, 31, 0,
    5, 0, 1, 255, 137, 153, 61, 29, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

#[test]
fn emit_parallel_matches_serial_font_full() {
    let (assets, prepared, names) = rich_script();
    assert_eq!(
        names,
        [
            "A_font".to_string(),
            "AliasB".to_string(),
            "C_font".to_string(),
            "D_font".to_string()
        ],
        "font names in occurrence order"
    );
    let (serial_err, serial_state) = run_emit(&assets, &prepared, &names, 0);
    assert!(serial_err.is_ok(), "serial emit: {serial_err:?}");
    for jobs in [8usize, 1] {
        let (err, state) = run_emit(&assets, &prepared, &names, jobs);
        assert_eq!(err, serial_err, "error differs at jobs={jobs}");
        assert_eq!(state, serial_state, "emitted state differs at jobs={jobs}");
    }
}

#[test]
fn emit_parallel_first_error_matches_serial() {
    // Fonts around a SwfSymbol whose extract fails at emit:
    // manual prepared list (prepare would reject the symbol
    // up front, so this shapes the emit error directly).
    let header = flex_swf::roundtrip::test_header(swf::Compression::None);
    let swf_bytes =
        flex_swf::roundtrip::encode(&header, &[swf::Tag::ShowFrame]).expect("encode swf");
    let roboto = sdk_font(ROBOTO);
    let font_assets = vec![
        font_full_asset("A_font", None, roboto.clone()),
        font_full_asset("B_font", Some("AliasB"), roboto),
    ];
    let (font_prep, names) = prepare_assets_with_jobs(&font_assets, 32).expect("prepare fonts");
    let mut font_prep = font_prep.into_iter();
    let first = font_prep.next().expect("first font");
    let second = font_prep.next().expect("second font");
    let assets = vec![
        font_assets[0].clone(),
        EmbedAsset::new(
            "BadSym",
            AssetKind::SwfSymbol {
                symbol: "Missing".to_string(),
                scale9: None,
            },
            swf_bytes.clone(),
        ),
        font_assets[1].clone(),
    ];
    let prepared = vec![
        first,
        PreparedAsset::SwfSymbol {
            source: flex_media::SymbolSource::load(&swf_bytes).expect("load swf"),
            symbol: "Missing".to_string(),
            scale9: None,
        },
        second,
    ];
    let (serial_err, serial_state) = run_emit(&assets, &prepared, &names, 0);
    let serial_err = serial_err.expect_err("serial emit must fail");
    assert!(serial_err.contains("BadSym"), "serial error: {serial_err}");
    for jobs in [8usize, 1] {
        let (err, state) = run_emit(&assets, &prepared, &names, jobs);
        assert_eq!(
            err.expect_err("emit must fail"),
            serial_err,
            "error differs at jobs={jobs}"
        );
        assert_eq!(state, serial_state, "partial state differs at jobs={jobs}");
    }
}

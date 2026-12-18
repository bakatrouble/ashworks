//! Slice 23: `prepare_assets_with_jobs` at `jobs > 1`
//! transcodes each distinct (kind inputs + bytes) asset once
//! and fans representatives out concurrently; prepared
//! payloads, font names, emitted tags and the first error
//! in asset order must match the serial `prepare_assets`
//! byte-for-byte (via emitted-tag debug projection), for
//! duplicate and distinct assets alike. `jobs = 0` is the
//! serial path.

use std::path::PathBuf;

use flex_linker::{
    AssetKind, EmbedAsset, emit_asset_tags, prepare_assets, prepare_assets_with_jobs,
};

pub(super) const PIXEL_PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0,
    0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240, 31, 0,
    5, 0, 1, 255, 137, 153, 61, 29, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

const VIEW: &str = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" \
viewWidth=\"100\" viewHeight=\"100\"><Rect x=\"10\" y=\"10\" width=\"50\" \
height=\"50\"><fill><SolidColor color=\"#FF0000\" alpha=\"0.8\"/></fill></Rect></Graphic>";

pub(super) const SVG_RECT: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"50\" \
height=\"50\"><rect x=\"5\" y=\"5\" width=\"20\" height=\"20\" fill=\"#00FF00\"/></svg>";

const SVG_CIRCLE: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"50\" \
height=\"50\"><circle cx=\"25\" cy=\"25\" r=\"10\" fill=\"#0000FF\"/></svg>";

pub(super) fn sdk_font() -> Vec<u8> {
    let path: PathBuf = {
        let mut path = crate::manifest_dir();
        path.push("..");
        path.push("..");
        path.push("apache-flex-sdk-4.16.1-src");
        path.push("frameworks/projects/mobiletheme/src/spark/skins/android4/assets/fonts/Roboto-Regular.ttf");
        path
    };
    std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

pub(super) fn jpeg_bytes() -> Vec<u8> {
    flex_media::transcode_jpeg3(PIXEL_PNG, 80)
        .expect("jpeg fixture")
        .jpeg_data
}

fn mp3_bytes() -> Vec<u8> {
    let mut bytes = Vec::new();
    for _ in 0..3 {
        let mut frame = vec![0u8; 417];
        frame[0] = 0xFF;
        frame[1] = 0xFB;
        frame[2] = 0x90;
        bytes.extend_from_slice(&frame);
    }
    bytes
}

pub(super) fn font_asset(class: &str, alias: Option<&str>, bytes: Vec<u8>) -> EmbedAsset {
    EmbedAsset::new(
        class,
        AssetKind::Font {
            face_index: 0,
            unicode_range: Some("U+0020-U+007E".to_string()),
            full_charset: false,
            define_font3: true,
            define_font4_passthrough: false,
            alias: alias.map(str::to_string),
            declared_style: None,
        },
        bytes,
    )
}

fn rich_assets() -> Vec<EmbedAsset> {
    let jpg = jpeg_bytes();
    let font = sdk_font();
    let mp3 = mp3_bytes();
    vec![
        EmbedAsset::new(
            "A_img0",
            AssetKind::Png {
                compress: false,
                quality: None,
                scale9: None,
                smoothing: false,
            },
            PIXEL_PNG.to_vec(),
        ),
        // Duplicate bytes, different class: dedups, emits per occurrence.
        EmbedAsset::new(
            "B_img0",
            AssetKind::Png {
                compress: false,
                quality: None,
                scale9: None,
                smoothing: false,
            },
            PIXEL_PNG.to_vec(),
        ),
        EmbedAsset::new(
            "A_photo",
            AssetKind::Jpeg {
                scale9: None,
                smoothing: false,
            },
            jpg.clone(),
        ),
        // Duplicate bytes with emit-time-only kind differences
        // (smoothing/scale9 wrap at emission, not transcode).
        EmbedAsset::new(
            "B_photo",
            AssetKind::Jpeg {
                scale9: Some((1.0, 1.0, 2.0, 2.0)),
                smoothing: true,
            },
            jpg,
        ),
        font_asset("A_font", None, font.clone()),
        // Same face/range, different alias: one transcode, two names.
        font_asset("B_font", Some("CustomAlias"), font),
        EmbedAsset::new("A_vec", AssetKind::Svg, SVG_RECT.as_bytes().to_vec()),
        EmbedAsset::new("B_vec", AssetKind::Svg, SVG_RECT.as_bytes().to_vec()),
        EmbedAsset::new("A_vec2", AssetKind::Svg, SVG_CIRCLE.as_bytes().to_vec()),
        EmbedAsset::new(
            "A_view",
            AssetKind::Fxg {
                images: Vec::new(),
                text_wrappers: Vec::new(),
            },
            VIEW.as_bytes().to_vec(),
        ),
        EmbedAsset::new(
            "B_view",
            AssetKind::Fxg {
                images: Vec::new(),
                text_wrappers: Vec::new(),
            },
            VIEW.as_bytes().to_vec(),
        ),
        EmbedAsset::new("A_snd", AssetKind::Mp3, mp3.clone()),
        EmbedAsset::new("B_snd", AssetKind::Mp3, mp3),
        // Distinct kind inputs (compressed PNG): a second representative.
        EmbedAsset::new(
            "A_imgc",
            AssetKind::Png {
                compress: true,
                quality: Some(80),
                scale9: None,
                smoothing: false,
            },
            PIXEL_PNG.to_vec(),
        ),
    ]
}

pub(super) fn emitted_debug(
    assets: &[EmbedAsset],
    prepared: &[flex_linker::PreparedAsset],
    font_names: &[String],
) -> String {
    let (mut tags, mut bindings, mut exports, mut grids, mut licenses, mut extra, mut next_id) = (
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        1u16,
    );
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
    .expect("emit tags");
    format!(
        "tags={tags:?} bindings={bindings:?} exports={exports:?} grids={grids:?} \
         licenses={licenses:?} extra={extra:?} fonts={font_names:?}"
    )
}

pub(super) fn err_string(
    result: Result<(Vec<flex_linker::PreparedAsset>, Vec<String>), flex_linker::LinkError>,
) -> String {
    match result {
        Ok(_) => panic!("expected prepare error"),
        Err(e) => e.to_string(),
    }
}

#[test]
fn prepare_parallel_matches_serial_rich() {
    let assets = rich_assets();
    let (serial_prep, serial_names) = prepare_assets(&assets).expect("serial prepare");
    let serial_tags = emitted_debug(&assets, &serial_prep, &serial_names);
    assert_eq!(
        serial_names,
        ["A_font".to_string(), "CustomAlias".to_string()],
        "font names in asset order (alias, else class)"
    );
    for jobs in [8usize, 0, 1] {
        let (prep, names) = prepare_assets_with_jobs(&assets, jobs).expect("parallel prepare");
        assert_eq!(names, serial_names, "font names differ at jobs={jobs}");
        assert_eq!(
            emitted_debug(&assets, &prep, &names),
            serial_tags,
            "emitted tags differ at jobs={jobs}"
        );
    }
}

#[test]
fn prepare_parallel_first_error_matches_serial() {
    let assets = vec![
        EmbedAsset::new(
            "Good_img",
            AssetKind::Png {
                compress: false,
                quality: None,
                scale9: None,
                smoothing: false,
            },
            PIXEL_PNG.to_vec(),
        ),
        EmbedAsset::new(
            "BadJpeg",
            AssetKind::Jpeg {
                scale9: None,
                smoothing: false,
            },
            b"not-a-jpeg".to_vec(),
        ),
        font_asset("BadFont", None, b"not-a-font".to_vec()),
    ];
    let serial_err = err_string(prepare_assets(&assets));
    assert!(serial_err.contains("BadJpeg"), "serial error: {serial_err}");
    for jobs in [8usize, 0] {
        let parallel_err = err_string(prepare_assets_with_jobs(&assets, jobs));
        assert_eq!(parallel_err, serial_err, "error differs at jobs={jobs}");
    }
}

#[test]
fn prepare_parallel_duplicate_error_attributed_to_first_occurrence() {
    let bad_png = |class: &str| {
        EmbedAsset::new(
            class,
            AssetKind::Png {
                compress: false,
                quality: None,
                scale9: None,
                smoothing: false,
            },
            b"not-a-png".to_vec(),
        )
    };
    let assets = vec![bad_png("Bad1"), bad_png("Bad2")];
    let serial_err = err_string(prepare_assets(&assets));
    assert!(serial_err.contains("Bad1"), "serial error: {serial_err}");
    let parallel_err = err_string(prepare_assets_with_jobs(&assets, 8));
    assert_eq!(parallel_err, serial_err);
}

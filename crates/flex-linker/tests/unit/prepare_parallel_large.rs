//! Slice 27: at parallel-hash scale (≥16 assets, ≥1MiB
//! staged) and jobs=8 — duplicated/distinct-similar contents
//! and first-error order, with duplicate font occurrences
//! sharing one immutable glyph-set `Arc`.

use flex_linker::{AssetKind, EmbedAsset, prepare_assets_with_jobs};

use super::prepare_parallel::{PIXEL_PNG, SVG_RECT, err_string, font_asset, jpeg_bytes, sdk_font};

fn large_assets() -> Vec<EmbedAsset> {
    let font = sdk_font();
    let jpg = jpeg_bytes();
    let mut assets: Vec<EmbedAsset> = Vec::new();
    // 16 large binary assets: duplicate pairs plus one-byte
    // variants of a 64KiB base pattern.
    let base = vec![0xABu8; 64 * 1024];
    let mut variant = base.clone();
    variant[0] ^= 0xFF;
    let mut variant2 = base.clone();
    *variant2.last_mut().expect("non-empty") ^= 0xFF;
    for i in 0..16 {
        let bytes = match i % 4 {
            0 | 2 => base.clone(),
            1 => variant.clone(),
            _ => variant2.clone(),
        };
        assets.push(EmbedAsset::new(
            &format!("Bin{i}"),
            AssetKind::Binary,
            bytes,
        ));
    }
    // Font duplicates with different aliases share one prepared
    // transcode; a different unicode range is a distinct rep.
    assets.push(font_asset("F0", None, font.clone()));
    assets.push(font_asset("F1", Some("AliasOne"), font.clone()));
    assets.push(font_asset("F2", None, font.clone()));
    let narrow = |class: &str| {
        EmbedAsset::new(
            class,
            AssetKind::Font {
                face_index: 0,
                unicode_range: Some("U+0020-U+0040".to_string()),
                full_charset: false,
                define_font3: true,
                define_font4_passthrough: false,
                alias: None,
                declared_style: None,
            },
            font.clone(),
        )
    };
    assets.push(narrow("F3_narrow"));
    assets.push(narrow("F4_narrow"));
    // PNG duplicates (different classes) + a compressed variant.
    for class in ["P0", "P1"] {
        assets.push(EmbedAsset::new(
            class,
            AssetKind::Png {
                compress: false,
                quality: None,
                scale9: None,
                smoothing: false,
            },
            PIXEL_PNG.to_vec(),
        ));
    }
    assets.push(EmbedAsset::new(
        "P2_compressed",
        AssetKind::Png {
            compress: true,
            quality: Some(80),
            scale9: None,
            smoothing: false,
        },
        PIXEL_PNG.to_vec(),
    ));
    // JPEG duplicates with emit-time-only differences.
    assets.push(EmbedAsset::new(
        "J0",
        AssetKind::Jpeg {
            scale9: None,
            smoothing: false,
        },
        jpg.clone(),
    ));
    assets.push(EmbedAsset::new(
        "J1",
        AssetKind::Jpeg {
            scale9: Some((1.0, 1.0, 2.0, 2.0)),
            smoothing: true,
        },
        jpg,
    ));
    for class in ["S0", "S1"] {
        assets.push(EmbedAsset::new(
            class,
            AssetKind::Svg,
            SVG_RECT.as_bytes().to_vec(),
        ));
    }
    assets
}

/// Slice 27: above the parallel-hash thresholds (≥16 assets,
/// ≥1MiB staged) the dedup key+hash pass fans out on the pool
/// at jobs=8 — duplicates with different alias/emit args share
/// payloads, and distinct-but-similar contents (one-byte
/// differences, differing unicode ranges) must not merge.
/// (Serial-equality asserts cut by FLEX-261.)
#[test]
fn prepare_parallel_large_shares_font_payloads() {
    let assets = large_assets();
    assert!(assets.len() >= 16, "must cross the parallel-hash gate");

    let (prep, names) = prepare_assets_with_jobs(&assets, 8).expect("prepare");
    assert!(!names.is_empty(), "font names produced");
    assert_eq!(prep.len(), assets.len(), "every asset prepared");
    // Duplicate font occurrences share the one immutable
    // glyph set (slice 27 `Arc` payloads); the narrow-range
    // representatives hold their own.
    let sets: Vec<&std::sync::Arc<flex_media::FontGlyphSet>> = prep
        .iter()
        .filter_map(|p| match p {
            flex_linker::PreparedAsset::Font { set, .. } => Some(set),
            _ => None,
        })
        .collect();
    assert_eq!(sets.len(), 5, "five font occurrences expected");
    assert!(
        std::sync::Arc::ptr_eq(sets[0], sets[1]) && std::sync::Arc::ptr_eq(sets[0], sets[2]),
        "duplicate fonts must share the glyph-set Arc"
    );
    assert!(
        std::sync::Arc::ptr_eq(sets[3], sets[4]),
        "duplicate narrow fonts must share the glyph-set Arc"
    );
    assert!(
        !std::sync::Arc::ptr_eq(sets[0], sets[3]),
        "distinct unicode ranges must not share a representative"
    );
}

/// Slice 27: first-error identity at parallel-hash scale — the
/// error names the first failing occurrence in asset order,
/// never a later duplicate of the same bad bytes.
#[test]
fn prepare_parallel_large_first_error_is_first_bad() {
    let mut assets: Vec<EmbedAsset> = Vec::new();
    for i in 0..20 {
        assets.push(EmbedAsset::new(
            &format!("Bin{i}"),
            AssetKind::Binary,
            vec![0xCDu8; 64 * 1024],
        ));
    }
    let bad_jpeg = |class: &str| {
        EmbedAsset::new(
            class,
            AssetKind::Jpeg {
                scale9: None,
                smoothing: false,
            },
            b"not-a-jpeg".to_vec(),
        )
    };
    assets.push(bad_jpeg("BadFirst"));
    assets.push(EmbedAsset::new(
        "Good_img",
        AssetKind::Png {
            compress: false,
            quality: None,
            scale9: None,
            smoothing: false,
        },
        PIXEL_PNG.to_vec(),
    ));
    assets.push(bad_jpeg("BadSecond"));

    let parallel_err = err_string(prepare_assets_with_jobs(&assets, 8));
    assert!(
        parallel_err.contains("BadFirst"),
        "first error in asset order is BadFirst: {parallel_err}"
    );
}

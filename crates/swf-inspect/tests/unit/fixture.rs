//! Hand-built SWF fixtures: one byte-by-byte minimal SWF and one
//! writer-built rich SWF (via `swf` + `flex-swf::roundtrip::encode`)
//! carrying a hand-built ABC payload (via `abc::Writer`).

use std::borrow::Cow;
use std::path::PathBuf;

use abc::{ConstantPool, Multiname, Writer};
use flex_swf::roundtrip::{encode, test_header};
use swf::{
    Color, Compression, DefineBitsLossless, DoAbc2, DoAbc2Flag, ExportedAsset, FileAttributes,
    FillStyle, FrameLabel, Header, PlaceObject, PlaceObjectAction, ProductInfo, Rectangle, Shape,
    ShapeFlag, ShapeRecord, ShapeStyles, Sprite, SwfStr, SymbolClassLink, Tag, Twips,
};

/// Default body-0 bytecode for the rich ABC.
pub const BODY0_CODE: &[u8] = &[0x29, 0x00, 0x47];

/// Minimal SWF built byte-by-byte: header, a 1-bit RECT, 24fps,
/// 1 frame, then FileAttributes / SetBackgroundColor / ShowFrame /
/// End. Total length is patched in after assembly.
#[must_use]
pub fn manual_swf() -> Vec<u8> {
    let mut body: Vec<u8> = Vec::new();
    // RECT: nbits=2, values (0,1,0,1) twips, padded:
    // 00010 00 01 00 01 000 = 0x10 0x88
    body.extend_from_slice(&[0x10, 0x88]);
    body.extend_from_slice(&[0x00, 0x18]); // frame_rate 24.0 (Fixed8 LE)
    body.extend_from_slice(&[0x01, 0x00]); // num_frames 1
                                           // FileAttributes (69), len 4: HAS_METADATA|IS_ACTION_SCRIPT_3 = 0x18
    body.extend_from_slice(&[0x44, 0x11, 0x18, 0x00, 0x00, 0x00]);
    // SetBackgroundColor (9), len 3: white
    body.extend_from_slice(&[0x43, 0x02, 0xFF, 0xFF, 0xFF]);
    // ShowFrame (1), len 0
    body.extend_from_slice(&[0x40, 0x00]);
    // End (0), len 0
    body.extend_from_slice(&[0x00, 0x00]);
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"FWS");
    out.push(10);
    let total = u32::try_from(8 + body.len()).unwrap_or(u32::MAX);
    out.extend_from_slice(&total.to_le_bytes());
    out.extend_from_slice(&body);
    out
}

/// Knobs for the rich writer-built fixture (variant B differs only in
/// the volatile knobs unless a test says otherwise).
pub struct Variant {
    /// `ProductInfo.build_number` (volatile).
    pub build: u64,
    /// `ProductInfo.compilation_date` (volatile).
    pub date: u64,
    /// `DebugId` fill byte (volatile).
    pub debug_byte: u8,
    /// `Metadata` XML (its `<dc:date>` is volatile).
    pub metadata: String,
    /// ABC payload for the single `DoAbc2` tag.
    pub abc: Vec<u8>,
    /// `SymbolClass` character id.
    pub symbol_id: u16,
    /// Insert an extra `ShowFrame` before the implicit `End`.
    pub extra_tag: bool,
    /// Header `num_frames`.
    pub header_frames: u16,
    /// Container compression.
    pub compression: Compression,
}

impl Default for Variant {
    fn default() -> Self {
        Self {
            build: 20_171_115,
            date: 1_700_000_000_000,
            debug_byte: 0x11,
            metadata: "<xmp><dc:date>Dec 12, 2026</dc:date></xmp>".to_owned(),
            abc: rich_abc(BODY0_CODE),
            symbol_id: 1,
            extra_tag: false,
            header_frames: 1,
            compression: Compression::None,
        }
    }
}

/// Rich SWF: FileAttributes, Metadata, ProductInfo, DebugId,
/// FrameLabel (with a quote, for JSON escaping), SymbolClass,
/// ExportAssets, DefineShape, DefineSprite, DefineBitsLossless2,
/// PlaceObject2, DoAbc2, ShowFrame (+ writer-appended End).
#[must_use]
#[allow(
    clippy::unwrap_used,
    reason = "fixture builder: the constructed tag set always encodes"
)]
pub fn rich_swf(variant: &Variant) -> Vec<u8> {
    let lossless_data = vec![0x11, 0x22, 0x33, 0xFF, 0x44, 0x55, 0x66, 0xFF];
    let bounds = Rectangle {
        x_min: Twips::ZERO,
        x_max: Twips::from_pixels(100.0),
        y_min: Twips::ZERO,
        y_max: Twips::from_pixels(50.0),
    };
    let mut tags: Vec<Tag<'_>> = vec![
        Tag::FileAttributes(FileAttributes::IS_ACTION_SCRIPT_3 | FileAttributes::HAS_METADATA),
        Tag::Metadata(SwfStr::from_bytes(variant.metadata.as_bytes())),
        Tag::ProductInfo(ProductInfo {
            product_id: 3,
            edition: 6,
            major_version: 4,
            minor_version: 16,
            build_number: variant.build,
            compilation_date: variant.date,
        }),
        Tag::DebugId([variant.debug_byte; 16]),
        Tag::FrameLabel(FrameLabel {
            label: SwfStr::from_bytes(b"la\"bel"),
            is_anchor: false,
        }),
        Tag::SymbolClass(vec![SymbolClassLink {
            id: variant.symbol_id,
            class_name: SwfStr::from_bytes(b"Main"),
        }]),
        Tag::ExportAssets(vec![ExportedAsset {
            id: 5,
            name: SwfStr::from_bytes(b"Asset"),
        }]),
        Tag::DefineShape(Box::new(Shape {
            version: 3,
            id: 7,
            shape_bounds: bounds,
            edge_bounds: bounds,
            flags: ShapeFlag::empty(),
            styles: ShapeStyles {
                fill_styles: vec![FillStyle::Color(Color {
                    r: 255,
                    g: 0,
                    b: 0,
                    a: 255,
                })],
                line_styles: vec![],
            },
            shape: vec![ShapeRecord::StraightEdge {
                delta: swf::PointDelta {
                    dx: Twips::from_pixels(10.0),
                    dy: Twips::ZERO,
                },
            }],
        })),
        Tag::DefineSprite(Sprite {
            id: 9,
            num_frames: 2,
            tags: vec![Tag::ShowFrame],
        }),
        Tag::DefineBitsLossless(DefineBitsLossless {
            version: 2,
            id: 5,
            format: swf::BitmapFormat::Rgb32,
            width: 2,
            height: 1,
            data: Cow::Borrowed(&lossless_data),
        }),
        Tag::PlaceObject(Box::new(PlaceObject {
            version: 2,
            action: PlaceObjectAction::Place(7),
            depth: 1,
            matrix: None,
            color_transform: None,
            ratio: None,
            name: None,
            clip_depth: None,
            class_name: None,
            filters: None,
            background_color: None,
            blend_mode: None,
            clip_actions: None,
            has_image: false,
            is_bitmap_cached: None,
            is_visible: None,
            amf_data: None,
        })),
        Tag::DoAbc2(DoAbc2 {
            flags: DoAbc2Flag::empty(),
            name: SwfStr::from_bytes(b"frame1"),
            data: &variant.abc,
        }),
        Tag::ShowFrame,
    ];
    if variant.extra_tag {
        tags.push(Tag::ShowFrame);
    }
    let mut header: Header = test_header(variant.compression);
    header.num_frames = variant.header_frames;
    encode(&header, &tags).unwrap()
}

/// Hand-built ABC: minor 16 / major 46, a 3-string pool, 3 methods
/// (`Main`, `doInit`, `helper`), 1 script, 2 bodies (body 0 carries
/// one exception record; body 1 is a single `returnvoid`).
#[must_use]
pub fn rich_abc(body0_code: &[u8]) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_u16(16);
    w.write_u16(46);
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            Vec::new(),
            b"Main".to_vec(),
            b"doInit".to_vec(),
            b"helper".to_vec(),
        ],
        namespaces: vec![(0, 0), (0x16, 0)],
        ns_sets: vec![Vec::new()],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 1 },
        ],
    };
    pool.encode(&mut w);
    // Methods: Main()/doInit()/helper(param).
    w.write_u30(3);
    write_method(&mut w, 0, 1);
    write_method(&mut w, 0, 2);
    write_method(&mut w, 1, 3);
    w.write_u30(0); // metadata
    w.write_u30(0); // classes
    w.write_u30(1); // scripts
    w.write_u30(0); // script init = method 0
    w.write_u30(0); // script traits
                    // Bodies.
    w.write_u30(2);
    write_body(&mut w, 1, 2, 3, body0_code, true);
    write_body(&mut w, 2, 1, 1, &[0x47], false);
    w.into_inner()
}

fn write_method(w: &mut Writer, params: u32, name_index: u32) {
    w.write_u30(params);
    w.write_u30(0); // return type
    for _ in 0..params {
        w.write_u30(0); // param type
    }
    w.write_u30(name_index);
    w.write_u8(0); // flags
}

fn write_body(
    w: &mut Writer,
    method: u32,
    max_stack: u32,
    max_regs: u32,
    code: &[u8],
    with_exception: bool,
) {
    w.write_u30(method);
    w.write_u30(max_stack);
    w.write_u30(max_regs);
    w.write_u30(0); // scope depth
    w.write_u30(0); // max scope
    w.write_u30(u32::try_from(code.len()).unwrap_or(u32::MAX));
    w.write_bytes(code);
    if with_exception {
        w.write_u30(1);
        w.write_u30(0);
        w.write_u30(u32::try_from(code.len()).unwrap_or(u32::MAX));
        w.write_u30(0);
        w.write_u30(0);
        w.write_u30(0);
    } else {
        w.write_u30(0);
    }
    w.write_u30(0); // activation traits
}

/// Unique scratch path under the shared `/tmp/opencode` convention,
/// falling back to the process temp dir.
#[must_use]
pub fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("swf-inspect-test-{}-{name}", std::process::id()))
}

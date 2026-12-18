// SPDX-License-Identifier: LGPL-3.0-or-later
//! Font byte-fixture end-to-end test
//! (FLEX-260 slice C): hand-encoded
//! DefineFont2 SWF -> embedded export +
//! [Embed] line agreement.

use std::rc::Rc;

use abc::constant_pool::{ConstantPool, Multiname};
use abc::structured::{Abc, Class, Instance, Method, MethodBody};

use ffdec_lib::flash::abc::types::traits::trait_convert::{ScriptPack, embed_lines_by_class};
use ffdec_lib::flash::exporters::font_exporter::{FontTagRef, font_export_file_name};
use ffdec_lib::flash::exporters::script::as3_script_exporter::embedded::export_embedded_assets;
use ffdec_lib::flash::exporters::settings::script_export_settings::ScriptExportSettings;

use super::as3_script_exporter_test::{file_attributes_as3, swf_with_tags, tag_bytes};
use super::embedded_assets_test::{rect_bytes, symbol_class_tag};
use super::embedded_fonts_test::outline_events;

struct BitWriter {
    bytes: Vec<u8>,
    bits: Vec<u8>,
}

impl BitWriter {
    fn new() -> Self {
        Self {
            bytes: Vec::new(),
            bits: Vec::new(),
        }
    }
    fn ub(&mut self, value: u32, count: usize) {
        for shift in (0..count).rev() {
            self.bits.push(((value >> shift) & 1) as u8);
        }
    }
    fn sb(&mut self, value: i32, count: usize) {
        self.ub(value.cast_unsigned() & ((1u32 << count) - 1), count);
    }
    fn finish(mut self) -> Vec<u8> {
        while !self.bits.len().is_multiple_of(8) {
            self.bits.push(0);
        }
        for chunk in self.bits.chunks(8) {
            let mut byte = 0u8;
            for (i, bit) in chunk.iter().enumerate() {
                if *bit == 1 {
                    byte |= 1 << (7 - i);
                }
            }
            self.bytes.push(byte);
        }
        self.bytes
    }
}

fn glyph_shape_bytes(kind: u8) -> Vec<u8> {
    // Kind 0: empty (End only). Kind 1: rectangle.
    // Kind 2: quadratic curve.
    let mut w = BitWriter::new();
    w.ub(0, 4); // numFillBits
    w.ub(0, 4); // numLineBits
    if kind > 0 {
        // StyleChange: type 0, states 0000, moveTo 1,
        // moveBits=10, move (0,0).
        w.ub(0, 1);
        w.ub(0, 4);
        w.ub(1, 1);
        w.ub(10, 5);
        w.sb(0, 10);
        w.sb(0, 10);
    }
    if kind == 1 {
        // Straight (100,0): type1 straight1 numBits=6 general1
        // SB8(100) SB8(0); Straight (0,200): numBits=7 SB9 SB9;
        // Straight (-100,0); Straight (0,-200).
        for (dx, dy, field, bits) in [
            (100, 0, 6u32, 8usize),
            (0, 200, 7, 9),
            (-100, 0, 6, 8),
            (0, -200, 7, 9),
        ] {
            w.ub(1, 1);
            w.ub(1, 1);
            w.ub(field, 4);
            w.ub(1, 1);
            w.sb(dx, bits);
            w.sb(dy, bits);
        }
    }
    if kind == 2 {
        // Curved: type1 straight0 numBits=6, SB8 x4.
        w.ub(1, 1);
        w.ub(0, 1);
        w.ub(6, 4);
        w.sb(50, 8);
        w.sb(100, 8);
        w.sb(50, 8);
        w.sb(0, 8);
    }
    w.ub(0, 6); // EndShapeRecord
    w.finish()
}

#[allow(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
fn define_font2_tag_bytes() -> Vec<u8> {
    tag_bytes(48, &define_font2_payload())
}

#[allow(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
fn define_font2_payload() -> Vec<u8> {
    let glyphs: Vec<Vec<u8>> = (0..3).map(glyph_shape_bytes).collect();
    let header_len = 2usize + 1 + 1 + 9 + 2; // id, flags, lang, "TestFont\0", numGlyphs
    let offset_table_len = glyphs.len() * 2 + 2; // offsets + codeTableOffset
    let mut offsets: Vec<u16> = Vec::new();
    let mut acc = u16::try_from(offset_table_len).unwrap();
    for glyph in &glyphs {
        offsets.push(acc);
        acc += u16::try_from(glyph.len()).unwrap();
    }
    let code_table_offset = acc;

    let mut payload = Vec::new();
    payload.extend_from_slice(&7u16.to_le_bytes()); // fontId
    payload.push(0x86); // HasLayout | WideCodes | Italic
    payload.push(0); // language code
    payload.push(8); // netstring length
    payload.extend_from_slice(b"TestFont");
    payload.extend_from_slice(&3u16.to_le_bytes()); // numGlyphs
    for offset in &offsets {
        payload.extend_from_slice(&offset.to_le_bytes());
    }
    payload.extend_from_slice(&code_table_offset.to_le_bytes());
    for glyph in &glyphs {
        payload.extend_from_slice(glyph);
    }
    // Wide codes.
    for code in [0u16, 65, 66] {
        payload.extend_from_slice(&code.to_le_bytes());
    }
    payload.extend_from_slice(&800u16.to_le_bytes()); // ascent
    payload.extend_from_slice(&200u16.to_le_bytes()); // descent (UI16)
    payload.extend_from_slice(&0i16.to_le_bytes()); // leading
    for advance in [500u16, 700, 650] {
        payload.extend_from_slice(&advance.to_le_bytes());
    }
    // Bounds rects: glyph0 empty rect, glyph1 (100,200), glyph2 (100,100).
    payload.extend_from_slice(&rect_bytes(0, 0));
    payload.extend_from_slice(&rect_bytes(100, 200));
    payload.extend_from_slice(&rect_bytes(100, 100));
    let _ = header_len;
    payload
}

#[allow(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
fn export_assets_tag(pairs: &[(u16, &str)]) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&u16::try_from(pairs.len()).unwrap().to_le_bytes());
    for (id, name) in pairs {
        payload.extend_from_slice(&id.to_le_bytes());
        payload.extend_from_slice(name.as_bytes());
        payload.push(0);
    }
    tag_bytes(56, &payload)
}

/// Strings: 0="" 1=pack 2=Ft 3=Object.
/// Multinames: 0=any 1=pack::Ft 2=pack::Object.
fn font_abc() -> Abc {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            b"".to_vec(),
            b"pack".to_vec(),
            b"Ft".to_vec(),
            b"Object".to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 1)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 1, name: 3 },
        ],
    };
    Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![Method {
            return_type: 0,
            params: vec![],
            name: 0,
            flags: 0,
            optional: vec![],
            param_names: vec![],
        }],
        metadata: vec![],
        instances: vec![Instance {
            name: 1,
            super_name: 2,
            flags: 0,
            protected_ns: 0,
            has_protected_ns: false,
            interfaces: vec![],
            init_method: 0,
            traits: vec![],
        }],
        classes: vec![Class {
            init_method: 0,
            traits: vec![],
        }],
        scripts: vec![],
        bodies: vec![MethodBody {
            method: 0,
            max_stack: 2,
            max_locals: 2,
            init_scope_depth: 0,
            max_scope_depth: 0,
            code: vec![0x47],
            exceptions: vec![],
            traits: vec![],
        }],
    }
}

#[test]
#[allow(clippy::expect_used, reason = "test fixture lookup")]
#[allow(clippy::unwrap_used, reason = "test fixture encode")]
fn embedded_font_export_and_embed_line_agree() {
    let abc_bytes = abc::structured::encode_abc(&font_abc()).unwrap();
    let swf = swf_with_tags(&[
        file_attributes_as3(),
        symbol_class_tag(&[(7, "pack.Ft")]),
        export_assets_tag(&[(7, "ExpFt")]),
        define_font2_tag_bytes(),
        tag_bytes(72, &abc_bytes),
    ]);

    // Embed line references the .ttf file.
    let lines = embed_lines_by_class(&swf, &swf.abc_index(), "/_assets/", false);
    let header = lines
        .get("pack.Ft")
        .expect("embed lines for pack.Ft")
        .join("\n");
    assert!(
        header.starts_with("[Embed(source=\"/_assets/7_ExpFt_pack.Ft_TestFont.ttf\","),
        "{header:?}"
    );

    // Embedded export writes that exact file.
    let abc = Rc::new(super::as3_script_exporter_test::fixture_abc(vec![]));
    let packs = vec![ScriptPack {
        package_name: "pack".to_string(),
        script_name: "Ft".to_string(),
        namespace_suffix: String::new(),
        abc: abc.clone(),
        script_index: 0,
        trait_indices: Vec::new(),
        is_simple: true,
    }];
    let files = export_embedded_assets(
        &swf,
        &packs,
        &ScriptExportSettings::default(),
        &swf.abc_index(),
    );
    let font_file = files
        .iter()
        .find(|f| f.file_name == "_assets/7_ExpFt_pack.Ft_TestFont.ttf")
        .expect("font file exported");
    assert!(!font_file.data.is_empty());
    let face = ttf_parser::Face::parse(&font_file.data, 0).expect("exported ttf parses");
    assert_eq!(face.number_of_glyphs(), 3);
    let a = face.glyph_index('A').expect("A mapped");
    assert_eq!(face.glyph_hor_advance(a), Some(700));
    assert_eq!(
        outline_events(&face, a),
        vec![
            "M0,0",
            "L100,0",
            "L100,-200",
            "L0,-200",
            "L0,0",
            "L0,0",
            "Z"
        ]
    );

    // font_export_file_name matches the embedded path.
    let Some(ffdec_lib::flash::tags::resolved_tag::ResolvedTag::DefineFont2(parsed)) =
        swf.get_character(7)
    else {
        panic!("font missing");
    };
    assert_eq!(
        font_export_file_name(&swf, &FontTagRef::DefineFont2(parsed)),
        "7_ExpFt_pack.Ft_TestFont.ttf"
    );
}

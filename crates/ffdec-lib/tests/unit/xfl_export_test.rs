// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-53 tests: SWF -> XFL export via
//! flex-xfl model/writer, parsed back with
//! the flex-xfl reader.

use std::path::PathBuf;

use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::xfl::export_package;

fn tag_header(id: u16, len: usize) -> Vec<u8> {
    // SWF wire order (Java `Tag.getHeader`):
    // word = (id << 6) | length, little-endian.
    let code = (id << 6) | u16::try_from(len).unwrap_or(0);
    code.to_le_bytes().to_vec()
}

fn minimal_swf() -> Vec<u8> {
    let mut body: Vec<u8> = Vec::new();
    body.extend(tag_header(9, 3));
    body.extend([0xFF, 0x00, 0x00]);
    let mut po: Vec<u8> = vec![0x06];
    po.extend(5_u16.to_le_bytes());
    po.extend(1_u16.to_le_bytes());
    po.extend([0x00, 0x01, 0x00]);
    body.extend(tag_header(26, po.len()));
    body.extend(po);
    body.extend(tag_header(1, 0));
    let mut label = b"start\0".to_vec();
    label.push(0);
    body.extend(tag_header(43, label.len()));
    body.extend(label);
    let mut po2: Vec<u8> = vec![0x01];
    po2.extend(5_u16.to_le_bytes());
    body.extend(tag_header(26, po2.len()));
    body.extend(po2);
    body.extend(tag_header(1, 0));
    body.extend(tag_header(0, 0));

    let mut out: Vec<u8> = Vec::new();
    out.extend(b"FWS");
    out.push(10);
    let total = 8 + 2 + 2 + 2 + body.len();
    out.extend(u32::try_from(total).unwrap_or(0).to_le_bytes());
    out.extend([0x08, 0x00]);
    out.extend(0x1800_u16.to_le_bytes());
    out.extend(2_u16.to_le_bytes());
    out.extend(body);
    out
}

#[test]
fn swf_exports_to_parseable_xfl() {
    let swf = Swf::from_bytes(&minimal_swf()).expect("minimal SWF parses");
    let dir = PathBuf::from("/tmp/opencode/xfl-probe-6e53");
    let _ = std::fs::remove_dir_all(&dir);
    export_package(&swf, &dir).expect("XFL export succeeds");
    let package = flex_xfl::XflPackage::open(&dir).expect("package opens");
    let document = package.parse_document().expect("document parses");
    assert_eq!(document.timelines.len(), 1, "{document:?}");
    let timeline = &document.timelines[0];
    assert_eq!(timeline.layers.len(), 1, "{timeline:?}");
    let layer = &timeline.layers[0];
    assert_eq!(layer.frames.len(), 2, "{layer:?}");
    assert_eq!(layer.frames[1].label.as_deref(), Some("start"), "{layer:?}");
    assert!(
        !layer.frames[0].elements.is_empty(),
        "placed character becomes an instance element: {layer:?}"
    );
}

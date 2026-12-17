// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-52 tests: Timeline.initialize
//! walk over a hand-built minimal SWF.

use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::timeline::{Timeline, build_timeline};

fn tag_header(id: u16, len: usize) -> Vec<u8> {
    // SWF wire order (Java `Tag.getHeader`):
    // word = (id << 6) | length, little-endian.
    let code = (id << 6) | u16::try_from(len).unwrap_or(0);
    code.to_le_bytes().to_vec()
}

fn minimal_swf() -> Vec<u8> {
    let mut body: Vec<u8> = Vec::new();
    // SetBackgroundColor (9): RGB ff0000.
    body.extend(tag_header(9, 3));
    body.extend([0xFF, 0x00, 0x00]);
    // PlaceObject2 (26): flags char+matrix,
    // depth 5, character 1, identity matrix.
    let mut po: Vec<u8> = vec![0x06];
    po.extend(5_u16.to_le_bytes());
    po.extend(1_u16.to_le_bytes());
    po.extend([0x00, 0x01, 0x00]);
    body.extend(tag_header(26, po.len()));
    body.extend(po);
    // ShowFrame (1).
    body.extend(tag_header(1, 0));
    // FrameLabel (43): "start", anchor 0.
    let mut label = b"start\0".to_vec();
    label.push(0);
    body.extend(tag_header(43, label.len()));
    body.extend(label);
    // PlaceObject2 with move flag, depth 5.
    let mut po2: Vec<u8> = vec![0x01];
    po2.extend(5_u16.to_le_bytes());
    body.extend(tag_header(26, po2.len()));
    body.extend(po2);
    // ShowFrame (1), End (0).
    body.extend(tag_header(1, 0));
    body.extend(tag_header(0, 0));

    let mut out: Vec<u8> = Vec::new();
    out.extend(b"FWS");
    out.push(10);
    let total = 8 + 2 + 2 + 2 + body.len();
    out.extend(u32::try_from(total).unwrap_or(0).to_le_bytes());
    out.extend([0x08, 0x00]); // RECT nbits=1, all zero
    out.extend(0x1800_u16.to_le_bytes()); // 24.0 fps (8.8 fixed LE)
    out.extend(2_u16.to_le_bytes()); // frame count
    out.extend(body);
    out
}

#[test]
fn timeline_builds_frames_labels_and_layers() {
    let swf = Swf::from_bytes(&minimal_swf()).expect("minimal SWF parses");
    let timeline: Timeline = build_timeline(&swf, &swf.tags, 0);
    assert_eq!(timeline.get_frame_count(), 2, "{timeline:?}");
    assert_eq!(timeline.get_real_frame_count(), 2, "{timeline:?}");
    let frame0 = timeline.get_frame(0).expect("frame 0");
    let state = frame0.layer(5).expect("depth 5 layer");
    assert_eq!(state.character_id, 1, "{state:?}");
    assert!(state.key, "{state:?}");
    let frame1 = timeline.get_frame(1).expect("frame 1");
    assert_eq!(frame1.labels, vec!["start".to_string()], "{frame1:?}");
    assert_eq!(timeline.get_frame_with_label("start"), 1, "{timeline:?}");
    assert_eq!(timeline.get_frame_with_label("missing"), -1, "{timeline:?}");
    assert!(timeline.get_max_depth() >= 5, "{timeline:?}");
    // Depth 5 stays full through frame 1, so
    // the last-full-frame record is 1.
    assert_eq!(timeline.depth_max_frame.get(&5), Some(&1), "{timeline:?}");
}

#[test]
fn timeline_place_object4_amf_data_bytes_extracted() {
    // PlaceObject4 (94): character flag, depth 5,
    // character 1, AMF3 string "x" tail (the typed
    // value re-encodes into DepthState byte[]).
    let mut body: Vec<u8> = Vec::new();
    let mut po4: Vec<u8> = vec![0x02, 0x00];
    po4.extend(5_u16.to_le_bytes());
    po4.extend(1_u16.to_le_bytes());
    po4.extend([0x06, 0x03, b'x']);
    body.extend(tag_header(94, po4.len()));
    body.extend(po4);
    body.extend(tag_header(1, 0));
    body.extend(tag_header(0, 0));

    let mut out: Vec<u8> = Vec::new();
    out.extend(b"FWS");
    out.push(10);
    let total = 8 + 2 + 2 + 2 + body.len();
    out.extend(u32::try_from(total).unwrap_or(0).to_le_bytes());
    out.extend([0x08, 0x00]);
    out.extend(0x1800_u16.to_le_bytes());
    out.extend(1_u16.to_le_bytes());
    out.extend(body);

    let swf = Swf::from_bytes(&out).expect("PlaceObject4 SWF parses");
    let timeline: Timeline = build_timeline(&swf, &swf.tags, 0);
    let frame0 = timeline.get_frame(0).expect("frame 0");
    let state = frame0.layer(5).expect("depth 5 layer");
    assert_eq!(state.amf_data, Some(vec![0x06, 0x03, b'x']), "{state:?}");
}

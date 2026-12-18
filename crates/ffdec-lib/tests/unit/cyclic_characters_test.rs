// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-271 tests: `cyclic_characters` reachability
//! (mutual/self cycles) over hand-built sprites.

use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::timeline::build_timeline;

fn tag_header(id: u16, len: usize) -> Vec<u8> {
    let code = (id << 6) | u16::try_from(len).unwrap_or(0);
    code.to_le_bytes().to_vec()
}

fn wrap_swf(body: &[u8], frame_count: u16) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    out.extend(b"FWS");
    out.push(10);
    let total = 8 + 2 + 2 + 2 + body.len();
    out.extend(u32::try_from(total).unwrap_or(0).to_le_bytes());
    out.extend([0x08, 0x00]);
    out.extend(0x1800_u16.to_le_bytes());
    out.extend(frame_count.to_le_bytes());
    out.extend(body);
    out
}

#[test]
fn cyclic_characters_mutual_self_and_acyclic_sprites() {
    // Sprite 1 places 2, sprite 2 places 1 (mutual
    // cycle), sprite 3 places itself, sprite 4
    // places 3 (into a cycle it is not part of),
    // sprite 5 places nothing. FLEX-271: the
    // adjacency scan must keep the original
    // `cyclic_characters` reachability result.
    fn place(char_id: u16) -> Vec<u8> {
        // PlaceObject2 (26): flags char+matrix,
        // depth 1, character `char_id`, identity.
        let mut po: Vec<u8> = vec![0x06];
        po.extend(1_u16.to_le_bytes());
        po.extend(char_id.to_le_bytes());
        po.extend([0x00, 0x01, 0x00]);
        let mut out = tag_header(26, po.len());
        out.extend(po);
        out
    }
    fn sprite(id: u16, placed: &[u16]) -> Vec<u8> {
        let mut payload: Vec<u8> = Vec::new();
        payload.extend(id.to_le_bytes());
        payload.extend(1_u16.to_le_bytes());
        for char_id in placed {
            payload.extend(place(*char_id));
        }
        payload.extend(tag_header(1, 0));
        payload.extend(tag_header(0, 0));
        let mut out = tag_header(39, payload.len());
        out.extend(payload);
        out
    }
    let mut body: Vec<u8> = Vec::new();
    body.extend(sprite(1, &[2]));
    body.extend(sprite(2, &[1]));
    body.extend(sprite(3, &[3]));
    body.extend(sprite(4, &[3]));
    body.extend(sprite(5, &[]));
    body.extend(tag_header(1, 0));
    body.extend(tag_header(0, 0));

    let out = wrap_swf(&body, 1);
    let swf = Swf::from_bytes(&out).expect("cyclic SWF parses");
    let cyclic = ffdec_lib::flash::timeline::builder::cyclic_characters(&swf);
    assert_eq!(
        cyclic,
        [1, 2, 3]
            .into_iter()
            .collect::<std::collections::HashSet<_>>(),
        "mutual + self cycles only: {cyclic:?}"
    );
    // Repeated timeline builds use the cached set
    // and keep building (FLEX-271 once-per-Swf scan).
    let timeline = build_timeline(&swf, &swf.tags, 0);
    assert_eq!(timeline.get_frame_count(), 1);
    let again = ffdec_lib::flash::timeline::builder::cyclic_characters(&swf);
    assert_eq!(again, cyclic);
}

//! Fabricated-comparator structural fallbacks (`ABC-DEBUG-PATH` stale
//! hashes are in `abc_cmp`; `SVG-SHAPE-SCALE`, `SPRITE-PO3-ENCODING`,
//! `METADATA-DATE-SIZE` and `DEFINEFONT3-ENCODING` size excuses live
//! here) plus their synthetic tests. Fingerprints store no blessed
//! shape or ABC bytes, so these acceptances are
//! live-structure + stored-size consistency only; the both-sides
//! sensitivity (record kinds/counts, fill/line structure, basenames)
//! is pinned by the golden-harness unit tests for `shape_cmp` and the
//! canonical ABC hash. These excuses are comparator-only: the Python
//! bless twins record reference (Java) tag sizes verbatim and need no
//! mirror, exactly like `SVG-SHAPE-SCALE`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::similar_names,
    reason = "integration test: fail loudly on bugs"
)]

/// `SVG-SHAPE-SCALE` live-side excuse for one size mismatch: a
/// DefineShape3 inside the guard class with a larger blessed size, or
/// the DefineSprite right after it holding exactly one guarded
/// PlaceObject2 placing that shape. Tag-77/75 sizes: see the
/// `METADATA-DATE-SIZE` / `DEFINEFONT3-ENCODING` arms below.
pub(crate) fn shape_size_excused(
    name: &str,
    at: usize,
    live_bytes: Option<&[u8]>,
    want_size: u64,
    got_size: u64,
    want_tags: &[(String, Option<u64>)],
) -> bool {
    let Some(bytes) = live_bytes else {
        return false;
    };
    match name {
        "DefineShape3" => {
            if want_size <= got_size {
                return false;
            }
            let Some(payload) = golden_harness::swf::swf_tag_payload_at(bytes, at) else {
                return false;
            };
            golden_harness::shape_cmp::live_define_shape3_guard(&payload).is_some()
        }
        "DefineSprite" => {
            let po3 = golden_harness::swf::swf_tag_payloads(bytes).is_some_and(|tags| {
                golden_harness::sprite3_cmp::define_sprite3_sizes_match(&tags, want_tags)
            });
            po3 || golden_harness::sprite_cmp::shape_sprite_size_excused(at, bytes, want_tags)
        }
        "Metadata" | "EnableDebugger" => {
            let Some(payload) = golden_harness::swf::swf_tag_payload_at(bytes, at) else {
                return false;
            };
            golden_harness::swf::metadata_date_size_excused(&payload, want_size, got_size)
        }
        "DefineFont3" | "DefineFontInfo2" => golden_harness::swf::swf_tag_payloads(bytes)
            .is_some_and(|tags| {
                golden_harness::font3_cmp::define_font3_sizes_match(&tags, want_tags)
            }),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::super::areas::CaseInput;
    use super::super::link::SizeMode;
    use super::super::runner::compare_tag_list;
    use super::super::tags::{TagSeq, TagTable, parse_tags};

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex vector"))
            .collect()
    }

    fn fws(tags: &[(u16, &[u8])]) -> Vec<u8> {
        let mut body = vec![0x00u8, 0x00, 0x0c, 0x00, 0x00];
        for &(code, payload) in tags {
            let hdr = (code << 6) | 0x3f;
            body.extend_from_slice(&hdr.to_le_bytes());
            body.extend_from_slice(
                &u32::try_from(payload.len())
                    .expect("tag fits u32")
                    .to_le_bytes(),
            );
            body.extend_from_slice(payload);
        }
        body.extend_from_slice(&0u16.to_le_bytes());
        let mut swf = b"FWS".to_vec();
        swf.push(9);
        swf.extend_from_slice(
            &u32::try_from(body.len() + 8)
                .expect("swf fits u32")
                .to_le_bytes(),
        );
        swf.extend_from_slice(&body);
        swf
    }

    fn live(swf: &[u8]) -> Vec<(String, u64)> {
        match parse_tags(swf, TagTable::Mxml) {
            TagSeq::Tags(tags) => tags,
            TagSeq::Kind(kind) => panic!("expected tags, got kind {kind}"),
        }
    }

    fn case(tags: Vec<(String, Option<u64>)>, hashes: Option<Vec<String>>) -> CaseInput {
        CaseInput {
            area: "mxml",
            id: "synthetic-mask-fallback".to_string(),
            dir: PathBuf::new(),
            cmd: Vec::new(),
            exit: 0,
            stdout_exp: String::new(),
            stderr_exp: String::new(),
            link_sha: None,
            dump_sha: None,
            tags,
            swf_abc_sha256: hashes,
            swf_volatile: false,
            names_only: false,
            table: TagTable::Mxml,
            swc_entries: Vec::new(),
            swc_volatile: false,
            catalog_sha: None,
            swc_masked: std::collections::BTreeMap::new(),
            inject_lr_output: false,
            size_mode: SizeMode::Keep,
            debug_sizes_on_volatile: false,
            catalog_scripts_sorted: false,
        }
    }

    fn tag(name: &str, size: u64) -> (String, Option<u64>) {
        (name.to_string(), Some(size))
    }

    // DoABC payloads from the canonical-vector generator: BASE with the
    // first pool string(s) replaced by reconstructed debug paths.
    const PATH_A: &str = "00000000746573740010002e0000000004122f746d702f6161613b3b4170702e6d786d6c05776f726c64016d02160101020701010101000103000000010000010001010101042c0129470000";
    const TWO_PATHS: &str = "00000000746573740010002e0000000004122f746d702f6161613b3b4170702e6d786d6c142f746d702f6161613b3b4f746865722e6d786d6c016d02160101020701010101000103000000010000010001010101042c0129470000";
    const MIXED_DIRS: &str = "00000000746573740010002e0000000004122f746d702f6161613b3b4170702e6d786d6c142f746d702f6262623b3b4f746865722e6d786d6c016d02160101020701010101000103000000010000010001010101042c0129470000";
    /// Pre-mask (stale) hashes of the same-basename alternate-dir and
    /// two-entry alternate-dir payloads, from the pre-mask twin.
    const STALE_PATH_B: &str = "a7b7539d6e79aa764b758908370a49146c8800ef84ce8ee3138c584da4bf0662";
    const STALE_TWO_ALT: &str = "48d66f04c8f550bfb9b0928c67b85d69e325dcc607ec1ff6c8a8e114d6e2c0fa";

    #[test]
    fn debug_path_stale_hash_accepted_when_size_delta_fits() {
        let payload = unhex(PATH_A);
        let swf = fws(&[(82, &payload)]);
        // Blessed dir "/tmp/bbbb-x" (11) vs live "/tmp/aaa" (8): +3.
        let c = case(
            vec![tag("DoABC", payload.len() as u64 + 3), tag("End", 0)],
            Some(vec![STALE_PATH_B.to_string()]),
        );
        let got = live(&swf);
        assert!(
            compare_tag_list(&c, &got, false, Some(&swf)).is_none(),
            "single-dir size-consistent stale hash must be excused"
        );
    }

    #[test]
    fn debug_path_inconsistent_size_delta_still_diverges() {
        let payload = unhex(TWO_PATHS);
        let swf = fws(&[(82, &payload)]);
        // Two entries share one dir: delta must be even; +5 is not.
        let c = case(
            vec![tag("DoABC", payload.len() as u64 + 5), tag("End", 0)],
            Some(vec![STALE_TWO_ALT.to_string()]),
        );
        let got = live(&swf);
        let out = compare_tag_list(&c, &got, false, Some(&swf)).expect("must diverge");
        assert_eq!(out.kind.as_deref(), Some("abc-hash"));
    }

    #[test]
    fn debug_path_mixed_dirs_still_diverge() {
        let payload = unhex(MIXED_DIRS);
        let swf = fws(&[(82, &payload)]);
        let c = case(
            vec![tag("DoABC", payload.len() as u64 + 3), tag("End", 0)],
            Some(vec![STALE_TWO_ALT.to_string()]),
        );
        let got = live(&swf);
        let out = compare_tag_list(&c, &got, false, Some(&swf)).expect("must diverge");
        assert_eq!(out.kind.as_deref(), Some("abc-hash"));
    }

    // --- SVG-SHAPE-SCALE synthetic payloads (bit builder) ---

    #[derive(Default)]
    struct BitW {
        bytes: Vec<u8>,
        cur: u32,
        used: u32,
    }

    impl BitW {
        fn push(&mut self, v: u32, n: u32) {
            for i in (0..n).rev() {
                self.cur = (self.cur << 1) | ((v >> i) & 1);
                self.used += 1;
                if self.used == 8 {
                    self.bytes.push(self.cur as u8);
                    self.cur = 0;
                    self.used = 0;
                }
            }
        }
        fn spush(&mut self, v: i64, n: u32) {
            self.push((v as u32) & ((1u32 << n) - 1), n);
        }
        fn done(mut self) -> Vec<u8> {
            if self.used > 0 {
                self.cur <<= 8 - self.used;
                self.bytes.push(self.cur as u8);
            }
            self.bytes
        }
    }

    fn sbits_needed(v: i64) -> u32 {
        let mut n = 1u32;
        while v < -(1i64 << (n - 1)) || v >= (1i64 << (n - 1)) {
            n += 1;
        }
        n
    }

    #[derive(Clone, Copy)]
    enum Rec {
        Style { mv: Option<(i64, i64)>, fill0: bool },
        Line(i64, i64),
        Curve(i64, i64, i64, i64),
    }

    fn shape_payload(recs: &[Rec]) -> Vec<u8> {
        let mut out = 1u16.to_le_bytes().to_vec();
        let mut rect = BitW::default();
        rect.push(11, 5);
        for v in [0i64, 1000, 0, 1000] {
            rect.spush(v, 11);
        }
        out.extend(rect.done());
        out.extend_from_slice(&[1, 0, 0, 0, 0, 255, 0, 0x20]);
        let mut bits = BitW::default();
        for rec in recs {
            match *rec {
                Rec::Style { mv, fill0 } => {
                    bits.push(0, 1);
                    bits.push(u32::from(mv.is_some()) | (u32::from(fill0) << 1), 5);
                    if let Some((x, y)) = mv {
                        let mb = sbits_needed(x.abs().max(y.abs()));
                        bits.push(mb, 5);
                        bits.spush(x, mb);
                        bits.spush(y, mb);
                    }
                    if fill0 {
                        bits.push(1, 2);
                    }
                }
                Rec::Line(dx, dy) => {
                    let nb = sbits_needed(dx.abs().max(dy.abs())).max(2);
                    bits.push(1, 1);
                    bits.push(1, 1);
                    bits.push(nb - 2, 4);
                    bits.push(0, 1);
                    let vertical = dx == 0;
                    bits.push(u32::from(vertical), 1);
                    if vertical {
                        bits.spush(dy, nb);
                    } else {
                        bits.spush(dx, nb);
                    }
                }
                Rec::Curve(a, b, c, d) => {
                    let nb = sbits_needed(a.abs().max(b.abs()).max(c.abs()).max(d.abs())).max(2);
                    bits.push(1, 1);
                    bits.push(0, 1);
                    bits.push(nb - 2, 4);
                    for v in [a, b, c, d] {
                        bits.spush(v, nb);
                    }
                }
            }
        }
        bits.push(0, 1);
        bits.push(0, 5);
        out.extend(bits.done());
        out
    }

    fn rectilinear() -> Vec<Rec> {
        vec![
            Rec::Style {
                mv: Some((10, 80)),
                fill0: true,
            },
            Rec::Line(0, -60),
            Rec::Line(11, 0),
            Rec::Style {
                mv: Some((90, 80)),
                fill0: true,
            },
            Rec::Line(0, -50),
            Rec::Line(-11, 0),
        ]
    }

    fn sprite_payload(places: &[(u16, u16)]) -> Vec<u8> {
        let mut out = 2u16.to_le_bytes().to_vec();
        out.extend(0u16.to_le_bytes());
        for &(depth, character) in places {
            let mut mb = BitW::default();
            mb.push(1, 1);
            mb.push(18, 5);
            mb.spush(65536, 18);
            mb.spush(65536, 18);
            mb.push(0, 1);
            mb.push(0, 5);
            let mut body = vec![0x06u8];
            body.extend(depth.to_le_bytes());
            body.extend(character.to_le_bytes());
            body.extend(mb.done());
            out.extend(((26u16 << 6) | body.len() as u16).to_le_bytes());
            out.extend(body);
        }
        out.extend(0u16.to_le_bytes());
        out
    }

    #[test]
    fn svg_shape_and_sprite_sizes_excused() {
        let shape = shape_payload(&rectilinear());
        let sprite = sprite_payload(&[(1, 1)]);
        let swf = fws(&[(32, &shape), (39, &sprite)]);
        let c = case(
            vec![
                tag("DefineShape3", shape.len() as u64 + 10),
                tag("DefineSprite", sprite.len() as u64 + 3),
                tag("End", 0),
            ],
            None,
        );
        let got = live(&swf);
        assert!(
            compare_tag_list(&c, &got, false, Some(&swf)).is_none(),
            "guard-class shape+sprite size diffs must be excused"
        );
    }

    #[test]
    fn svg_curved_shape_still_diverges() {
        let mut recs = rectilinear();
        recs[1] = Rec::Curve(0, -60, 0, -60);
        let shape = shape_payload(&recs);
        let swf = fws(&[(32, &shape)]);
        let c = case(
            vec![tag("DefineShape3", shape.len() as u64 + 10), tag("End", 0)],
            None,
        );
        let got = live(&swf);
        let out = compare_tag_list(&c, &got, false, Some(&swf)).expect("must diverge");
        assert_eq!(out.kind.as_deref(), Some("size"));
    }

    #[test]
    fn svg_sprite_two_places_still_diverges() {
        let shape = shape_payload(&rectilinear());
        let sprite = sprite_payload(&[(1, 1), (2, 1)]);
        let swf = fws(&[(32, &shape), (39, &sprite)]);
        let c = case(
            vec![
                tag("DefineShape3", shape.len() as u64 + 10),
                tag("DefineSprite", sprite.len() as u64 + 3),
                tag("End", 0),
            ],
            None,
        );
        let got = live(&swf);
        let out = compare_tag_list(&c, &got, false, Some(&swf)).expect("must diverge");
        assert_eq!(out.kind.as_deref(), Some("size"));
        assert!(
            out.detail.contains("DefineSprite"),
            "detail: {}",
            out.detail
        );
    }
}

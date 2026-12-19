//! Deterministic property test: dotted <-> colon round trips and
//! `parse_any` idempotence over generated well-formed names plus
//! the vector special forms.
//!
//! Hand-rolled (fixed-seed LCG) instead of `proptest`: `flex-ids`
//! is std-only by design (design section 2), and a seeded generator
//! keeps failures reproducible without a dev-dependency.

use flex_ids::{PackageName, QName, Symbol};

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        // Knuth MMIX constants.
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(0x9e37_79b9_7f4a_7c15);
        self.0 >> 11
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }
}

const SEGMENT_CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_$";

fn segment(rng: &mut Lcg) -> String {
    let len = 1 + rng.below(10);
    (0..len)
        .map(|_| {
            SEGMENT_CHARS[usize::try_from(
                rng.below(u64::try_from(SEGMENT_CHARS.len()).unwrap_or(1)),
            )
            .unwrap_or(0)] as char
        })
        .collect()
}

#[test]
fn dotted_colon_round_trip_and_idempotence() {
    let mut rng = Lcg(0x5eed_5eed_5eed_5eed);
    for case in 0..4096_u64 {
        let qname = if case % 37 == 0 {
            // Vector specializations, including the applied form.
            let local =
                ["Vector", "Vector$int", "Vector$object", "Vector.<int>"][(case / 37 % 4) as usize];
            QName::from_parts("__AS3__.vec", local)
        } else {
            let package_segments = rng.below(4);
            let package = (0..package_segments)
                .map(|_| segment(&mut rng))
                .collect::<Vec<_>>()
                .join(".");
            QName::new(
                PackageName::intern(&package),
                Symbol::intern(&segment(&mut rng)),
            )
        };

        let dotted = qname.dotted().to_string();
        let colon = qname.colon().to_string();

        assert_eq!(
            QName::parse_any(&dotted),
            qname,
            "case {case}: parse_any(dotted) round trip for {dotted:?}"
        );
        assert_eq!(
            QName::parse_any(&colon),
            qname,
            "case {case}: parse_any(colon) round trip for {colon:?}"
        );
        assert_eq!(
            QName::parse_dotted(&dotted),
            qname,
            "case {case}: parse_dotted(dotted) round trip for {dotted:?}"
        );
        assert_eq!(
            QName::parse_colon(&colon),
            qname,
            "case {case}: parse_colon(colon) round trip for {colon:?}"
        );

        // Idempotence: rendering a re-parsed rendering is stable.
        assert_eq!(
            QName::parse_any(&dotted).dotted().to_string(),
            dotted,
            "case {case}: dotted idempotence"
        );
        assert_eq!(
            QName::parse_any(&colon).colon().to_string(),
            colon,
            "case {case}: colon idempotence"
        );
    }
}

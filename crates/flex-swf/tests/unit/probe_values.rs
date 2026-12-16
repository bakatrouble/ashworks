//! Java-derived SWF value semantics (swf-values probe adaptation).
//!
//! Java references (`modules/swfutils/src/java/flash/swf/...`):
//! - `types/ClipActionRecord.java`: `equals` compares `eventFlags`,
//!   `keyCode`, and `actionList` (both null or `ActionList.equals`);
//!   `hasKeyPress()` is `(eventFlags & keyPress) != 0` (`keyPress =
//!   0x00020000`, bit 17).
//! - `types/ClipActions.java`: `equals` compares `allEventFlags` and the
//!   record list elementwise (both null or `ArrayLists.equals`).
//! - `types/KerningRecord.java`: `equals` compares `code1`, `code2`,
//!   `adjustment`.
//! - `types/MorphGradRecord.java`: `equals` compares `startRatio`,
//!   `startColor`, `endRatio`, `endColor` — the Rust morph model stores
//!   start/end shapes separately (no paired record type), so only the
//!   single-record gradient fields are asserted here.
//!
//! The Rust types are the Ruffle `swf` fork's (`ClipAction`,
//! `ClipActions`, `KerningRecord`, `GradientRecord`), reached through
//! the same encode/decode pipeline `flex-swf` wraps. Object-identity
//! rules (`ZoneRecord.equals`, see `probe_tags`) and
//! `RandomAccessBuffer` have no Rust counterpart; they are recorded in
//! `docs/workflow/probe-adaptation.md`, not asserted here.

use swf::{ClipAction, ClipActions, ClipEventFlag, Color, GradientRecord, KerningRecord, Twips};

fn clip(key_code: Option<u8>, data: &[u8]) -> ClipAction<'_> {
    ClipAction {
        events: ClipEventFlag::LOAD | ClipEventFlag::KEY_PRESS,
        key_code,
        action_data: data,
    }
}

#[test]
fn clip_action_equality_is_fieldwise() {
    // ClipActionRecord.equals: same flags + key code + action bytes.
    assert_eq!(clip(Some(65), b"abc"), clip(Some(65), b"abc"));
    // Differing keyCode breaks equality (probe r3 keyCode 66).
    assert_ne!(clip(Some(65), b"abc"), clip(Some(66), b"abc"));
    // Differing action payload breaks equality.
    assert_ne!(clip(Some(65), b"abc"), clip(Some(65), b"abd"));
    // A record carrying a key code differs from one without (Java null
    // actionList vs non-null is the same null-safety shape).
    assert_ne!(clip(Some(65), b"abc"), clip(None, b"abc"));
    // Differing event flags break equality.
    let other = ClipAction {
        events: ClipEventFlag::LOAD,
        ..clip(Some(65), b"abc")
    };
    assert_ne!(clip(Some(65), b"abc"), other);
}

#[test]
fn clip_action_has_key_press_bit() {
    // hasKeyPress(): bit 17 (0x00020000) of the event flags.
    assert!(
        clip(Some(65), b"")
            .events
            .contains(ClipEventFlag::KEY_PRESS)
    );
    let no_key = ClipAction {
        events: ClipEventFlag::LOAD,
        key_code: None,
        action_data: b"",
    };
    assert!(!no_key.events.contains(ClipEventFlag::KEY_PRESS));
    // The flag value itself matches the Java constant.
    assert_eq!(ClipEventFlag::KEY_PRESS.bits(), 0x0002_0000);
    assert_eq!(ClipEventFlag::LOAD.bits(), 0x0000_0001);
}

#[test]
fn clip_actions_equality_covers_flags_and_records_in_order() {
    let a = ClipActions {
        all_event_flags: ClipEventFlag::LOAD | ClipEventFlag::KEY_PRESS,
        records: vec![clip(Some(65), b"a"), clip(None, b"b")],
    };
    let same = ClipActions {
        all_event_flags: ClipEventFlag::LOAD | ClipEventFlag::KEY_PRESS,
        records: vec![clip(Some(65), b"a"), clip(None, b"b")],
    };
    // Reordered records are a different list (ArrayLists.equals order).
    let reordered = ClipActions {
        all_event_flags: ClipEventFlag::LOAD | ClipEventFlag::KEY_PRESS,
        records: vec![clip(None, b"b"), clip(Some(65), b"a")],
    };
    let other_flags = ClipActions {
        all_event_flags: ClipEventFlag::from_bits_truncate(0x9999),
        records: vec![clip(Some(65), b"a"), clip(None, b"b")],
    };
    assert_eq!(a, same);
    assert_ne!(a, reordered);
    assert_ne!(a, other_flags);
}

#[test]
fn kerning_record_equality_is_fieldwise() {
    // KerningRecord.equals: code1, code2, adjustment — adjustment is a
    // signed Twips value (probe: codes 65/86, adjustment -12 vs 0).
    let k = KerningRecord {
        left_code: 65,
        right_code: 86,
        adjustment: Twips::new(-12),
    };
    assert_eq!(
        k,
        KerningRecord {
            left_code: 65,
            right_code: 86,
            adjustment: Twips::new(-12),
        }
    );
    assert_ne!(
        k,
        KerningRecord {
            left_code: 65,
            right_code: 86,
            adjustment: Twips::new(0),
        }
    );
    assert_ne!(
        k,
        KerningRecord {
            left_code: 65,
            right_code: 87,
            adjustment: Twips::new(-12),
        }
    );
}

#[test]
fn gradient_record_equality_is_fieldwise() {
    // MorphGradRecord.equals compares ratio and color per record.
    let g = GradientRecord {
        ratio: 10,
        color: Color {
            r: 0x11,
            g: 0x22,
            b: 0x33,
            a: 0xFF,
        },
    };
    assert_eq!(
        g,
        GradientRecord {
            ratio: 10,
            color: Color {
                r: 0x11,
                g: 0x22,
                b: 0x33,
                a: 0xFF,
            },
        }
    );
    assert_ne!(
        g,
        GradientRecord {
            ratio: 11,
            color: g.color,
        }
    );
    assert_ne!(
        g,
        GradientRecord {
            ratio: 10,
            color: Color {
                r: 0x11,
                g: 0x22,
                b: 0x34,
                a: 0xFF,
            },
        }
    );
}

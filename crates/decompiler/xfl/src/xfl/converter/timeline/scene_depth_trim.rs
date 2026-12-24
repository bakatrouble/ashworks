// SPDX-License-Identifier: LGPL-3.0-or-later
//! Mask-coverage frame trimming for ordinary depth
//! layers (Java `depthToFrames.clear` ranges,
//! `XFLConverter.java:5373-5403`): ordinary work for
//! frames already emitted as mask/masked layers is
//! dropped, splitting frames at covered boundaries.

use ash_xfl::{Frame as XflFrame, RawAttrs};

use super::KEY_MODE_NORMAL;

/// Drops the covered subranges of each frame,
/// splitting frames at covered boundaries. A piece
/// that does not start at the original frame index
/// sheds label/script (span continuation, not a
/// keyframe); a piece that is not the whole original
/// frame also sheds tween/motion/morph state (its
/// endpoint no longer lands on this layer).
pub(super) fn trim_covered_frames(
    frames: Vec<XflFrame>,
    covered: &[(usize, usize)],
) -> Vec<XflFrame> {
    if covered.is_empty() {
        return frames;
    }
    let mut out: Vec<XflFrame> = Vec::new();
    for frame in frames {
        let start = frame.index;
        let end = start + frame.duration as usize;
        let mut pieces: Vec<(usize, usize)> = vec![(start, end)];
        for &(cs, ce) in covered {
            let mut next: Vec<(usize, usize)> = Vec::new();
            for (s, e) in pieces {
                if ce < s || cs >= e {
                    next.push((s, e));
                    continue;
                }
                if cs > s {
                    next.push((s, cs));
                }
                if ce + 1 < e {
                    next.push((ce + 1, e));
                }
            }
            pieces = next;
        }
        for (s, e) in pieces {
            if e <= s {
                continue;
            }
            let mut piece = frame.clone();
            piece.index = s;
            piece.duration = u32::try_from(e - s).unwrap_or(u32::MAX);
            if s != start {
                piece.label = None;
                piece.script = None;
            }
            if s != start || e != end {
                strip_tween_state(&mut piece);
            }
            out.push(piece);
        }
    }
    out
}

/// Resets tween/motion/morph state on a frame piece
/// whose span no longer matches the tween's endpoints.
fn strip_tween_state(frame: &mut XflFrame) {
    frame.tween_type = None;
    frame.motion_object = None;
    frame.stored_morph = None;
    frame.has_morph_hints = false;
    frame.morph_hints.clear();
    frame.sound_envelope.clear();
    frame.raw_attrs = RawAttrs::from([("keyMode".to_string(), KEY_MODE_NORMAL.to_string())]);
}

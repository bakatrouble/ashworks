//! Per-frame ABC export shapes: merged `frameN` blobs normally, unmerged
//! per-script `DoABC2`s in debug mode or with `-compiler.optimize=false`
//! (extracted from [`super::frames`]).

use std::collections::HashSet;

use flex_linker::FrameworkScript;

/// Merge one frame's ABC refs (fallback stub on merge failure/empty).
/// `keep_metadata` is the movie's PostLink keep set (user
/// `-compiler.keep-as3-metadata` ∪ linked libraries' catalog lists).
/// The Encoder peephole runs only under `-compiler.optimize`
/// (reference `PostLink.merge` `enablePeepHole` gate): without it a
/// `callproperty; pop` statement call stays unrewritten instead of
/// collapsing to `callpropvoid`.
fn merge_refs(
    abc_refs: &[&[u8]],
    debug: bool,
    optimize: bool,
    keep_metadata: &HashSet<String>,
) -> Vec<u8> {
    if abc_refs.is_empty() {
        return flex_linker::minimal_abc_bytes();
    }
    let options = abc::MergeOptions {
        debug,
        keep_metadata: keep_metadata.clone(),
        peephole: optimize,
    };
    abc::merge_abcs(abc_refs, &options).unwrap_or_else(|_| flex_linker::minimal_abc_bytes())
}

/// One frame's exported ABCs: the main `DoABC2` plus, for debug compiles
/// (which skip the PostLink merge), every script's own `DoABC2` under its
/// unit name.
pub(crate) struct FrameAbcs {
    pub name: String,
    pub data: Vec<u8>,
    pub extra: Vec<(String, Vec<u8>)>,
}

impl FrameAbcs {
    pub(crate) fn stub(name: &str) -> Self {
        Self {
            name: name.to_string(),
            data: flex_linker::minimal_abc_bytes(),
            extra: Vec::new(),
        }
    }
}

/// Resolve one frame's named refs into exported ABCs: merged under
/// `frame_name` normally, unmerged per-script in debug mode or with
/// `-compiler.optimize=false` (the reference PostLink merge is skipped
/// entirely without the optimizer; the peephole gate in `merge_refs`
/// is the only other consumer of the flag).
pub(crate) fn frame_abcs(
    refs: Vec<(String, &[u8])>,
    debug: bool,
    optimize: bool,
    frame_name: &str,
    keep_metadata: &HashSet<String>,
) -> FrameAbcs {
    if refs.is_empty() {
        return FrameAbcs::stub(frame_name);
    }
    if debug || !optimize {
        let mut refs = refs.into_iter();
        if let Some((name, first)) = refs.next() {
            return FrameAbcs {
                name,
                data: first.to_vec(),
                extra: refs.map(|(n, b)| (n, b.to_vec())).collect(),
            };
        }
        return FrameAbcs::stub(frame_name);
    }
    let bytes: Vec<&[u8]> = refs.iter().map(|(_, b)| *b).collect();
    FrameAbcs {
        name: frame_name.to_string(),
        data: merge_refs(&bytes, debug, optimize, keep_metadata),
        extra: Vec::new(),
    }
}

/// Debug `DoABC2` name for a compiled unit: its first definition in
/// slash form (`mx/managers/SystemManager`), else the source stem.
pub(crate) fn unit_abc_name(unit: &flex_linker::LinkUnit) -> String {
    if let Some(def) = unit.definitions.first() {
        return def.replace(['.', ':'], "/");
    }
    let stem = unit.name.rsplit(['/', '\\']).next().unwrap_or(&unit.name);
    let stem = stem
        .strip_suffix(".as")
        .or_else(|| stem.strip_suffix(".mxml"))
        .unwrap_or(stem);
    stem.replace(['.', ':'], "/")
}

/// Merge each extra frame's claimed scripts (`None` = nothing new).
/// `frame_base` is the 1-based number of the first extra frame, so its
/// 0-based index for [`flex_linker::frame_abc_name`] is `frame_base - 1`.
pub(crate) fn merge_extra_frames(
    framework: &[FrameworkScript],
    claimed: &[Vec<usize>],
    debug: bool,
    optimize: bool,
    frame_base: usize,
    keep_metadata: &HashSet<String>,
) -> Vec<Option<FrameAbcs>> {
    let mut extra_out = Vec::with_capacity(claimed.len());
    for (index, indices) in claimed.iter().enumerate() {
        if indices.is_empty() {
            extra_out.push(None);
        } else {
            let refs: Vec<(String, &[u8])> = indices
                .iter()
                .map(|&index| {
                    (
                        framework[index].script_name.clone(),
                        framework[index].abc.as_slice(),
                    )
                })
                .collect();
            extra_out.push(Some(frame_abcs(
                refs,
                debug,
                optimize,
                &flex_linker::frame_abc_name(frame_base + index - 1),
                keep_metadata,
            )));
        }
    }
    extra_out
}

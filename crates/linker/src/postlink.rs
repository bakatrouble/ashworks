//! Post-link ABC merge (`flex2.tools.PostLink` + `flex2.linker.PostLink`).
//!
//! Java map:
//!
//! - `PostLink(debug, optimize)` ctor → [`AbcMergePostLink`]: `debug`
//!   keeps debugging artifacts (method names, `OP_debug*`, private
//!   namespace names), `optimize` selects the frame merge (one `DoABC2`
//!   per frame, named `frameN`, like `merge(f.doABCs, …, "frame" +
//!   (i + 1))`) versus the per-script re-encode (names kept, like the
//!   `else` loop over `f.doABCs`).
//! - `run(Movie)`: frame by frame (`ShowFrame` splits), like the
//!   `for (i …; i < frameSize; i++)` loop; a frame with no `DoABC2`s is
//!   left alone, and a frame that fails to merge is left alone too
//!   (mirrors `skipFrame` → `continue`).
//! - `PostLink.merge`: flag rule (`abcSize == 1` → keep the tag's flag,
//!   else lazy), `removeMetadata` + keep list, `disableDebugging` when
//!   `!debug`, peephole only when `optimize` (a gap — see `ash_abc_core::merge`).
//!
//! The hook implements the existing byte-level [`PostLink`] trait (runs
//! on the finished SWF bytes): parse, merge per frame, re-emit with the
//! same header/compression. Anything unparseable is passed through
//! unchanged — linking never fails because of this pass.

use std::collections::{HashMap, HashSet};

use crate::link::PostLink;

/// Post-link ABC merge pass (mirrors `flex2.tools.PostLink`).
#[derive(Debug, Clone)]
pub struct AbcMergePostLink {
    /// Keep debugging artifacts (`PostLink(debug, …)`).
    pub debug: bool,
    /// Merge each frame's `DoABC2`s into one `frameN` blob; when false,
    /// re-encode each `DoABC2` alone under its own name.
    pub optimize: bool,
    /// Metadata names surviving `removeMetadata`. The `Default`
    /// here is the big-5 set because this type mirrors the
    /// `PostLink(debug, optimize)` ctor (whose `as3metadata` field
    /// defaults to `StandardDefs.DefaultAS3Metadata`); the mxmlc
    /// movie path instead computes the FlexMovie union (user
    /// `-compiler.keep-as3-metadata` plus linked libraries' catalog
    /// lists) via [`crate::movie_keep_metadata`].
    pub keep_metadata: HashSet<String>,
}

impl Default for AbcMergePostLink {
    fn default() -> Self {
        Self {
            debug: false,
            optimize: true,
            keep_metadata: ash_abc_core::default_keep_metadata(),
        }
    }
}

impl AbcMergePostLink {
    #[must_use]
    pub fn new(debug: bool, optimize: bool, keep_metadata: HashSet<String>) -> Self {
        Self {
            debug,
            optimize,
            keep_metadata,
        }
    }

    fn merge_options(&self) -> ash_abc_core::MergeOptions {
        ash_abc_core::MergeOptions {
            debug: self.debug,
            keep_metadata: self.keep_metadata.clone(),
            // `PostLink.merge` runs the peephole only when `optimize` is on.
            peephole: self.optimize,
            jobs: 1,
        }
    }

    /// `PostLink.run(ConsoleApplication)` (`PostLink.java:68-89`):
    /// merge the console ABC list exactly like the movie frames —
    /// optimize merges every ABC into one (`abcList.clear();
    /// abcList.add(abc)`, `:689-690`), no-optimize re-encodes each
    /// ABC in place. A failed merge leaves the list untouched
    /// (`skipFrame`), mirroring the byte-level [`PostLink::run`].
    pub fn run_console_abcs(&self, abcs: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
        if abcs.is_empty() {
            return abcs;
        }
        let options = self.merge_options();
        if self.optimize {
            let refs: Vec<&[u8]> = abcs.iter().map(Vec::as_slice).collect();
            match ash_abc_core::merge_abcs(&refs, &options) {
                Ok(merged) => vec![merged],
                Err(_) => abcs,
            }
        } else {
            abcs.into_iter()
                .map(|abc| ash_abc_core::merge_abcs(&[abc.as_slice()], &options).unwrap_or(abc))
                .collect()
        }
    }
}

impl PostLink for AbcMergePostLink {
    fn name(&self) -> &'static str {
        "abc-merge"
    }

    fn run(&self, swf_bytes: &mut Vec<u8>) {
        if let Some(merged) = try_merge(swf_bytes, self) {
            *swf_bytes = merged;
        }
        // Otherwise leave the bytes unchanged (mirrors the reference
        // skipping a frame — or the whole movie — that fails to merge).
    }
}

/// Merge result for one frame: the replacement `DoABC2` (always exactly
/// one when the frame had any) plus the tag positions it replaces.
struct OwnedMerge {
    first_pos: usize,
    drop: Vec<usize>,
    flags: swf::DoAbc2Flag,
    name: String,
    data: Vec<u8>,
}

/// Split tag positions into frames at `ShowFrame` (frame 1 starts at
/// tag 0; anything after the last `ShowFrame` joins that frame).
fn frame_ranges(tags: &[swf::Tag<'_>]) -> Vec<Vec<usize>> {
    let mut frames: Vec<Vec<usize>> = vec![Vec::new()];
    for (i, tag) in tags.iter().enumerate() {
        #[expect(
            clippy::expect_used,
            reason = "frames starts non-empty and only grows in this loop"
        )]
        frames.last_mut().expect("at least one frame").push(i);
        if matches!(tag, swf::Tag::ShowFrame) {
            frames.push(Vec::new());
        }
    }
    if frames.last().is_some_and(Vec::is_empty) {
        frames.pop();
    }
    frames
}

/// Merge one frame's `DoABC2` payloads: a single `frameN` blob when
/// `optimize`, otherwise one re-encoded blob per script (names kept).
/// `None` when the frame holds no `DoABC2` or a merge fails.
fn merge_frame(
    doabc: &[(usize, &[u8])],
    tags: &[swf::Tag<'_>],
    frame_idx: usize,
    cfg: &AbcMergePostLink,
    options: &ash_abc_core::MergeOptions,
) -> Option<OwnedMerge> {
    if doabc.is_empty() {
        return None;
    }
    if cfg.optimize {
        let refs: Vec<&[u8]> = doabc.iter().map(|(_, data)| *data).collect();
        let merged_data = ash_abc_core::merge_abcs(&refs, options).ok()?;
        let flags = if doabc.len() == 1 {
            // `abcSize == 1` → keep the tag's flag.
            match &tags[doabc[0].0] {
                swf::Tag::DoAbc2(d) => d.flags,
                _ => swf::DoAbc2Flag::empty(),
            }
        } else {
            swf::DoAbc2Flag::LAZY_INITIALIZE
        };
        Some(OwnedMerge {
            first_pos: doabc[0].0,
            drop: doabc.iter().map(|(pos, _)| *pos).skip(1).collect(),
            flags,
            name: crate::movie::frame_abc_name(frame_idx),
            data: merged_data,
        })
    } else {
        None
    }
}

/// Parse → merge per frame → re-emit. `None` when the SWF cannot be
/// parsed or re-emitted (caller keeps the original bytes).
fn try_merge(swf_bytes: &[u8], cfg: &AbcMergePostLink) -> Option<Vec<u8>> {
    let buf = swf::decompress_swf(swf_bytes).ok()?;
    let movie = swf::parse_swf(&buf).ok()?;
    let options = cfg.merge_options();
    let frames = frame_ranges(&movie.tags);
    // Per frame: collect the `DoABC2` positions and merge their payloads.
    let mut merges: Vec<OwnedMerge> = Vec::new();
    for (frame_idx, positions) in frames.iter().enumerate() {
        let mut doabc: Vec<(usize, &[u8])> = Vec::new();
        for &pos in positions {
            if let swf::Tag::DoAbc2(d) = &movie.tags[pos] {
                doabc.push((pos, d.data));
            }
        }
        if cfg.optimize {
            if let Some(merged) = merge_frame(&doabc, &movie.tags, frame_idx, cfg, &options) {
                merges.push(merged);
            } else if !doabc.is_empty() {
                return None;
            }
        } else {
            // One-by-one re-encode under the original names (still
            // strips metadata/debugging like the reference).
            for (pos, data) in doabc {
                let merged_data = ash_abc_core::merge_abcs(&[data], &options).ok()?;
                let (flags, name) = match &movie.tags[pos] {
                    swf::Tag::DoAbc2(d) => (d.flags, d.name.to_string_lossy(swf::UTF_8)),
                    _ => (swf::DoAbc2Flag::empty(), String::new()),
                };
                merges.push(OwnedMerge {
                    first_pos: pos,
                    drop: Vec::new(),
                    flags,
                    name,
                    data: merged_data,
                });
            }
        }
    }
    if merges.is_empty() {
        return None;
    }
    // Rebuild the tag list: merged tags replace the first `DoABC2` of
    // their frame (the reference frame-export position), dropped
    // positions vanish, everything else is untouched.
    let mut by_first: HashMap<usize, usize> = HashMap::new();
    for (i, m) in merges.iter().enumerate() {
        by_first.insert(m.first_pos, i);
    }
    let dropped: HashSet<usize> = merges.iter().flat_map(|m| m.drop.iter().copied()).collect();
    let mut tags: Vec<swf::Tag<'_>> = Vec::with_capacity(movie.tags.len());
    for (i, tag) in movie.tags.into_iter().enumerate() {
        if dropped.contains(&i) {
            continue;
        }
        if let Some(&mi) = by_first.get(&i) {
            let m = &merges[mi];
            tags.push(swf::Tag::DoAbc2(swf::DoAbc2 {
                flags: m.flags,
                name: swf::SwfStr::from_utf8_str(&m.name),
                data: m.data.as_slice(),
            }));
        } else {
            tags.push(tag);
        }
    }
    let mut out = Vec::new();
    ash_swf::write::write_swf_java(movie.header.swf_header(), &tags, &mut out).ok()?;
    Some(out)
}

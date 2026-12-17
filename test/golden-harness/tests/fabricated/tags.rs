//! Fabricated-corpus tag tables and SWF tag parsing.
//!
//! The reference generators parse SWF tags by hand (`struct` + `zlib`) with
//! one of three code-to-name tables (as3/css-media/link-swc share the small
//! table; cli-config/mxml/mutation share the descriptive table). This module
//! transcribes those tables and walks our port's output the same way, so tag
//! sequences compare name-for-name. Decompression reuses the harness
//! [`golden_harness::inflate`] helper (CWS) and handles FWS inline.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

/// Which reference tag-name table an area fingerprints with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagTable {
    /// `as3/gen/compile_all.py` table (`FileAttributes`, `Tag65`, ...).
    As3,
    /// `css-media`/`link-swc` table (same family as [`TagTable::As3`] but
    /// with the fuller tag list).
    Css,
    /// `cli-config`/`mxml`/`mutation` table (`FileAttributes69`,
    /// `ProductInfo`, `Metadata`, ...).
    Mxml,
}

/// Our port's parsed SWF tag stream, mirroring the reference shapes:
/// `Tags` for a parsed stream, `Kind` for the single-entry non-SWF markers
/// (`NotSWF`, `Raw`, `BadZlib`, `ParseError`) whose sizes are unstable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagSeq {
    Tags(Vec<(String, u64)>),
    Kind(String),
}

/// Look up a tag code in the area's table, falling back to `Tag<code>`
/// exactly like the reference generators.
#[must_use]
pub fn tag_name(table: TagTable, code: u32) -> String {
    if let Some(name) = table_lookup(table, code) {
        return name.to_string();
    }
    format!("Tag{code}")
}

fn table_lookup(table: TagTable, code: u32) -> Option<&'static str> {
    match table {
        TagTable::As3 | TagTable::Css => lookup_compact(code),
        TagTable::Mxml => lookup_descriptive(code),
    }
}

/// as3/css-media/link-swc table (`FileAttributes`, `Tag65` fallback family).
fn lookup_compact(code: u32) -> Option<&'static str> {
    match code {
        0 => Some("End"),
        1 => Some("ShowFrame"),
        2 => Some("DefineShape"),
        4 => Some("PlaceObject"),
        5 => Some("RemoveObject"),
        6 => Some("DefineBits"),
        8 => Some("JPEGTables"),
        9 => Some("SetBackgroundColor"),
        11 => Some("DefineText"),
        12 => Some("DoAction"),
        14 => Some("DefineSound"),
        19 => Some("SoundStreamHead"),
        20 => Some("DefineBitsLossless"),
        21 => Some("DefineBitsJPEG2"),
        22 => Some("DefineShape2"),
        24 => Some("Protect"),
        26 => Some("PlaceObject2"),
        32 => Some("DefineShape3"),
        33 => Some("DefineText2"),
        34 => Some("DefineButton2"),
        35 => Some("DefineBitsJPEG3"),
        36 => Some("DefineBitsLossless2"),
        37 => Some("DefineEditText"),
        39 => Some("DefineSprite"),
        43 => Some("FrameLabel"),
        45 => Some("SoundStreamHead2"),
        46 => Some("DefineMorphShape"),
        48 => Some("DefineFontName"),
        56 => Some("ExportAssets"),
        57 => Some("ImportAssets"),
        59 => Some("DefineFontInfo"),
        60 => Some("DefineSoundV"),
        69 => Some("FileAttributes"),
        70 => Some("PlaceObject3"),
        71 => Some("ImportAssets2"),
        72 => Some("DoInitAction"),
        73 => Some("DefineVideoStream"),
        74 => Some("VideoFrame"),
        75 => Some("DefineFontInfo2"),
        76 => Some("DebugID"),
        77 => Some("EnableDebugger"),
        78 => Some("ScriptLimits"),
        79 => Some("SetTabIndex"),
        82 => Some("DoABC"),
        83 => Some("DefineShape4"),
        84 => Some("DefineMorphShape2"),
        86 => Some("SceneFrameData"),
        87 => Some("DefineBinaryData"),
        88 => Some("StartSound2"),
        91 => Some("DefineFont4"),
        _ => None,
    }
}

/// cli-config/mxml/mutation table (`FileAttributes69`, `ProductInfo`,
/// `Metadata` family).
fn lookup_descriptive(code: u32) -> Option<&'static str> {
    match code {
        0 => Some("End"),
        1 => Some("ShowFrame"),
        2 => Some("DefineShape"),
        4 => Some("PlaceObject"),
        5 => Some("RemoveObject"),
        6 => Some("DefineBits"),
        7 => Some("DefineButton"),
        8 => Some("JPEGTables"),
        9 => Some("SetBackgroundColor"),
        10 => Some("DefineFont"),
        11 => Some("DefineText"),
        12 => Some("DoAction"),
        13 => Some("DefineFontInfo"),
        14 => Some("DefineSound"),
        17 => Some("DefineButtonSound"),
        18 => Some("SoundStreamHead"),
        19 => Some("SoundStreamBlock"),
        20 => Some("DefineBitsLossless"),
        21 => Some("DefineBitsJPEG2"),
        22 => Some("DefineShape2"),
        24 => Some("Protect"),
        26 => Some("PlaceObject2"),
        28 => Some("RemoveObject2"),
        32 => Some("DefineShape3"),
        33 => Some("DefineText2"),
        34 => Some("DefineButton2"),
        35 => Some("DefineBitsJPEG3"),
        36 => Some("DefineBitsLossless2"),
        37 => Some("DefineEditText"),
        39 => Some("DefineSprite"),
        41 => Some("ProductInfo"),
        43 => Some("FrameLabel"),
        45 => Some("SoundStreamHead2"),
        46 => Some("DefineMorphShape"),
        48 => Some("FileAttributes"),
        49 => Some("PlaceObject3"),
        56 => Some("ExportAssets"),
        57 => Some("ImportAssets"),
        58 => Some("EnableDebugger"),
        59 => Some("DoInitAction"),
        60 => Some("DefineVideoStream"),
        61 => Some("VideoFrame"),
        62 => Some("DefineFontInfo2"),
        63 => Some("EnableDebugger2"),
        64 => Some("EnableDebugger2b"),
        65 => Some("ScriptLimits"),
        66 => Some("SetTabIndex"),
        69 => Some("FileAttributes69"),
        70 => Some("PlaceObject4"),
        71 => Some("ImportAssets2"),
        72 => Some("DoABC2?"),
        73 => Some("DefineFontAlignZones"),
        74 => Some("CSMTextSettings"),
        75 => Some("DefineFont3"),
        76 => Some("SymbolClass"),
        77 => Some("Metadata"),
        78 => Some("DefineScalingGrid"),
        82 => Some("DoABC"),
        83 => Some("DefineShape4"),
        84 => Some("DefineMorphShape2"),
        86 => Some("DefineSceneAndFrameLabelData"),
        87 => Some("DefineBinaryData"),
        88 => Some("DefineFontName"),
        89 => Some("StartSound2"),
        90 => Some("DefineBitsJPEG4"),
        91 => Some("DefineFont4"),
        _ => None,
    }
}

/// Parse SWF bytes into a tag sequence with the area's table.
///
/// Mirrors the reference walk (`swf_tags` in each area's `gen/common.py`):
/// anything that is not a zlib-compressed `CWS` stream is recorded as a
/// single `Raw` entry with the byte length (the reference records
/// `FileNotFoundError` as "no output" upstream of this function); bad
/// zlib is a single `BadZlib` entry. `FWS` is walked inline, `CWS` goes
/// through the harness inflate helper.
#[must_use]
pub fn parse_tags(raw: &[u8], table: TagTable) -> TagSeq {
    if raw.len() < 3 || raw[0] != b'C' || raw[1] != b'W' || raw[2] != b'S' {
        if raw.starts_with(b"FWS") {
            return parse_fws_tags(&raw[8.min(raw.len())..], table);
        }
        return TagSeq::Tags(vec![("Raw".to_string(), raw.len() as u64)]);
    }
    let body: Vec<u8> = match golden_harness::inflate::swf_uncompressed(raw) {
        Some(payload) => payload,
        None => return TagSeq::Tags(vec![("BadZlib".to_string(), raw.len() as u64)]),
    };
    parse_body_tags(&body, table)
}

/// Walk a decompressed SWF body (RECT skip, `u16le` header, long-form
/// length, stop after `End`); truncated bodies become `ParseError`.
fn parse_body_tags(body: &[u8], table: TagTable) -> TagSeq {
    if body.is_empty() {
        return TagSeq::Kind("ParseError".to_string());
    }
    let nbits = u32::from(body[0] >> 3);
    let rect_bytes = (5 + 4 * nbits).div_ceil(8);
    let mut pos = (rect_bytes + 4) as usize;
    let mut tags: Vec<(String, u64)> = Vec::new();
    while pos + 2 <= body.len() {
        let hdr = u16::from_le_bytes([body[pos], body[pos + 1]]);
        pos += 2;
        let code = u32::from(hdr >> 6);
        let mut length = u64::from(hdr & 0x3F);
        if length == 0x3F {
            if pos + 4 > body.len() {
                return TagSeq::Kind("ParseError".to_string());
            }
            length = u64::from(u32::from_le_bytes([
                body[pos],
                body[pos + 1],
                body[pos + 2],
                body[pos + 3],
            ]));
            pos += 4;
        }
        tags.push((tag_name(table, code), length));
        if code == 0 {
            break;
        }
        let advance = usize::try_from(length).unwrap_or(usize::MAX);
        pos += advance;
        if pos > body.len() {
            return TagSeq::Kind("ParseError".to_string());
        }
    }
    TagSeq::Tags(tags)
}

/// Walk an uncompressed `FWS` payload (header already stripped).
fn parse_fws_tags(payload: &[u8], table: TagTable) -> TagSeq {
    parse_body_tags(payload, table)
}

/// Sort each maximal consecutive run of `Define*` entries by
/// `(name, size)`: multiset canonical form. Character definition
/// order is not observable in a SWF (characters bind by id and
/// `SymbolClass`/`ExportAssets` by name), and producers now emit
/// definitions in declaration order rather than a Java hash walk
/// (phase-out batch 2; earlier allowlisted to the workdir-ordered
/// CSS-embed case `cm-v-embedcss-00`, whose blessed order varies
/// with the run root — see `runner::compare_tag_list`). Runs are
/// never merged across non-definition tags, and a missing/extra/
/// resized definition still diverges after sorting.
pub fn sort_definebits_runs(pairs: &mut [(String, Option<u64>)]) {
    let mut i = 0;
    while i < pairs.len() {
        if pairs[i].0.starts_with("Define") {
            let mut j = i + 1;
            while j < pairs.len() && pairs[j].0.starts_with("Define") {
                j += 1;
            }
            pairs[i..j].sort();
            i = j;
        } else {
            i += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::sort_definebits_runs;

    #[test]
    fn define_runs_sort_mixed_kinds_within_run_only() {
        // Declaration-order emission can permute mixed definition
        // kinds (binary data vs sprite, bitmaps interleaved with
        // shapes): within one consecutive `Define*` run the sorted
        // form must agree, while a run break keeps sides separate.
        let mut v: Vec<(String, Option<u64>)> = vec![
            ("DefineSprite".into(), Some(6)),
            ("DefineBinaryData".into(), Some(57)),
            ("DoABC".into(), Some(10)),
            ("DefineBinaryData".into(), Some(57)),
        ];
        sort_definebits_runs(&mut v);
        assert_eq!(
            v,
            vec![
                ("DefineBinaryData".to_string(), Some(57)),
                ("DefineSprite".to_string(), Some(6)),
                ("DoABC".to_string(), Some(10)),
                ("DefineBinaryData".to_string(), Some(57)),
            ]
        );
    }

    #[test]
    fn definebits_runs_sort_within_run_only() {
        let mut v: Vec<(String, Option<u64>)> = vec![
            ("DefineBitsLossless2".into(), Some(22)),
            ("DefineBitsJPEG2".into(), Some(635)),
            ("DefineBitsLossless2".into(), Some(19)),
            ("ExportAssets".into(), Some(472)),
            ("DefineBitsLossless2".into(), Some(9)),
        ];
        sort_definebits_runs(&mut v);
        assert_eq!(
            v,
            vec![
                ("DefineBitsJPEG2".to_string(), Some(635)),
                ("DefineBitsLossless2".to_string(), Some(19)),
                ("DefineBitsLossless2".to_string(), Some(22)),
                ("ExportAssets".to_string(), Some(472)),
                ("DefineBitsLossless2".to_string(), Some(9)),
            ]
        );
    }
}

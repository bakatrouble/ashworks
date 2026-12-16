//! Golden comparison rules: exit code exact, stdout/stderr/link-report
//! exact after [`normalize`]/[`canonicalize_link_report`], SWF compared
//! as decompressed payload after masking.

/// Every normalization the harness applies, with an id used by
/// `spec.json` notes and the integration matrix. Anything NOT listed here
/// is a hard mismatch — add new normalizations deliberately, with docs.
pub const ALLOWED_DIFFS: &[(&str, &str)] = &[
    (
        "PATHS",
        "absolute FLEX_HOME / workdir / workspace paths replaced with \
         <FLEX_HOME> / <WORKDIR> / <WORKSPACE>",
    ),
    (
        "LINK-MOD",
        "link-report `mod=\"<epoch-millis>\"` build stamps replaced with mod=\"<MOD>\" \
         (includes `now`-millis on generated sources and locale-subresource entries)",
    ),
    (
        "LINK-DEP-ORDER",
        "link-report `<def/>` / `<pre/>` / `<dep/>` / `<ext/>` / `<missing/>` \
         lines sorted within each maximal consecutive same-kind run, and whole \
         `<script>...</script>` blocks sorted by text; `DependencyWalker.dump` \
         emits every kind by iterating hash-backed collections \
         (DependencyWalker.java:307, DependencyWalker.java:311, \
         DependencyWalker.java:315, DependencyWalker.java:326, \
         DependencyWalker.java:334), so run order is not significant; line \
         content stays exact",
    ),
    (
        "FXG-TEXT-HASH",
        "FXG text-wrapper names `_Text<draw>` / `_Text_<draw>` masked to \
         _Text<HASH> in link-report names, and size/optimizedsize masked to \
         \"<SIZE>\" on script blocks containing <HASH> (digit-count \
         knock-on). Blessed draws are an unseeded Random.nextInt \
         (FlexFXG2SWFTranscoder.createUniqueName) — run-varying by \
         construction; the port now emits deterministic counters \
         (`_Text0`, `_Text1`, …), so the mask covers any digit run \
         length. Scoped to the literal _Text token at a name boundary: \
         deterministic embed/font content hashes stay sensitive",
    ),
    (
        "EMBED-MANGLED-HASH",
        "trailing `_<digits>` segment (at least six digits) of `_embed_css_` / `_embed_mxml_` carrier names masked to _<HASH> in link-report names, with \
         size/optimizedsize masked on script blocks containing <HASH> (the FXG-TEXT-HASH knock-on). `AtEmbed.createMangledName` appends \
         '_' + Math.abs(hash) (AtEmbed.java:395) over attrs.hashCode() xor the \
         resolved file hashCode (AtEmbed.java:358, AtEmbed.java:369) — absolute \
         resolved paths, bless-machine-specific by construction. Scoped to the literal `_embed_css_`/`_embed_mxml_` carriers and the final segment only: the \
         source/symbol stem and every non-embed name stay byte-exact. In SWF \
         payloads the same segment is zeroed length-preservingly on both sides \
         of the reference compare (see `swf::mask_embed_css_hash_digits`)",
    ),
    (
        "STDOUT-SIZE",
        "mxmlc `<file> (N bytes)` progress line size replaced with (SIZE bytes); \
         compressed SWF size wobbles by bytes between runs, asserted separately",
    ),
    (
        "SWF-DATE",
        "SWF metadata `<dc:date>...</dc:date>` compile date replaced with `<dc:date/>`, \
         plus per-case volatile ABC windows from spec.json zeroed. The volatile field is a \
         slow-varying multi-byte little-endian timestamp at a stable offset (3 bytes observed \
         varying; a 4th U32 byte likely varies on hour timescales, so each detected window is \
         margined to (start-1, len+3), e.g. (522,2) -> (521,5)). Discovered by 5x agreeing \
         compiles at bless time (cap 24 bytes, else the collector refuses the case)",
    ),
    (
        "RDF-ALT-ORDER",
        "`<rdf:li>` children inside each `<rdf:Alt>...</rdf:Alt>` block sorted \
         bytewise (length-preserving) in the SWF XMP mask. Java \
         `MetadataConfiguration.toString()` iterates `HashMap<String,String>` \
         entry sets for `localizedTitles`/`localizedDescriptions` \
         (`MetadataConfiguration.java:72-77`, `:88-94`), so `rdf:li` emission \
         order is nondeterministic across JVM runs/machines; XMP/RDF `Alt` is a \
         language alternative selected by `xml:lang`, not by position. \
         Comparison only; stored/fingerprinted bytes are not rewritten",
    ),
    (
        "LINE-ENDINGS",
        "CRLF normalized to LF; trailing whitespace per line stripped",
    ),
    (
        "PHASEOUT-ORDER",
        "stale blessed DoABC hash accepted when live unit contains permutable \
         registration runs (source-order CSS assignments, FlexInit calls, \
         pushstring arrays, string-pair object literals; phase-out batch 2) \
         and size delta fits \
         `|delta| <= 4*triples+16` (`doabc_phaseout_order_shape`). Structural \
         only, like ABC-DEBUG-PATH: fingerprints store no blessed bytes",
    ),
    (
        "FRAME-DOABC-ORDER",
        "DoABC units permuted within one frame segment compare as canonical-hash \
         multisets (producer declaration order; scripts bind by name, as in \
         SWC-MASKED-BODY's frame sort). Hashes unmatched inside a segment pair \
         by ascending tag size and must pass the ABC-DEBUG-PATH / PHASEOUT-ORDER \
         bridges; a unit moved across a ShowFrame boundary pairs only under \
         those same bridges, else the mismatch stays divergent (`abc_cmp` \
         frame fallback in the fabricated runner)",
    ),
    (
        "ABC-DEBUG-PATH",
        "ABC debug-file names: `BytecodeEmitter` reconstruction forms (`<dir>;;<file>` BytecodeEmitter.java:158-162; `<dir>;<relative>;<file>` :166-174) and plain absolutized source paths (absolute, at least two separators, no `;`/whitespace/control/`:` outside a drive prefix, basename ending `.as`/`.mxml`/`.fxg`): directory replaced with <WORKDIR> in the canonical ABC hash (`parity_mask`); dir is the compiling temp workdir. Reconstruction suffix (relative segments + basename) and plain-path basename stay exact — a plain live path hashes as `<WORKDIR>;;<basename>`, so units blessed in relative-reconstruction form keep diverging (bridge/rebless candidates) until the lead decides otherwise. Plain relative paths, basenames, and absolute paths without a source suffix stay byte-exact. Fabricated compare accepts a stale pre-mask hash only on one shared directory with a fitting size delta (`abc_cmp`)",
    ),
    (
        "SVG-SHAPE-SCALE",
        "DefineShape3 SVG glyph outlines (Batik/AWT, SVGTranscoder.java) at host-font scale equal fixture-scale iff topology/kinds/fill-line match and coordinates differ by one uniform scale + translation (`shape_cmp`/`sprite_cmp`). Fabricated size compare (no stored shape bytes) excuses only live shapes in that class (single solid fill, no strokes, axis-aligned, >=2 subpaths, one PlaceObject2)",
    ),
    (
        "SPRITE-PO3-ENCODING",
        "DefineSprite PlaceObject3 encodings equal modulo matrix/blend spelling: absent scale ≡ explicit identity (65536,65536) (Java `Matrix.setScale` always writes scale, Matrix.java:127; `TagEncoder.encodeMatrix`, TagEncoder.java:552-578) and blend byte 0 ≡ 1 (both Normal, BlendMode.java:26-45). Fabricated size compare (no stored sprite bytes) excuses a live sprite only when every placement is PlaceObject3 with character/matrix/blend flags only, blend byte in {0,1}, fully consumed, and re-encoding its decoded matrix at Java `minBits` widths (SwfEncoder.java:331-341) lands exactly on the stored blessed payload length (`sprite3_cmp::live_define_sprite3_java_len`). Anything else stays byte-exact",
    ),
    (
        "METADATA-DATE-SIZE",
        "Metadata (tag 77) size in the fabricated tag compare excused when the live payload is \
         RDF/XML with exactly one `<dc:date>` in MEDIUM-US form and the stored blessed size \
         equals the live size with the date re-rendered at the other MEDIUM width (11-char \
         `Jan 1, 1970` vs 12-char `Dec 17, 2026`). The reference stamps the bless-day wall \
         clock (`MetadataConfiguration.java:121` `DateFormat.getDateInstance().format(new \
         Date())`, emitted at `:124`); the port stamps the reproducible epoch (FLEX-8, \
         `flex_linker::movie::metadata_xml`), so the raw size flipped on the ambient \
         SOURCE_DATE_EPOCH day width. Comparator-only structural excuse like SVG-SHAPE-SCALE \
         (`swf::metadata_date_size_excused`): fingerprints store no blessed Metadata bytes, \
         and any other delta, non-MEDIUM date, or multi-date payload stays byte-exact",
    ),
    (
        "DEFINEFONT3-ENCODING",
        "DefineFont3 (tag 75) payloads equal modulo encoding spellings: the font name carries \
         its NUL terminator inside the length byte (`SwfEncoder.java:278-288` \
         `writeLengthString`), glyph shape headers use 2 fill bits (`TagEncoder.java:846-850` \
         `minBits(1, 0)` with caller counts `(1, 0)` at `:1196`; `SwfEncoder.minBits` \
         `SwfEncoder.java:331-345`), and layout bounds RECTs floor field width at 1 bit \
         (`Rect.java:66-70`). Fabricated size compare (no stored font bytes) excuses a live \
         font only when it decodes in the guard class (wide codes, no styles-redefining \
         records, fill indices fitting 2 bits, line index 0) and its Java-form re-encoded \
         length — name with NUL, Java shape/edge/move/rect widths — equals the stored \
         blessed size, multiset over all tag-75 payloads (`font3_cmp::live_define_font3_java_len`). \
         Anything else stays byte-exact",
    ),
    (
        "SWC-MASKED-BODY",
        "SWC `.swf` entries with a stored masked digest compare by decompressed masked-body hash instead of compressed size (`swf::masked_swf_digest`): ProductInfo date, EnableDebugger2 reserved u16 and `<dc:date>` masked tag-aware, DoABC by canonical hash (pool-order-free, debug paths masked), sorted by hash within a frame segment. Absent digest keeps size equality",
    ),
    (
        "BACKING-NAME-HASH",
        "generated `[Bindable]`/`[Managed]` backing-field names `_<digits><prop>` (whole ABC string-pool entry: `_`, 1-10 ASCII digits, no leading zero, then an identifier) mask the digit prefix to `_<HASH>` in the canonical ABC hash (`parity_mask::backing_name_split`); the property suffix stays exact. The reference prefixes backing fields with its own hash (GenerativeClassInfo.mangledPrefix, GenerativeClassInfo.java:450) and the port uses a stable Rust hash, so only the digits are incidental. Digit-less, leading-zero, empty-property, and non-whole-string matches stay byte-exact, as do different properties",
    ),
    (
        "ASSETS-SWF-SOURCE-HASH",
        "`_class_embed_css_Assets_swf_<digits>_` source-hash segment masked to \
         <HASH>; the digits are the Java hashCode of the bless machine's \
         absolute canonical path to Assets.swf and cannot be derived here",
    ),
];

/// Extra path roots to normalize, beyond FLEX_HOME/workspace/workdir.
#[derive(Debug, Default)]
pub struct NormRoots {
    pub flex_home: String,
    pub workdir: String,
    pub workspace: String,
}

/// Normalize volatile bytes in stdout/stderr/link-report before comparison:
/// absolute paths, link-report `mod` stamps, `(N bytes)` sizes, line endings.
#[must_use]
pub fn normalize(text: &str, roots: &NormRoots) -> String {
    let mut out = text.replace("\r\n", "\n");
    if !roots.flex_home.is_empty() {
        out = out.replace(roots.flex_home.as_str(), "<FLEX_HOME>");
    }
    if !roots.workdir.is_empty() {
        out = out.replace(roots.workdir.as_str(), "<WORKDIR>");
    }
    if !roots.workspace.is_empty() {
        out = out.replace(roots.workspace.as_str(), "<WORKSPACE>");
    }
    // link-report build stamps: mod="1510610797727" -> mod="<MOD>"
    out = mask_mod_attr(&out);
    // mxmlc progress: "Hello.swf (265767 bytes)" -> "Hello.swf (SIZE bytes)"
    out = mask_byte_count(&out);
    // CSS Embed("Assets.swf") class names: mask the machine-specific
    // source-path hash, leaving the symbol and its deterministic attrs hash.
    out = mask_assets_swf_source_hash(&out);
    // Per-line trailing whitespace; single trailing newline.
    let mut lines: Vec<&str> = Vec::new();
    for line in out.split('\n') {
        lines.push(line.trim_end());
    }
    let mut s = lines.join("\n");
    while s.ends_with("\n\n") {
        s.pop();
    }
    if !s.is_empty() && !s.ends_with('\n') {
        s.push('\n');
    }
    s
}

/// Canonicalize a link-report for comparison: [`normalize`], FXG
/// text-wrapper and `_embed_css_` mangled-hash masking
/// ([`mask_fxg_text_hashes`] / [`crate::parity_mask`], then
/// [`mask_script_sizes`] for the digit-count knock-on), then sorting
/// of each maximal run of consecutive same-kind element lines
/// (`<def>`/`<pre>`/`<dep>`/`<ext>`/`<missing>`), then sorting of
/// whole `<script>...</script>` blocks by text.
///
/// The reference emits every element kind's order and `<script>`
/// block order nondeterministically across JVM runs (bless-time
/// multi-compile showed run-to-run reorderings with byte-identical
/// content — hash-backed iteration inside the compiler, see
/// `LINK-DEP-ORDER`), so byte order is insignificant; sorting makes
/// the golden deterministic. Only whole-line elements of the exact
/// shape `<optional-ws><kind ... />` participate in run-sorting, and
/// only non-nested `<script>...</script>` spans in block-sorting —
/// anything else breaks the run / stays in place.
#[must_use]
pub fn canonicalize_link_report(text: &str, roots: &NormRoots) -> String {
    let normalized = normalize(text, roots);
    sort_script_blocks(&crate::parity_mask::sort_element_runs(
        &crate::parity_mask::mask_script_sizes(&crate::parity_mask::mask_embed_css_trailing_hash(
            &mask_fxg_text_hashes(&normalized),
        )),
    ))
}

/// Sort whole `<script>...</script>` spans (non-nested) by text, splicing
/// them back in document order positions.
fn sort_script_blocks(text: &str) -> String {
    const OPEN: &str = "<script";
    const CLOSE: &str = "</script>";
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while let Some(rel) = text[i..].find(OPEN) {
        let start = i + rel;
        // `<scripts>` (container) is not a block: require a boundary char.
        let after = text[start + OPEN.len()..].chars().next();
        if !matches!(after, Some(' ' | '>' | '\t' | '\n' | '\r')) {
            i = start + 1;
            continue;
        }
        let Some(end_rel) = text[start..].find(CLOSE) else {
            break;
        };
        let end = start + end_rel + CLOSE.len();
        spans.push((start, end));
        i = end;
    }
    if spans.len() < 2 {
        return text.to_string();
    }
    let mut blocks: Vec<&str> = spans.iter().map(|(s, e)| &text[*s..*e]).collect();
    blocks.sort_unstable();
    let mut out = String::with_capacity(text.len());
    let mut prev = 0;
    for ((s, e), b) in spans.iter().zip(blocks.iter()) {
        out.push_str(&text[prev..*s]);
        out.push_str(b);
        prev = *e;
    }
    out.push_str(&text[prev..]);
    out
}

fn mask_mod_attr(s: &str) -> String {
    // Minimal scanner for mod="<digits>".
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        // No-mtime sentinel for virtual (never-written) units: the
        // reference link report renders mod="-1" where the port renders
        // its no-file fallback 0; both are degenerate stamps.
        if s[i..].starts_with("mod=\"-1\"") {
            out.push_str("mod=\"<MOD>\"");
            i += "mod=\"-1\"".len();
            continue;
        }
        if s[i..].starts_with("mod=\"") {
            let mut j = i + 5;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 5 && j < bytes.len() && bytes[j] == b'"' {
                out.push_str("mod=\"<MOD>\"");
                i = j + 1;
                continue;
            }
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

fn mask_byte_count(s: &str) -> String {
    // Minimal scanner for "(<digits> bytes)".
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'(' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 1 && s[j..].starts_with(" bytes)") {
                out.push_str("(SIZE bytes)");
                i = j + " bytes)".len();
                continue;
            }
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

/// Mask only the source-path hash segment of CSS `Embed("Assets.swf")`
/// class names: `_class_embed_css_Assets_swf_<digits>_<symbol>_<hash>` becomes
/// `_class_embed_css_Assets_swf_<HASH>_<symbol>_<hash>` (symbol and trailing
/// attribute hash stay exact). The segment is `AtEmbed.java:210-213`
/// `createResolved`'s `"_" + transcoderSource.hashCode()` over the bless
/// machine's resolved absolute path, so it is not derivable here.
#[must_use]
pub fn mask_assets_swf_source_hash(s: &str) -> String {
    const PREFIX: &str = "_class_embed_css_Assets_swf_";
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find(PREFIX) {
        let after = &rest[at + PREFIX.len()..];
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 || after.as_bytes().get(digits) != Some(&b'_') {
            out.push_str(&rest[..at + PREFIX.len()]);
            rest = &rest[at + PREFIX.len()..];
            continue;
        }
        out.push_str(&rest[..at]);
        out.push_str(PREFIX);
        out.push_str("<HASH>");
        rest = &rest[at + PREFIX.len() + digits..];
    }
    out.push_str(rest);
    out
}

/// Mask FXG text-wrapper suffixes: `_Text<digits>` / `_Text_<digits>`
/// (any positive digit-run length) become `_Text<HASH>`. Blessed
/// names carry an unseeded-Random draw (`_Text<draw>`, mirrored by the
/// Python bless-side rule in `css-media/gen/common.py`
/// `mask_gen_names`, `_Text` alternative only — the
/// `__embed__font_` / `_class_embed_` alternatives are deliberately not
/// ported: those hashes are deterministic content hashes and must stay
/// sensitive); the port emits deterministic counters (`_Text0`, …), so
/// short digit runs mask too. The digit run must end at the same
/// terminator set as the Python lookahead `(?=\.as["']|["'.:\s,)])`;
/// `]`/end-of-text boundaries and double underscores stay unmasked.
fn mask_fxg_text_hashes(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < bytes.len() {
        if s[i..].starts_with("_Text") {
            let mut j = i + "_Text".len();
            if bytes.get(j) == Some(&b'_') {
                j += 1;
            }
            let digit_start = j;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > digit_start && fxg_text_boundary(&s[j..]) {
                out.push_str("_Text<HASH>");
                i = j;
                continue;
            }
        }
        let ch_len = s[i..].chars().next().map_or(1, char::len_utf8);
        out.push_str(&s[i..i + ch_len]);
        i += ch_len;
    }
    out
}

fn fxg_text_boundary(rest: &str) -> bool {
    // Python lookahead: \.as["'] (redundant given '.' below, kept explicit)
    // or one char of ["'.:\s,)] with \s = ASCII whitespace.
    if rest.starts_with(".as\"") || rest.starts_with(".as'") {
        return true;
    }
    matches!(
        rest.chars().next(),
        Some('"' | '\'' | '.' | ':' | ',' | ')' | ' ' | '\t' | '\n' | '\r' | '\u{b}' | '\u{c}')
    )
}

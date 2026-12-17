//! Catalog canonicalization for the fabricated comparator:
//! volatile-field masking plus intra-tag spacing
//! normalization (`canon_catalog`, twin of the Python
//! `link-swc/gen/common.py` `canon_catalog`), extracted from
//! `json.rs` so both files stay under the layout limit.

/// Normalize intra-tag catalog spacing (FLEX-32 genco
/// respell, user decision 2026-12-16): Java `CatalogWriter`
/// spellings — space before `=` in the declaration
/// (`encoding ="utf-8"`), trailing space before `>` on start
/// tags, multiple spaces before `/>` — collapse to the
/// genco-xml spaced form (no space before `=`/`>`, exactly one
/// before `/>`). Quote-aware: whitespace inside attribute
/// values is content and is preserved verbatim, as is
/// inter-element layout and attribute order. Mirrors the
/// Python `canon_catalog` twin (`_normalize_catalog_spacing`).
fn normalize_catalog_tag_spacing(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    let mut in_quote = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if in_quote {
            out.push(c);
            if c == '"' {
                in_quote = false;
            }
            i += 1;
            continue;
        }
        match c {
            '"' => {
                in_quote = true;
                out.push(c);
                i += 1;
            }
            '<' => {
                in_tag = true;
                out.push(c);
                i += 1;
            }
            '>' => {
                in_tag = false;
                out.push(c);
                i += 1;
            }
            ' ' | '\t' if in_tag => {
                let mut j = i;
                while j < chars.len() && (chars[j] == ' ' || chars[j] == '\t') {
                    j += 1;
                }
                if j < chars.len() && (chars[j] == '=' || chars[j] == '>') {
                    i = j; // drop spacing before `=` / `>`
                } else if j + 1 < chars.len() && chars[j] == '/' && chars[j + 1] == '>' {
                    out.push(' '); // exactly one space before `/>`
                    i = j;
                } else {
                    out.extend(&chars[i..j]);
                    i = j;
                }
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// Mask volatile catalog fields (`mod`/`signatureChecksum`/hex digest
/// `value`s), trim trailing spaces (Python `canon_catalog` twin).
#[must_use]
pub fn canon_catalog(text: &str) -> String {
    let mut out = normalize_catalog_tag_spacing(&text.replace("\r\n", "\n"));
    for (attr, mask, hex) in [
        ("mod=", "<MOD>", false),
        ("signatureChecksum=", "<SIG>", false),
        ("value=", "<DIGEST>", true),
    ] {
        let mut next = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(at) = rest.find(attr) {
            let after = at + attr.len();
            next.push_str(&rest[..after]);
            let tail = &rest[after..];
            let Some(stripped) = tail.strip_prefix('"') else {
                rest = tail;
                continue;
            };
            let Some(end) = stripped.find('"') else {
                rest = tail;
                continue;
            };
            let raw = &stripped[..end];
            // mod="-1" is the no-mtime sentinel (virtual units); it masks
            // like a digit stamp, mirroring the Python canon_catalog.
            let digits = (!raw.is_empty() && raw.chars().all(|c| c.is_ascii_digit()))
                || (attr == "mod=" && raw == "-1");
            let hexdigits = raw.len() >= 16 && raw.chars().all(|c| c.is_ascii_hexdigit());
            next.push('"');
            if if hex { hexdigits } else { digits } {
                next.push_str(mask);
            } else {
                next.push_str(raw);
            }
            next.push('"');
            rest = &stripped[end + 1..];
        }
        next.push_str(rest);
        out = next;
    }
    let lines: Vec<&str> = out.split('\n').map(str::trim_end).collect();
    let sorted = sort_element_runs(&lines);
    let mut canon = sorted.join("\n");
    canon.push('\n');
    canon
}

/// Element kinds whose sibling runs canonicalize order-free
/// (§5.1: element order in a parsed catalog is not observable;
/// membership/content stay exact).
const SORTABLE_KINDS: [&str; 8] = [
    "component",
    "library",
    "script",
    "dep",
    "def",
    "metadata",
    "digest",
    "file",
];

/// `(kind, indent, end_exclusive)` when line `i` opens a sortable
/// element block: a self-closing line, or a container block whose
/// matching close line sits at the same indent.
fn sortable_block<'a>(lines: &[&'a str], i: usize) -> Option<(&'a str, usize, usize)> {
    let line = lines[i];
    let indent = line.len() - line.trim_start_matches(' ').len();
    let trimmed = line.trim_start();
    if !trimmed.starts_with('<')
        || trimmed.starts_with("</")
        || trimmed.starts_with("<?")
        || trimmed.starts_with("<!")
    {
        return None;
    }
    let kind = trimmed[1..]
        .split(|c| c == ' ' || c == '>' || c == '/')
        .next()?;
    if !SORTABLE_KINDS.contains(&kind) {
        return None;
    }
    if trimmed.ends_with("/>") {
        return Some((kind, indent, i + 1));
    }
    let close = format!("</{kind}>");
    let open_nested = format!("<{kind} ");
    let open_nested_gt = format!("<{kind}>");
    let mut depth = 0usize;
    for (j, candidate) in lines.iter().enumerate().skip(i) {
        let text = candidate.trim_start();
        let cand_indent = candidate.len() - text.len();
        if text.starts_with(&open_nested) || text.starts_with(&open_nested_gt) {
            depth += 1;
        } else if text == close && cand_indent == indent {
            depth -= 1;
            if depth == 0 {
                return Some((kind, indent, j + 1));
            }
        }
    }
    None
}

/// Block text with interior runs sorted recursively (containers
/// such as `library`/`script` sort their children too).
fn sortable_block_text(lines: &[&str], start: usize, end: usize) -> String {
    if end - start <= 1 {
        return lines[start].to_string();
    }
    let inner = sort_element_runs(&lines[start + 1..end - 1]);
    let mut parts: Vec<&str> = vec![lines[start]];
    parts.extend(inner.iter().map(String::as_str));
    parts.push(lines[end - 1]);
    parts.join("\n")
}

/// Sort maximal consecutive same-kind, same-indent element runs
/// (block text, lexicographic). Everything else — container
/// boundaries, singleton elements, blank lines — stays in place,
/// so a missing, extra, or changed element still diverges.
fn sort_element_runs(lines: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut i = 0;
    while i < lines.len() {
        if let Some((kind, indent, end)) = sortable_block(lines, i) {
            let mut blocks = vec![sortable_block_text(lines, i, end)];
            let mut j = end;
            while j < lines.len() {
                let Some((next_kind, next_indent, next_end)) = sortable_block(lines, j) else {
                    break;
                };
                if next_kind != kind || next_indent != indent {
                    break;
                }
                blocks.push(sortable_block_text(lines, j, next_end));
                j = next_end;
            }
            if blocks.len() > 1 {
                blocks.sort();
            }
            out.extend(blocks);
            i = j;
        } else {
            out.push(lines[i].to_string());
            i += 1;
        }
    }
    out
}

/// `canon_catalog` plus `<script>`-block sorting (`catalog_scripts_sorted`).
#[must_use]
pub fn canon_catalog_sorted(text: &str) -> String {
    let canon = canon_catalog(text);
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while let Some(rel) = canon[i..].find("<script") {
        let start = i + rel;
        if !matches!(
            canon[start + 7..].chars().next(),
            Some(' ' | '>' | '\t' | '\n' | '\r')
        ) {
            i = start + 1;
            continue;
        }
        let Some(end_rel) = canon[start..].find("</script>") else {
            break;
        };
        let end = start + end_rel + 9;
        spans.push((start, end));
        i = end;
    }
    if spans.len() < 2 {
        return canon;
    }
    let mut blocks: Vec<&str> = spans.iter().map(|(s, e)| &canon[*s..*e]).collect();
    blocks.sort_unstable();
    let mut out = String::with_capacity(canon.len());
    let mut prev = 0;
    for ((start, end), block) in spans.iter().zip(blocks.iter()) {
        out.push_str(&canon[prev..*start]);
        out.push_str(block);
        prev = *end;
    }
    out.push_str(&canon[prev..]);
    out
}

#[cfg(test)]
mod tests {
    use super::{canon_catalog, canon_catalog_sorted};
    use golden_harness::sha256::sha256_hex;

    #[test]
    fn catalog_masks_match_the_reference_generator() {
        let text = "<?xml version=\"1.0\" encoding =\"utf-8\"?>\n<swc>\n  <script name=\"a/B\" mod=\"1797040452680\" signatureChecksum=\"3642302982\" >\n    <digest value=\"c4461d432ecdd298ffc0bb5d86938e81c07fbf810e47361f716053da28266c07\"   />\n  </script>\n</swc>\n";
        let canon = canon_catalog(text);
        // Sha tracks the Python reference generator twin
        // (`link-swc/gen/common.py` `canon_catalog`) on this
        // input; it moved with the FLEX-32 tag-spacing mask
        // (was 28c757b9… under the pre-respell spellings).
        assert_eq!(
            sha256_hex(canon.as_bytes()),
            "1e0379ef053bd52bfb23def8947bab5b37eeec5d4dc6a76ec83f5258069c7b9d"
        );
        assert!(canon_catalog("<script mod=\"-1\" >\n").contains("mod=\"<MOD>\""));
        let two = "<script name=\"b\">\n</script>\n<script name=\"a\">\n</script>\n";
        let swapped = "<script name=\"a\">\n</script>\n<script name=\"b\">\n</script>\n";
        let sorted_two = canon_catalog_sorted(two);
        assert_eq!(sorted_two, canon_catalog_sorted(swapped));
        assert_ne!(
            sorted_two,
            canon_catalog_sorted(&two.replace("\"a\"", "\"z\""))
        );
    }

    /// Element-run mask (§5.1): maximal same-kind sibling runs
    /// sort order-free at every level (components, files, and
    /// inside script/library blocks); content changes and
    /// cross-kind moves still diverge.
    #[test]
    fn catalog_element_runs_sort_order_free() {
        let a = "<swc>\n  <components>\n    <component className=\"p:B\" />\n    <component className=\"p:A\" />\n  </components>\n  <libraries>\n    <library path=\"library.swf\">\n      <script name=\"b/B\" mod=\"2\">\n        <def id=\"b:B\" />\n        <def id=\"a:A\" />\n        <dep id=\"x:X\" type=\"i\" />\n        <dep id=\"w:W\" type=\"i\" />\n      </script>\n      <script name=\"a/A\" mod=\"1\">\n        <def id=\"a:A\" />\n      </script>\n    </library>\n  </libraries>\n  <files>\n    <file path=\"b.txt\" mod=\"2\" />\n    <file path=\"a.txt\" mod=\"1\" />\n  </files>\n</swc>\n";
        let b = "<swc>\n  <components>\n    <component className=\"p:A\" />\n    <component className=\"p:B\" />\n  </components>\n  <libraries>\n    <library path=\"library.swf\">\n      <script name=\"a/A\" mod=\"1\">\n        <def id=\"a:A\" />\n      </script>\n      <script name=\"b/B\" mod=\"2\">\n        <def id=\"a:A\" />\n        <def id=\"b:B\" />\n        <dep id=\"w:W\" type=\"i\" />\n        <dep id=\"x:X\" type=\"i\" />\n      </script>\n    </library>\n  </libraries>\n  <files>\n    <file path=\"a.txt\" mod=\"1\" />\n    <file path=\"b.txt\" mod=\"2\" />\n  </files>\n</swc>\n";
        assert_eq!(canon_catalog(a), canon_catalog(b));
        assert_ne!(canon_catalog(a), canon_catalog(&b.replace("a:A", "a:Z")));
        assert_ne!(
            canon_catalog(a),
            canon_catalog(&b.replace("b.txt", "z.txt"))
        );
        // Cross-kind move (def after the dep run) is not a
        // same-kind run swap and still diverges.
        let moved = a.replace(
            "        <def id=\"b:B\" />\n        <def id=\"a:A\" />\n        <dep id=\"x:X\" type=\"i\" />\n",
            "        <def id=\"a:A\" />\n        <dep id=\"x:X\" type=\"i\" />\n        <def id=\"b:B\" />\n",
        );
        assert_ne!(canon_catalog(a), canon_catalog(&moved));
    }

    /// Tag-spacing mask (FLEX-32 genco respell): the Java
    /// `CatalogWriter` spellings (`encoding ="utf-8"`, trailing
    /// space before `>` on `<script>`, double/triple spaces
    /// before `/>`, trailing space after `/>`) normalize equal
    /// to the genco form, while any content difference (element
    /// text, attribute name/order/value) still differs.
    #[test]
    fn catalog_tag_spacing_quirks_normalize_equal() {
        let java = "<?xml version=\"1.0\" encoding =\"utf-8\"?>\n<swc xmlns=\"http://www.adobe.com/flash/swccatalog/9\">\n  <components>\n    <component className=\"p:C\" name=\"C\"  />\n  </components>\n  <libraries>\n    <library path=\"library.swf\">\n      <script name=\"p/First\" mod=\"123\" signatureChecksum=\"456\" >\n        <def id=\"p:First\" /> \n        <dep id=\"base:Type\" type=\"i\" /> \n      </script>\n      <digests>\n        <digest type=\"SHA-256\" signed=\"false\" value=\"cafebabe\"   />\n      </digests>\n    </library>\n  </libraries>\n</swc>\n";
        let genco = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<swc xmlns=\"http://www.adobe.com/flash/swccatalog/9\">\n  <components>\n    <component className=\"p:C\" name=\"C\" />\n  </components>\n  <libraries>\n    <library path=\"library.swf\">\n      <script name=\"p/First\" mod=\"123\" signatureChecksum=\"456\">\n        <def id=\"p:First\" />\n        <dep id=\"base:Type\" type=\"i\" />\n      </script>\n      <digests>\n        <digest type=\"SHA-256\" signed=\"false\" value=\"cafebabe\" />\n      </digests>\n    </library>\n  </libraries>\n</swc>\n";
        assert_eq!(canon_catalog(java), canon_catalog(genco));
        // Content differences still differ: renamed def, swapped
        // attribute order, and a changed attribute value.
        assert_ne!(
            canon_catalog(java),
            canon_catalog(&genco.replace("p:First", "p:Other"))
        );
        assert_ne!(
            canon_catalog(java),
            canon_catalog(&genco.replace("type=\"i\"", "type=\"s\""))
        );
        let swapped_attrs = genco.replace(
            "<dep id=\"base:Type\" type=\"i\" />",
            "<dep type=\"i\" id=\"base:Type\" />",
        );
        assert_ne!(canon_catalog(java), canon_catalog(&swapped_attrs));
        // Spaces inside attribute values are content, not
        // spacing: they must survive normalization untouched.
        let spaced_value = genco.replace("p:First", "p: First");
        assert_ne!(canon_catalog(java), canon_catalog(&spaced_value));
        assert!(canon_catalog(&spaced_value).contains("id=\"p: First\""));
    }
}

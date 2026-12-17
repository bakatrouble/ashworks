//! Catalog comparator mask for the live reference digest
//! comparisons: `mask_file_mods` plus intra-tag spacing
//! normalization and per-line trailing-space trim
//! (extracted from `fixtures.rs` for the layout limit).

/// Intra-tag catalog spacing normalization (twin of the
/// golden-harness `canon_catalog` tag-spacing mask): Java
/// `CatalogWriter` spellings (space before `=` in the
/// declaration, trailing space before `>`, multiple spaces
/// before `/>`) collapse to the genco-xml spaced form.
/// Quote-aware — spaces inside attribute values are content.
/// Attribute order is preserved, so content differences still
/// diverge.
#[must_use]
pub fn normalize_catalog_spacing(text: &str) -> String {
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
                    i = j;
                } else if j + 1 < chars.len() && chars[j] == '/' && chars[j + 1] == '>' {
                    out.push(' ');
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

/// Full catalog comparator mask for the live reference
/// comparisons: `mask_file_mods` plus tag-spacing
/// normalization, per-line trailing-space trim (the
/// pre-respell def/dep lines end `/> \n`), and element-run
/// sorting (§5.1 twin of the golden-harness sorter).
#[must_use]
pub fn mask_catalog(catalog: &str) -> String {
    let spaced = normalize_catalog_spacing(catalog);
    let masked = super::fixtures::mask_file_mods(&spaced);
    let lines: Vec<&str> = masked.split('\n').map(str::trim_end).collect();
    sort_element_runs(&lines).join("\n")
}

/// Element kinds whose sibling runs canonicalize order-free
/// (mirror of golden-harness `catalog_canon::SORTABLE_KINDS`).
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
    let open_sp = format!("<{kind} ");
    let open_gt = format!("<{kind}>");
    let mut depth = 0usize;
    for (j, candidate) in lines.iter().enumerate().skip(i) {
        let text = candidate.trim_start();
        let cand_indent = candidate.len() - text.len();
        if text.starts_with(&open_sp) || text.starts_with(&open_gt) {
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

/// Catalog mask (FLEX-32 genco respell): Java-spelled and
/// genco-spelled catalogs mask equal; a content change (here a
/// renamed def) still differs.
#[test]
fn mask_catalog_equates_spellings_but_not_content() {
    let java = "<?xml version=\"1.0\" encoding =\"utf-8\"?>\n<swc>\n      <script name=\"a/B\" mod=\"1\" >\n        <def id=\"a:B\" /> \n        <digest type=\"SHA-256\" signed=\"false\" value=\"aa\"   />\n      </script>\n    <file path=\"x.txt\" mod=\"1700000000000\" />\n</swc>\n";
    let genco = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<swc>\n      <script name=\"a/B\" mod=\"1\">\n        <def id=\"a:B\" />\n        <digest type=\"SHA-256\" signed=\"false\" value=\"aa\" />\n      </script>\n    <file path=\"x.txt\" mod=\"1700000000000\" />\n</swc>\n";
    assert_eq!(mask_catalog(java), mask_catalog(genco));
    assert_ne!(
        mask_catalog(java),
        mask_catalog(&genco.replace("a:B", "a:C"))
    );
    // Element order inside a run is masked (§5.1); a moved element
    // across kinds (def after digest) is not a same-kind run swap
    // and still differs.
    let reordered = genco.replace(
        "        <def id=\"a:B\" />\n        <digest type=\"SHA-256\" signed=\"false\" value=\"aa\" />\n",
        "        <digest type=\"SHA-256\" signed=\"false\" value=\"aa\" />\n        <def id=\"a:B\" />\n",
    );
    assert_ne!(mask_catalog(java), mask_catalog(&reordered));
}

#[test]
fn mask_catalog_sorts_same_kind_runs_but_not_content() {
    let a = "<swc>\n  <components>\n    <component className=\"p:B\" />\n    <component className=\"p:A\" />\n  </components>\n  <files>\n    <file path=\"b.txt\" mod=\"1\" />\n    <file path=\"a.txt\" mod=\"2\" />\n  </files>\n</swc>\n";
    let b = "<swc>\n  <components>\n    <component className=\"p:A\" />\n    <component className=\"p:B\" />\n  </components>\n  <files>\n    <file path=\"a.txt\" mod=\"2\" />\n    <file path=\"b.txt\" mod=\"1\" />\n  </files>\n</swc>\n";
    assert_eq!(mask_catalog(a), mask_catalog(b));
    assert_ne!(mask_catalog(a), mask_catalog(&b.replace("p:A", "p:Z")));
    assert_ne!(mask_catalog(a), mask_catalog(&b.replace("b.txt", "z.txt")));
}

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
/// normalization and per-line trailing-space trim (the
/// pre-respell def/dep lines end `/> \n`).
#[must_use]
pub fn mask_catalog(catalog: &str) -> String {
    let spaced = normalize_catalog_spacing(catalog);
    let masked = super::fixtures::mask_file_mods(&spaced);
    masked
        .split('\n')
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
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
}

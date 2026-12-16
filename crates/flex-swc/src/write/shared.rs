//! Shared `catalog.xml` emission primitives for the two
//! builders (`catalog::render` fresh-compile and
//! `render::render_export_catalog` re-export), extracted in
//! FLEX-32 follow-up 2. Every helper reproduces the exact
//! bytes both builders produced before the extraction —
//! attribute trailing spaces, `" /> \n"` def/dep lines, the
//! digest line's three spaces before `/>`, raw unescaped
//! interpolation — pinned by the byte-exact tests in
//! `tests/unit/catalog_writer.rs` / `export.rs` (see
//! `docs/workflow/swc-gencode.md`). Orchestration that
//! legitimately differs (element ordering, feature/component
//! conditions, component attribute sets) stays with the
//! callers.

/// One attribute: `name="value" ` (trailing space included —
/// the following close/open spelling relies on it).
pub(super) fn attr(out: &mut String, name: &str, value: &str) {
    out.push_str(name);
    out.push_str("=\"");
    out.push_str(value);
    out.push_str("\" ");
}

/// XML declaration + `<swc>` root open (identical in both
/// builders, including the `encoding ="utf-8"` spacing).
pub(super) fn push_header(out: &mut String) {
    out.push_str("<?xml version=\"1.0\" encoding =\"utf-8\"?>\n");
    out.push_str("<swc xmlns=\"http://www.adobe.com/flash/swccatalog/9\">\n");
}

/// `<versions>` block; the flex `minimumSupportedVersion` is
/// the only caller-varying value (`"3.0.0"` fresh-compile,
/// the catalog's recorded minimum or `"null"` on re-export).
pub(super) fn push_versions(out: &mut String, minimum: &str) {
    out.push_str("  <versions>\n");
    out.push_str("    <swc ");
    attr(out, "version", "1.2");
    out.push_str("/>\n");
    out.push_str("    <flex ");
    attr(out, "version", "4.16.1");
    attr(out, "build", "20171115");
    attr(out, "minimumSupportedVersion", minimum);
    out.push_str("/>\n");
    out.push_str("  </versions>\n");
}

/// Feature bits for [`push_features`], in `CatalogWriter`
/// emission order.
pub(super) const F_DEBUG: u8 = 1 << 0;
pub(super) const F_SCRIPT_DEPS: u8 = 1 << 1;
pub(super) const F_EXTERNAL_DEPS: u8 = 1 << 2;
pub(super) const F_COMPONENTS: u8 = 1 << 3;
pub(super) const F_FILES: u8 = 1 << 4;

/// `<features>` block in `CatalogWriter` order; callers pass
/// the conditions their path computes (the fresh-compile
/// builder never sets debug/external-deps).
pub(super) fn push_features(out: &mut String, flags: u8) {
    out.push_str("  <features>\n");
    for (bit, name) in [
        (F_DEBUG, "feature-debug"),
        (F_SCRIPT_DEPS, "feature-script-deps"),
        (F_EXTERNAL_DEPS, "feature-external-deps"),
        (F_COMPONENTS, "feature-components"),
        (F_FILES, "feature-files"),
    ] {
        if flags & bit != 0 {
            out.push_str("    <");
            out.push_str(name);
            out.push_str(" />\n");
        }
    }
    out.push_str("  </features>\n");
}

/// `<library path="…">` open line (no trailing-space attr
/// form; both builders wrote this inline identically).
pub(super) fn library_open(out: &mut String, path: &str) {
    out.push_str("    <library path=\"");
    out.push_str(path);
    out.push_str("\">\n");
}

/// `<script name mod signatureChecksum?>` open line; the
/// optional checksum is omitted when unset (both builders).
pub(super) fn script_open(out: &mut String, name: &str, modtime: i64, signature: Option<i64>) {
    out.push_str("      <script ");
    attr(out, "name", name);
    attr(out, "mod", &modtime.to_string());
    if let Some(sig) = signature {
        attr(out, "signatureChecksum", &sig.to_string());
    }
    out.push_str(">\n");
}

/// `<def id="…" /> ` line (space before `/>`, trailing space).
pub(super) fn def_line(out: &mut String, id: &str) {
    out.push_str("        <def id=\"");
    out.push_str(id);
    out.push_str("\" /> \n");
}

/// `<dep id="…" type="…" /> ` line (space before `/>`,
/// trailing space; the export builder passes `"null"` for a
/// typeless dep, the fresh builder the recorded kind).
pub(super) fn dep_line(out: &mut String, id: &str, ty: &str) {
    out.push_str("        <dep id=\"");
    out.push_str(id);
    out.push_str("\" type=\"");
    out.push_str(ty);
    out.push_str("\" /> \n");
}

/// `<metadata name="…" />` line; the `attr` trailing space is
/// the space before `/>`.
pub(super) fn metadata_line(out: &mut String, name: &str) {
    out.push_str("        <metadata ");
    attr(out, "name", name);
    out.push_str("/>\n");
}

/// `<digest type signed value …/>` line: the `attr` trailing
/// space plus the two-space close gives three spaces before
/// `/>`, exactly as both builders spelled it.
pub(super) fn digest_line(out: &mut String, ty: &str, signed: &str, value: &str) {
    out.push_str("        <digest ");
    attr(out, "type", ty);
    attr(out, "signed", signed);
    attr(out, "value", value);
    out.push_str("  />\n");
}

/// `<file path="…" mod="…" />` line (the `attr` trailing space
/// is the space before `/>`).
pub(super) fn file_line(out: &mut String, path: &str, modtime: i64) {
    out.push_str("    <file ");
    attr(out, "path", path);
    attr(out, "mod", &modtime.to_string());
    out.push_str("/>\n");
}

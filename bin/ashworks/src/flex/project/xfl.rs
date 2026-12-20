//! XFL target recognition for the project layer: mirrors the
//! pipeline producer's detection rule so an explicit
//! `kind = "xfl"` declaration fails at this layer with its
//! own diagnostic instead of a pipeline file-type error.

use std::path::Path;

/// Whether a resolved `main` names an XFL package: `.xfl`/
/// `.fla` archive (extension, case-insensitive) or a loose
/// directory carrying `DOMDocument.xml`.
pub(crate) fn is_xfl_main(main: &str) -> bool {
    let path = Path::new(main);
    match path.extension().and_then(|ext| ext.to_str()) {
        Some(ext) if ext.eq_ignore_ascii_case("xfl") || ext.eq_ignore_ascii_case("fla") => true,
        _ => path.is_dir() && path.join("DOMDocument.xml").is_file(),
    }
}

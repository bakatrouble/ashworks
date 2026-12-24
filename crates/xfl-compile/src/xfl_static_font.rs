//! Shared XFL font lookup and HTML run-format helpers.
use usvg::fontdb::{Family, Query, Stretch, Style, Weight};

/// Raw font bytes: Flash generics resolve via fontdb generic
/// families (`FLEX_SYSTEM_FONT_DIRS` honored) with common family
/// names as fallback; named faces match case-insensitively.
pub(crate) fn resolve_font_bytes(face: &str, bold: bool, italic: bool) -> Option<Vec<u8>> {
    if !matches!(face, "_sans" | "_serif" | "_typewriter") {
        return ash_media::font::find_system_font(face, bold, italic).map(|hit| hit.bytes);
    }
    let dirs: Vec<std::path::PathBuf> = match std::env::var("FLEX_SYSTEM_FONT_DIRS") {
        Ok(dirs) if !dirs.is_empty() => dirs
            .split(':')
            .filter(|d| !d.is_empty())
            .map(std::path::PathBuf::from)
            .collect(),
        _ => Vec::new(),
    };
    let mut db = usvg::fontdb::Database::new();
    if dirs.is_empty() {
        db.load_system_fonts();
    } else {
        for dir in &dirs {
            db.load_fonts_dir(dir);
        }
    }
    let family = match face {
        "_serif" => Family::Serif,
        "_typewriter" => Family::Monospace,
        _ => Family::SansSerif,
    };
    let id = db.query(&Query {
        families: &[family],
        weight: if bold { Weight::BOLD } else { Weight::NORMAL },
        stretch: Stretch::Normal,
        style: if italic { Style::Italic } else { Style::Normal },
    });
    if let Some(bytes) = id.and_then(|id| face_bytes(&db, id)) {
        return Some(bytes);
    }
    let candidates: &[&str] = match face {
        "_serif" => &[
            "Times New Roman",
            "DejaVu Serif",
            "Liberation Serif",
            "Noto Serif",
        ],
        "_typewriter" => &[
            "Courier New",
            "DejaVu Sans Mono",
            "Liberation Mono",
            "Noto Sans Mono",
        ],
        _ => &[
            "Arial",
            "DejaVu Sans",
            "Liberation Sans",
            "Noto Sans",
            "Helvetica",
        ],
    };
    candidates
        .iter()
        .find_map(|c| ash_media::font::find_system_font_in(&dirs, c, bold, italic).map(|h| h.bytes))
}
/// Font file bytes for one face in `db` (mirrors `find_system_font_in`).
fn face_bytes(db: &usvg::fontdb::Database, id: usvg::fontdb::ID) -> Option<Vec<u8>> {
    match &db.face(id)?.source {
        usvg::fontdb::Source::Binary(data) | usvg::fontdb::Source::SharedFile(_, data) => {
            Some(data.as_ref().as_ref().to_vec())
        }
        usvg::fontdb::Source::File(path) => std::fs::read(path).ok(),
    }
}
pub(crate) fn run_flag(run: &ash_xfl::TextRun, name: &str) -> bool {
    run.raw_attrs.get(name).is_some_and(|v| v == "true")
}
/// Validated dynamic-text paragraph alignment (XSD enum;
/// absent = left; unknown values gate, as static).
pub(crate) fn dynamic_align(run: &ash_xfl::TextRun) -> Option<&'static str> {
    match run.alignment.as_deref() {
        None | Some("left") => Some("left"),
        Some("center") => Some("center"),
        Some("right") => Some("right"),
        Some("justify") => Some("justify"),
        _ => None,
    }
}
/// Points formatting for HTML attrs (integers bare).
pub(crate) fn fmt_points(value: f64) -> String {
    if value.fract() == 0.0 {
        let clamped = value.clamp(f64::from(i32::MIN), f64::from(i32::MAX));
        format!("{clamped:.0}")
    } else {
        format!("{value}")
    }
}
/// `<textformat>` attributes for a run's nonzero
/// indent/leftMargin/rightMargin raw attrs (points;
/// TLF TextFieldHtmlExporter form, LTR mapping:
/// leftmargin/rightmargin/indent). Empty when all
/// zero/absent; malformed or non-finite gates.
pub(crate) fn textformat_attrs(run: &ash_xfl::TextRun) -> Option<Vec<(String, String)>> {
    let margin = |name: &str| -> Option<f64> {
        match run.raw_attrs.get(name) {
            None => Some(0.0),
            Some(raw) => raw.trim().parse::<f64>().ok().filter(|v| v.is_finite()),
        }
    };
    let margins = [
        ("leftmargin", margin("leftMargin")?),
        ("rightmargin", margin("rightMargin")?),
        ("indent", margin("indent")?),
    ];
    Some(
        margins
            .into_iter()
            .filter(|(_, value)| *value != 0.0)
            .map(|(name, value)| (name.to_string(), fmt_points(value)))
            .collect(),
    )
}

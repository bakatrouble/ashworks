//! Per-tag key fields for dump/diff, plus the volatile-field
//! canonicalization shared with the known-divergences allow-list
//! (`flex-linker` A1/A2): `Metadata` `<dc:date>`, `ProductInfo`
//! build/date, `DebugId`, and the `EnableDebugger` uuid/password
//! string. Canonical payloads keep their length except where the
//! `<dc:date>` element is replaced by a fixed marker.

use std::fmt::Write as _;

use swf::{PlaceObjectAction, Tag, TagCode, UTF_8};

fn field(fields: &mut Vec<(String, String)>, key: &str, value: String) {
    fields.push((key.to_owned(), value));
}

fn rect_text(r: &swf::Rectangle<swf::Twips>) -> String {
    format!(
        "({},{}),({},{})",
        r.x_min.get(),
        r.y_min.get(),
        r.x_max.get(),
        r.y_max.get()
    )
}

fn assets_text(items: &[(u16, String)]) -> String {
    items
        .iter()
        .map(|(id, name)| format!("{id}={name}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// Key payload fields for one parsed tag: `(detail, fields)`.
/// `detail` is the compact one-line summary used in text dumps;
/// `fields` carries the same facts as ordered key/value pairs for
/// JSON output and first-divergence field pinpointing.
#[must_use]
pub fn tag_detail(tag: &Tag<'_>) -> (String, Vec<(String, String)>) {
    let mut fields: Vec<(String, String)> = Vec::new();
    let detail = match tag {
        Tag::DefineShape(shape) => {
            field(&mut fields, "id", shape.id.to_string());
            field(&mut fields, "version", shape.version.to_string());
            field(&mut fields, "bounds", rect_text(&shape.shape_bounds));
            field(&mut fields, "edge_bounds", rect_text(&shape.edge_bounds));
            field(
                &mut fields,
                "fill_styles",
                shape.styles.fill_styles.len().to_string(),
            );
            field(
                &mut fields,
                "line_styles",
                shape.styles.line_styles.len().to_string(),
            );
            field(&mut fields, "records", shape.shape.len().to_string());
            format!(
                "id={} v{} bounds={} fills={} lines={} records={}",
                shape.id,
                shape.version,
                rect_text(&shape.shape_bounds),
                shape.styles.fill_styles.len(),
                shape.styles.line_styles.len(),
                shape.shape.len()
            )
        }
        Tag::DefineSprite(sprite) => {
            field(&mut fields, "id", sprite.id.to_string());
            field(&mut fields, "num_frames", sprite.num_frames.to_string());
            field(&mut fields, "tags", sprite.tags.len().to_string());
            format!(
                "id={} frames={} tags={}",
                sprite.id,
                sprite.num_frames,
                sprite.tags.len()
            )
        }
        Tag::DefineBitsLossless(bits) => {
            field(&mut fields, "id", bits.id.to_string());
            field(&mut fields, "version", bits.version.to_string());
            field(&mut fields, "format", format!("{:?}", bits.format));
            field(&mut fields, "width", bits.width.to_string());
            field(&mut fields, "height", bits.height.to_string());
            field(&mut fields, "data_len", bits.data.len().to_string());
            format!(
                "id={} v{} {:?} {}x{} data_len={}",
                bits.id,
                bits.version,
                bits.format,
                bits.width,
                bits.height,
                bits.data.len()
            )
        }
        Tag::DoAbc2(abc) => {
            let name = abc.name.to_string_lossy(UTF_8);
            let lazy = abc.flags.contains(swf::DoAbc2Flag::LAZY_INITIALIZE);
            field(&mut fields, "name", name.clone());
            field(&mut fields, "flags", abc.flags.bits().to_string());
            field(&mut fields, "lazy", lazy.to_string());
            field(&mut fields, "data_len", abc.data.len().to_string());
            format!(
                "name={name} flags={} lazy={lazy} data_len={}",
                abc.flags.bits(),
                abc.data.len()
            )
        }
        Tag::DoAbc(data) => {
            field(&mut fields, "data_len", data.len().to_string());
            format!("data_len={}", data.len())
        }
        Tag::PlaceObject(place) => place_detail(place, &mut fields),
        Tag::ExportAssets(assets) => {
            let items: Vec<(u16, String)> = assets
                .iter()
                .map(|a| (a.id, a.name.to_string_lossy(UTF_8)))
                .collect();
            field(&mut fields, "count", items.len().to_string());
            field(&mut fields, "assets", assets_text(&items));
            format!("count={} {}", items.len(), assets_text(&items))
        }
        Tag::SymbolClass(links) => {
            let items: Vec<(u16, String)> = links
                .iter()
                .map(|a| (a.id, a.class_name.to_string_lossy(UTF_8)))
                .collect();
            field(&mut fields, "count", items.len().to_string());
            field(&mut fields, "symbols", assets_text(&items));
            format!("count={} {}", items.len(), assets_text(&items))
        }
        _ => other_detail(tag, &mut fields),
    };
    (detail, fields)
}

fn place_detail(place: &swf::PlaceObject<'_>, fields: &mut Vec<(String, String)>) -> String {
    let (action, character) = match place.action {
        PlaceObjectAction::Place(id) => ("place", Some(id)),
        PlaceObjectAction::Modify => ("modify", None),
        PlaceObjectAction::Replace(id) => ("replace", Some(id)),
        PlaceObjectAction::None => ("none", None),
    };
    field(fields, "version", place.version.to_string());
    field(fields, "action", action.to_owned());
    if let Some(id) = character {
        field(fields, "character_id", id.to_string());
    }
    field(fields, "depth", place.depth.to_string());
    field(fields, "has_matrix", place.matrix.is_some().to_string());
    field(
        fields,
        "has_color_transform",
        place.color_transform.is_some().to_string(),
    );
    field(fields, "has_ratio", place.ratio.is_some().to_string());
    if let Some(name) = place.name {
        field(fields, "name", name.to_string_lossy(UTF_8));
    }
    if let Some(name) = place.class_name {
        field(fields, "class_name", name.to_string_lossy(UTF_8));
    }
    if let Some(depth) = place.clip_depth {
        field(fields, "clip_depth", depth.to_string());
    }
    field(fields, "has_image", place.has_image.to_string());
    format!(
        "v{} {action} char={} depth={} matrix={} cxform={} ratio={} name={} class={} clip_depth={}",
        place.version,
        character.map_or_else(|| "-".to_owned(), |id| id.to_string()),
        place.depth,
        place.matrix.is_some(),
        place.color_transform.is_some(),
        place.ratio.is_some(),
        place
            .name
            .map_or_else(|| "-".to_owned(), |n| n.to_string_lossy(UTF_8)),
        place
            .class_name
            .map_or_else(|| "-".to_owned(), |n| n.to_string_lossy(UTF_8)),
        place
            .clip_depth
            .map_or_else(|| "-".to_owned(), |d| d.to_string()),
    )
}

fn other_detail(tag: &Tag<'_>, fields: &mut Vec<(String, String)>) -> String {
    match tag {
        Tag::ProductInfo(p) => {
            field(fields, "product_id", p.product_id.to_string());
            field(fields, "edition", p.edition.to_string());
            field(fields, "major_version", p.major_version.to_string());
            field(fields, "minor_version", p.minor_version.to_string());
            field(fields, "build_number", p.build_number.to_string());
            field(fields, "compilation_date", p.compilation_date.to_string());
            format!(
                "product={} edition={} v{}.{} build={} date={}",
                p.product_id,
                p.edition,
                p.major_version,
                p.minor_version,
                p.build_number,
                p.compilation_date
            )
        }
        Tag::Metadata(xml) => {
            let text = xml.to_string_lossy(UTF_8);
            field(fields, "xml_len", text.len().to_string());
            format!("xml_len={}", text.len())
        }
        Tag::DebugId(id) => {
            let mut hex = String::new();
            for byte in id {
                let _ = write!(hex, "{byte:02x}");
            }
            field(fields, "debug_id", hex);
            "debug_id=<masked in diff>".to_owned()
        }
        Tag::FileAttributes(flags) => {
            field(fields, "flags", flags.bits().to_string());
            format!("flags=0x{:x}", flags.bits())
        }
        Tag::SetBackgroundColor(color) => {
            field(
                fields,
                "color",
                format!("#{:02X}{:02X}{:02X}", color.r, color.g, color.b),
            );
            format!("color=#{:02X}{:02X}{:02X}", color.r, color.g, color.b)
        }
        Tag::FrameLabel(label) => {
            let text = label.label.to_string_lossy(UTF_8);
            field(fields, "label", text.clone());
            format!("label={text}")
        }
        Tag::ScriptLimits {
            max_recursion_depth,
            timeout_in_seconds,
        } => {
            field(
                fields,
                "max_recursion_depth",
                max_recursion_depth.to_string(),
            );
            field(fields, "timeout_in_seconds", timeout_in_seconds.to_string());
            format!("max_recursion={max_recursion_depth} timeout={timeout_in_seconds}")
        }
        Tag::EnableDebugger(text) => {
            field(fields, "len", text.len().to_string());
            "len=<masked in diff>".to_owned()
        }
        _ => String::new(),
    }
}

/// Replace `<dc:date>...</dc:date>` spans with a fixed marker (bytes).
#[must_use]
pub fn mask_metadata_date(payload: &[u8]) -> Vec<u8> {
    const OPEN: &[u8] = b"<dc:date>";
    const CLOSE: &[u8] = b"</dc:date>";
    const MARKER: &[u8] = b"<dc:date>MASKED</dc:date>";
    let mut out = Vec::with_capacity(payload.len());
    let mut i = 0usize;
    while i < payload.len() {
        if payload[i..].starts_with(OPEN) {
            if let Some(rel) = find_subslice(&payload[i + OPEN.len()..], CLOSE) {
                out.extend_from_slice(MARKER);
                i += OPEN.len() + rel + CLOSE.len();
                continue;
            }
        }
        out.push(payload[i]);
        i += 1;
    }
    out
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// Volatile-field keys skipped when pinpointing a differing field.
pub const VOLATILE_FIELD_KEYS: &[&str] = &["build_number", "compilation_date", "debug_id"];

/// Canonical payload for diffing: raw tag payload with volatile
/// fields masked. Length is preserved except for `Metadata`, where
/// the date element is replaced by a fixed-length marker.
#[must_use]
pub fn canonical_payload(code: u16, raw: &[u8]) -> Vec<u8> {
    match TagCode::from_u16(code) {
        Some(TagCode::ProductInfo) => {
            let mut out = raw.to_vec();
            // product_id u32, edition u32, major u8, minor u8,
            // build u64, compilation_date u64 (26-byte payload).
            for slot in out.iter_mut().skip(10).take(16) {
                *slot = 0;
            }
            out
        }
        Some(TagCode::Metadata) => mask_metadata_date(raw),
        Some(TagCode::DebugId | TagCode::EnableDebugger | TagCode::EnableDebugger2) => {
            vec![0u8; raw.len()]
        }
        _ => raw.to_vec(),
    }
}

/// Tag name for a numeric code (writer-side spelling via `TagCode`).
#[must_use]
pub fn code_name(code: u16) -> String {
    swf::TagCode::format(code)
}

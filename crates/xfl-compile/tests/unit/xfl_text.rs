//! Text lowering tests (`flex_xfl_compile::xfl_sprite` text path):
//! generic- and named-device-face dynamic text -> empty
//! `DefineFont3` + `DefineEditText`; static text ->
//! `DefineText2` (see `xfl_static_text`); multi-run rich
//! dynamic text and unevidenced dynamic forms gate precisely.

use super::xfl::{frame_with, layer_with, shape_element, symbol_with, timeline_with};

pub(super) fn text_element(
    dynamic: bool,
    characters: &str,
    face: &str,
    width: f64,
    height: f64,
) -> flex_xfl::TimelineElement {
    let mut element = shape_element(flex_xfl::ShapeInterior::default());
    element.kind = flex_xfl::ElementKind::Text;
    element.shape = None;
    element.name = Some("txt".to_string());
    element.matrix = Some(flex_xfl::Matrix2d::default());
    element.raw_attrs = [
        ("isSelectable".to_string(), "false".to_string()),
        ("lineType".to_string(), "multiline".to_string()),
    ]
    .into();
    element.text = Some(flex_xfl::TextData {
        dynamic,
        input: false,
        width,
        height,
        runs: vec![flex_xfl::TextRun {
            characters: characters.to_string(),
            face: Some(face.to_string()),
            size: None,
            bitmap_size: Some(240.0),
            fill_color: Some("#FFFFFF".to_string()),
            alignment: None,
            line_spacing: None,
            paragraph_start: false,
            raw_attrs: std::collections::BTreeMap::new(),
        }],
        // The parser sets element attrs on both the element and
        // the text payload; lowering reads the payload copy.
        raw_attrs: element.raw_attrs.clone(),
    });
    element
}

pub(super) fn symbol_with_text(
    name: &str,
    element: flex_xfl::TimelineElement,
) -> flex_xfl::SymbolItem {
    symbol_with(
        name,
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![element], 0, None)],
        )]),
    )
}

pub(super) fn edit_text<'a>(lowerer: &flex_xfl_compile::Lowerer<'a>) -> swf::EditText<'a> {
    lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineEditText(edit) => Some(edit.as_ref().clone()),
            _ => None,
        })
        .expect("edit text tag")
}

fn assert_empty_generic_font(lowerer: &flex_xfl_compile::Lowerer<'_>) {
    let font = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineFont2(font) => Some(font.as_ref()),
            _ => None,
        })
        .expect("font tag");
    assert_eq!(font.id, 1);
    assert_eq!(font.version, 3);
    assert_eq!(font.name.as_bytes(), "_sans".as_bytes());
    assert!(font.glyphs.is_empty());
    assert!(font.layout.is_none());
    assert_eq!(font.flags, swf::FontFlag::HAS_WIDE_CODES);
}

fn assert_breath_edittext(edit: &swf::EditText<'_>) {
    assert_eq!(edit.id(), 2);
    assert_eq!(edit.font_id(), Some(1));
    assert_eq!(edit.height(), Some(swf::Twips::new(240)));
    assert_eq!(
        edit.bounds(),
        &swf::Rectangle {
            x_min: swf::Twips::new(-40),
            y_min: swf::Twips::new(-40),
            x_max: swf::Twips::new(956),
            y_max: swf::Twips::new(358),
        }
    );
    assert_eq!(
        edit.color(),
        Some(swf::Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255
        })
    );
    assert_eq!(edit.max_length(), None);
    let layout = edit.layout().expect("layout");
    assert_eq!(layout.align, swf::TextAlign::Left);
    assert_eq!(layout.leading, swf::Twips::new(40));
    assert_eq!(layout.left_margin, swf::Twips::ZERO);
    assert_eq!(layout.right_margin, swf::Twips::ZERO);
    assert_eq!(layout.indent, swf::Twips::ZERO);
}

fn assert_breath_edittext_flags(edit: &swf::EditText<'_>) {
    assert!(edit.variable_name().as_bytes().is_empty());
    assert_eq!(
        edit.initial_text().map(swf::SwfStr::as_bytes),
        Some("<p align=\"left\"></p>".as_bytes())
    );
    assert!(edit.is_read_only());
    assert!(edit.is_multiline());
    assert!(edit.is_word_wrap());
    assert!(edit.is_html());
    assert!(!edit.is_selectable());
}

#[test]
fn dynamic_generic_empty_run_lowers_empty_font_and_edittext() {
    // Mirrors the measured BreathCounter payloads: empty `_sans`
    // DefineFont3 (id 1), DefineEditText id 2 with bounds expanded
    // 40 twips per side, height from bitmapSize, leading 40.
    let symbol = symbol_with_text("Stats", text_element(true, "", "_sans", 45.8, 15.9));
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert_eq!(lowerer.symbol_sprite(&symbols[0]), Some(3));
    assert_empty_generic_font(&lowerer);
    let edit = edit_text(&lowerer);
    assert_breath_edittext(&edit);
    assert_breath_edittext_flags(&edit);
}

#[test]
fn generic_font_dedups_by_face() {
    let a = symbol_with_text("A", text_element(true, "", "_sans", 10.0, 10.0));
    let b = symbol_with_text("B", text_element(true, "", "_sans", 10.0, 10.0));
    let c = symbol_with_text("C", text_element(true, "", "_serif", 10.0, 10.0));
    let symbols = vec![a, b, c];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    for symbol in &symbols {
        assert!(lowerer.symbol_sprite(symbol).is_some());
    }
    let fonts = lowerer
        .defs()
        .iter()
        .filter(|t| matches!(t, swf::Tag::DefineFont2(_)))
        .count();
    let edits = lowerer
        .defs()
        .iter()
        .filter(|t| matches!(t, swf::Tag::DefineEditText(_)))
        .count();
    assert_eq!((fonts, edits), (2, 3));
}

#[test]
fn dynamic_nonempty_run_emits_paragraph_html_and_size_height() {
    let mut element = text_element(true, "\rvars", "_sans", 41.0, 28.05);
    element.text.as_mut().unwrap().raw_attrs.clear();
    let run = &mut element.text.as_mut().unwrap().runs[0];
    run.size = Some(14.0);
    run.bitmap_size = Some(999.0);
    run.fill_color = Some("#000000".to_string());
    run.alignment = Some("center".to_string());
    run.line_spacing = Some(-18.0);
    let symbol = symbol_with_text("BtnText", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let edit = edit_text(&lowerer);
    // size wins over bitmapSize for the tag height.
    assert_eq!(edit.height(), Some(swf::Twips::new(280)));
    assert_eq!(
        edit.initial_text().map(swf::SwfStr::as_bytes),
        Some(
            "<p align=\"center\"></p><p align=\"center\"><font face=\"_sans\" \
             size=\"14\" color=\"#000000\" letterSpacing=\"0.000000\" \
             kerning=\"1\">vars</font></p>"
                .as_bytes()
        )
    );
    let layout = edit.layout().expect("layout");
    assert_eq!(layout.align, swf::TextAlign::Center);
    assert_eq!(layout.leading, swf::Twips::new(-360));
    // No isSelectable/lineType attrs: selectable, single-line.
    assert!(edit.is_selectable());
    assert!(!edit.is_multiline());
    assert!(!edit.is_word_wrap());
}

#[test]
fn button_with_generic_text_lowers_records() {
    let mut button = symbol_with_text("TxtBtn", text_element(true, "", "_sans", 103.0, 15.6));
    button.symbol_type = flex_xfl::SymbolType::Button;
    let symbols = vec![button];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let edit = edit_text(&lowerer);
    let records = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineButton2(button) => Some(button.records.clone()),
            _ => None,
        })
        .expect("button tag");
    // Single-frame button: missing states reuse the Up records
    // with combined OVER|DOWN|HIT_TEST flags (slice-C fill rule).
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].id, edit.id());
    assert_eq!(records[0].states, swf::ButtonState::UP);
    assert_eq!(records[0].depth, 1);
    assert_eq!(records[1].id, edit.id());
    assert_eq!(
        records[1].states,
        swf::ButtonState::OVER | swf::ButtonState::DOWN | swf::ButtonState::HIT_TEST
    );
}

#[test]
fn blended_text_places_po3_with_filters() {
    // Text placements share the sprite PlaceObject route, so an
    // authored blendMode emits PO3 alongside drop-shadow filters.
    let mut blended = text_element(true, "", "_sans", 10.0, 10.0);
    blended.filters = vec![flex_xfl::FilterEntry {
        kind: flex_xfl::FilterKind::DropShadow(flex_xfl::DropShadowData {
            blur_x: Some(3.0),
            blur_y: Some(3.0),
            strength: Some(1.15),
            quality: Some(3.0),
            ..flex_xfl::DropShadowData::default()
        }),
        raw_attrs: std::collections::BTreeMap::new(),
    }];
    blended
        .raw_attrs
        .insert("blendMode".to_string(), "overlay".to_string());
    let symbol = symbol_with_text("Blended", blended);
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    let sprite_id = lowerer.symbol_sprite(&symbols[0]).expect("sprite");
    let sprite = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineSprite(s) if s.id == sprite_id => Some(s),
            _ => None,
        })
        .expect("sprite");
    let places: Vec<&swf::PlaceObject<'_>> = sprite
        .tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::PlaceObject(p) => Some(p.as_ref()),
            _ => None,
        })
        .collect();
    assert_eq!(places.len(), 1);
    assert_eq!(places[0].version, 3);
    assert_eq!(places[0].blend_mode, Some(swf::BlendMode::Overlay));
    assert!(places[0].filters.is_some());
}

#[test]
fn cached_text_places_po3_cache_flag() {
    let mut cached = text_element(true, "", "_sans", 10.0, 10.0);
    cached
        .raw_attrs
        .insert("cacheAsBitmap".to_string(), "true".to_string());
    let symbol = symbol_with_text("CachedText", cached);
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    let sprite_id = lowerer.symbol_sprite(&symbols[0]).expect("sprite");
    let sprite = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineSprite(s) if s.id == sprite_id => Some(s),
            _ => None,
        })
        .expect("sprite");
    let places: Vec<&swf::PlaceObject<'_>> = sprite
        .tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::PlaceObject(p) => Some(p.as_ref()),
            _ => None,
        })
        .collect();
    assert_eq!(places.len(), 1);
    assert_eq!(places[0].version, 3);
    assert_eq!(places[0].is_bitmap_cached, Some(true));
}

fn dyn_html(element: flex_xfl::TimelineElement, name: &str) -> Option<String> {
    let symbol = symbol_with_text(name, element);
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    lowerer.symbol_sprite(&symbols[0])?;
    let edit = edit_text(&lowerer);
    Some(String::from_utf8_lossy(edit.initial_text().unwrap().as_bytes()).into_owned())
}

#[test]
fn dynamic_justify_and_indent_single_run() {
    // Justify: player `<p align>` + TLF ALIGN passthrough;
    // nonzero indent/margins: per-paragraph <textformat>.
    let mut element = text_element(true, "AB\nCD", "_sans", 40.0, 20.0);
    let run = &mut element.text.as_mut().unwrap().runs[0];
    run.alignment = Some("justify".to_string());
    run.raw_attrs.insert("indent".to_string(), "20".to_string());
    run.raw_attrs
        .insert("leftMargin".to_string(), "5".to_string());
    let html = dyn_html(element, "DynJustify").expect("justify lowers");
    let wrapped = "<textformat leftmargin=\"5\" indent=\"20\"><p align=\"justify\">";
    assert_eq!(html.matches(wrapped).count(), 2, "{html}");
    assert_eq!(html.matches("</p></textformat>").count(), 2, "{html}");
}

#[test]
fn dynamic_unknown_alignment_and_malformed_indent_gate() {
    // Alignment outside the XSD enum {left,right,center,
    // justify} and malformed indent gate before emission.
    for mutate in [
        |run: &mut flex_xfl::TextRun| run.alignment = Some("start".to_string()),
        |run: &mut flex_xfl::TextRun| {
            run.raw_attrs
                .insert("indent".to_string(), "bogus".to_string());
        },
    ] {
        let mut element = text_element(true, "AB", "_sans", 40.0, 20.0);
        mutate(&mut element.text.as_mut().unwrap().runs[0]);
        let symbol = symbol_with_text("DynGate", element);
        let symbols = vec![symbol];
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
        assert!(lowerer.defs().is_empty(), "gate fires before emission");
    }
}

#[test]
fn multi_run_justify_indent_paragraphs() {
    // Per-paragraph alignment + textformat from the
    // paragraph-opening run in the multi-run serializer.
    let mut element = text_element(true, "AB", "_sans", 40.0, 20.0);
    let text = element.text.as_mut().unwrap();
    text.runs[0].alignment = Some("justify".to_string());
    text.runs[0]
        .raw_attrs
        .insert("indent".to_string(), "20".to_string());
    let mut second = text.runs[0].clone();
    second.characters = "\rCD".to_string();
    second.alignment = Some("center".to_string());
    second
        .raw_attrs
        .insert("indent".to_string(), "7.5".to_string());
    text.runs.push(second);
    let html = dyn_html(element, "DynMultiJustify").expect("multi lowers");
    assert!(
        html.contains("<textformat indent=\"20\"><p align=\"justify\">"),
        "{html}"
    );
    assert!(
        html.contains("<textformat indent=\"7.5\"><p align=\"center\">"),
        "{html}"
    );
}

#[test]
fn multi_run_unknown_alignment_gates() {
    let mut element = text_element(true, "AB", "_sans", 40.0, 20.0);
    let text = element.text.as_mut().unwrap();
    let mut second = text.runs[0].clone();
    second.characters = "CD".to_string();
    second.alignment = Some("middle".to_string());
    text.runs.push(second);
    let symbol = symbol_with_text("DynMultiGate", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    assert!(lowerer.defs().is_empty(), "gate fires before emission");
}

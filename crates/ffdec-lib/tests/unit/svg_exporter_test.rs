// SPDX-License-Identifier: LGPL-3.0-or-later
//! SVGExporter document assembly subset
//! (FLEX-220 tags2 slice 15; Java
//! `exporters/commonshape/SVGExporter.java:66-365`).

use ffdec_lib::flash::exporters::commonshape::export_rectangle::ExportRectangle;
use ffdec_lib::flash::exporters::commonshape::matrix::Matrix;
use ffdec_lib::flash::exporters::commonshape::svg_exporter::SvgExporter;

fn bounds() -> ExportRectangle {
    ExportRectangle::new(20.0, 40.0, 220.0, 240.0)
}

#[test]
fn document_construction_with_bounds() {
    let exporter = SvgExporter::new(Some(&bounds()), 1.0, "DefineShape", false);
    let svg = exporter.get_svg();

    assert!(svg.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"));
    assert!(svg.contains("<!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.0//EN\""));
    assert!(svg.contains("xmlns=\"http://www.w3.org/2000/svg\""));
    assert!(svg.contains("xmlns:xlink=\"http://www.w3.org/1999/xlink\""));
    assert!(svg.contains("xmlns:ffdec=\"https://www.free-decompiler.com/flash\""));
    // 200 twips / 20 twips-per-pixel = 10px on both axes.
    assert!(svg.contains("width=\"10.0px\""), "svg: {svg}");
    assert!(svg.contains("height=\"10.0px\""), "svg: {svg}");
    assert!(svg.contains("ffdec:objectType=\"DefineShape\""));
    // Initial def group translates the origin to bounds min
    // (in pixels: -20/20, -40/20).
    assert!(
        svg.contains("transform=\"matrix(1.0, 0.0, 0.0, 1.0, -1.0, -2.0)\""),
        "svg: {svg}"
    );
    assert_eq!(exporter.get_zoom(), 1.0);
}

#[test]
fn document_without_bounds_has_no_size_or_group() {
    let exporter = SvgExporter::new(None, 2.0, "DefineMorphShape", false);
    let svg = exporter.get_svg();
    assert!(svg.contains("ffdec:objectType=\"DefineMorphShape\""));
    assert!(!svg.contains("width="), "svg: {svg}");
    assert!(!svg.contains("<g"), "svg: {svg}");
    assert_eq!(exporter.get_zoom(), 2.0);
}

#[test]
fn retain_bounds_uses_max_corner_for_size() {
    let exporter = SvgExporter::new(Some(&bounds()), 1.0, "DefineShape", true);
    let svg = exporter.get_svg();
    // retainBounds: xMax/20 = 11px, yMax/20 = 12px, no origin shift.
    assert!(svg.contains("width=\"11.0px\""), "svg: {svg}");
    assert!(svg.contains("height=\"12.0px\""), "svg: {svg}");
    assert!(
        svg.contains("transform=\"matrix(1.0, 0.0, 0.0, 1.0, 0.0, 0.0)\""),
        "svg: {svg}"
    );
}

#[test]
fn end_group_removes_empty_and_keeps_nonempty() {
    let mut exporter = SvgExporter::new(Some(&bounds()), 1.0, "DefineShape", false);

    // The constructor's def group is empty: ending it removes it.
    assert!(!exporter.end_group());
    let svg = exporter.get_svg();
    assert!(!svg.contains("<g"), "svg: {svg}");

    // A group with a raw child is kept.
    exporter.create_def_group(Some(&bounds()), Some("kept"), 1.0, false);
    exporter.add_raw_to_group("<path d=\"M0 0\"/>".to_string());
    assert!(exporter.end_group());
    let svg = exporter.get_svg();
    assert!(svg.contains("id=\"kept\""), "svg: {svg}");
    assert!(svg.contains("<path d=\"M0 0\"/>"), "svg: {svg}");

    // Ending with no open group is a no-op false (Java would
    // throw EmptyStackException; the port stays defensive).
    assert!(!exporter.end_group());
}

#[test]
fn sub_group_and_clip_path_carry_id_and_transform() {
    let mut exporter = SvgExporter::new(Some(&bounds()), 1.0, "DefineShape", false);
    let transform = Matrix::get_translate_instance(20.0, 40.0);
    let clip = exporter.create_clip_path(Some(&transform), Some("clip1"));
    exporter.add_raw_to_group("<path d=\"M0 0\"/>".to_string());
    assert!(exporter.end_group());
    assert_ne!(clip, 0);

    let svg = exporter.get_svg();
    assert!(svg.contains("<clipPath id=\"clip1\""), "svg: {svg}");
    assert!(
        svg.contains("transform=\"matrix(1.0, 0.0, 0.0, 1.0, 1.0, 2.0)\""),
        "svg: {svg}"
    );
}

#[test]
fn add_style_creates_lazy_defs_style_cdata() {
    let mut exporter = SvgExporter::new(Some(&bounds()), 1.0, "DefineShape", false);
    exporter.add_style(".s0{fill:#ff0000}");
    exporter.add_style(".s1{stroke:#000000}");
    let svg = exporter.get_svg();
    assert!(svg.contains("<defs>"), "svg: {svg}");
    assert!(svg.contains("<style><![CDATA["), "svg: {svg}");
    assert!(svg.contains(".s0{fill:#ff0000}"), "svg: {svg}");
    assert!(svg.contains(".s1{stroke:#000000}"), "svg: {svg}");
    assert!(svg.contains("]]></style>"), "svg: {svg}");
}

#[test]
fn add_raw_to_defs_ensures_defs() {
    let mut exporter = SvgExporter::new(None, 1.0, "DefineShape", false);
    exporter.add_raw_to_defs("<path id=\"p\"/>".to_string());
    let svg = exporter.get_svg();
    assert!(svg.contains("<defs>"), "svg: {svg}");
    assert!(svg.contains("<path id=\"p\"/>"), "svg: {svg}");
}

#[test]
fn has_small_strokes_scans_current_group() {
    let mut exporter = SvgExporter::new(Some(&bounds()), 1.0, "DefineShape", false);
    assert!(!exporter.has_small_strokes());

    let path = exporter.add_element("path");
    exporter.set_element_attr(path, "d", "M0 0");
    assert!(!exporter.has_small_strokes());

    exporter.set_element_attr(path, "ffdec:has-small-stroke", "true");
    assert!(exporter.has_small_strokes());
}

#[test]
fn get_unique_id_counts_per_prefix() {
    let mut exporter = SvgExporter::new(None, 1.0, "DefineShape", false);
    assert_eq!(exporter.get_unique_id("clip"), "clip0");
    assert_eq!(exporter.get_unique_id("clip"), "clip1");
    assert_eq!(exporter.get_unique_id("pattern"), "pattern0");
    assert_eq!(exporter.get_unique_id("clip"), "clip2");
}

#[test]
fn element_attrs_escape_and_overwrite() {
    let mut exporter = SvgExporter::new(Some(&bounds()), 1.0, "DefineShape", false);
    let rect = exporter.add_element("rect");
    exporter.set_element_attr(rect, "fill", "a&\"b");
    let svg = exporter.get_svg();
    assert!(svg.contains("fill=\"a&amp;&quot;b\""), "svg: {svg}");

    exporter.set_element_attr(rect, "fill", "c<d");
    let svg = exporter.get_svg();
    assert!(svg.contains("fill=\"c&lt;d\""), "svg: {svg}");
    assert!(!svg.contains("a&amp;"), "svg: {svg}");
}

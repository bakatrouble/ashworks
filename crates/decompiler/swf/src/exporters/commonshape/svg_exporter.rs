// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (subset) of
//! `com.jpexs.decompiler.flash.exporters.commonshape.SVGExporter`
//! (SVGExporter.java:66-365): the DOM document
//! assembly — root `<svg>` with namespaces and
//! pixel size, the def-group stack, lazy
//! `<defs>`/`<style>` CDATA, and indented
//! serialization. The port uses an arena tree
//! instead of W3C DOM (same observable output
//! modulo Transformer whitespace, which the
//! parity scope accepts). Documented deferrals:
//! `addUse` (frame/movie composition with
//! filters/blend modes), `addFontFace`/
//! normalized-fonts bookkeeping, button styles,
//! and the exported-tag/char reuse maps — the
//! shape-export surface landed here is what
//! `ShapeExporter`/`TextExporter` document
//! assembly consumes. `Configuration` booleans
//! (`svgRetainBounds`) are parameters defaulting
//! to the shipped false.

use crate::numconv::java_double::java_double;

use super::super::shape::svg_formatting::UNIT_DIVISOR;
use super::export_rectangle::ExportRectangle;
use super::matrix::Matrix;

/// SVG namespace (Java `sNamespace`, SVGExporter.java:68).
pub const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";
/// XLink namespace (Java `xlinkNamespace` :70).
pub const XLINK_NAMESPACE: &str = "http://www.w3.org/1999/xlink";
/// FFDec namespace (Java `ffdecNamespace` :72).
pub const FFDEC_NAMESPACE: &str = "https://www.free-decompiler.com/flash";

/// One arena element (Java DOM `Element`).
#[derive(Debug, Clone)]
struct SvgElement {
    name: String,
    attrs: Vec<(String, String)>,
    children: Vec<SvgChild>,
}

/// Child node (Java DOM `Node` kinds used here).
#[derive(Debug, Clone)]
enum SvgChild {
    /// Element child by arena index.
    Element(usize),
    /// Pre-rendered markup fragment (paths from
    /// the shape exporter string accumulation).
    Raw(String),
    /// CDATA content (the `<style>` body).
    CData(String),
}

/// SVG document builder (Java `SVGExporter` subset).
#[derive(Debug)]
pub struct SvgExporter {
    nodes: Vec<SvgElement>,
    root: usize,
    defs: Option<usize>,
    style_owner: Option<usize>,
    group_stack: Vec<usize>,
    zoom: f64,
    last_ids: Vec<(String, i32)>,
}

impl SvgExporter {
    /// New document (Java constructor :182-228 without
    /// background color): root attrs, pixel size from
    /// `bounds`, and the initial def group when bounds
    /// are present. `retain_bounds` is Java's
    /// `Configuration.svgRetainBounds` (shipped false).
    #[must_use]
    pub fn new(
        bounds: Option<&ExportRectangle>,
        zoom: f64,
        object_type: &str,
        retain_bounds: bool,
    ) -> Self {
        let mut exporter = Self {
            nodes: vec![SvgElement {
                name: "svg".to_string(),
                attrs: vec![
                    ("xmlns".to_string(), SVG_NAMESPACE.to_string()),
                    ("xmlns:xlink".to_string(), XLINK_NAMESPACE.to_string()),
                    ("xmlns:ffdec".to_string(), FFDEC_NAMESPACE.to_string()),
                ],
                children: Vec::new(),
            }],
            root: 0,
            defs: None,
            style_owner: None,
            group_stack: Vec::new(),
            zoom,
            last_ids: Vec::new(),
        };
        if let Some(bounds) = bounds {
            let (width, height) = if retain_bounds {
                (bounds.x_max / UNIT_DIVISOR, bounds.y_max / UNIT_DIVISOR)
            } else {
                (
                    bounds.get_width() / UNIT_DIVISOR,
                    bounds.get_height() / UNIT_DIVISOR,
                )
            };
            exporter.set_root_attr("width", &format!("{}px", java_double(width)));
            exporter.set_root_attr("height", &format!("{}px", java_double(height)));
            exporter.create_def_group(Some(bounds), None, zoom, retain_bounds);
        }
        exporter.set_root_attr("ffdec:objectType", object_type);
        exporter
    }

    fn set_root_attr(&mut self, name: &str, value: &str) {
        let root = &mut self.nodes[self.root];
        if let Some(slot) = root.attrs.iter_mut().find(|entry| entry.0 == name) {
            slot.1 = value.to_string();
        } else {
            root.attrs.push((name.to_string(), value.to_string()));
        }
    }

    /// Zoom factor (Java `getZoom` :229-231).
    #[must_use]
    pub const fn get_zoom(&self) -> f64 {
        self.zoom
    }

    fn new_element(&mut self, name: &str, attrs: Vec<(String, String)>) -> usize {
        self.nodes.push(SvgElement {
            name: name.to_string(),
            attrs,
            children: Vec::new(),
        });
        self.nodes.len() - 1
    }

    fn ensure_defs(&mut self) -> usize {
        if let Some(defs) = self.defs {
            return defs;
        }
        let defs = self.new_element("defs", Vec::new());
        self.nodes[self.root].children.push(SvgChild::Element(defs));
        self.defs = Some(defs);
        defs
    }

    /// Creates a def group (Java `createDefGroup`
    /// :269-294): transform from bounds (translate
    /// to origin unless retaining bounds, then zoom
    /// scale); first group goes to the root, later
    /// groups into `<defs>`.
    pub fn create_def_group(
        &mut self,
        bounds: Option<&ExportRectangle>,
        id: Option<&str>,
        zoom: f64,
        retain_bounds: bool,
    ) {
        let mut attrs: Vec<(String, String)> = Vec::new();
        if let Some(bounds) = bounds {
            let mut mat = if retain_bounds {
                Matrix::new()
            } else {
                Matrix::get_translate_instance(-bounds.x_min, -bounds.y_min)
            };
            mat.scale(zoom);
            attrs.push((
                "transform".to_string(),
                mat.get_svg_transformation_string(UNIT_DIVISOR, 1.0),
            ));
        }
        if let Some(id) = id {
            attrs.push(("id".to_string(), id.to_string()));
        }
        let group = self.new_element("g", attrs);
        if self.group_stack.is_empty() {
            self.nodes[self.root]
                .children
                .push(SvgChild::Element(group));
        } else {
            let defs = self.ensure_defs();
            self.nodes[defs].children.push(SvgChild::Element(group));
        }
        self.group_stack.push(group);
    }

    /// Ends the current group (Java `endGroup`
    /// :296-304): empty groups are removed from
    /// their parent; returns whether it was kept.
    pub fn end_group(&mut self) -> bool {
        let Some(group) = self.group_stack.pop() else {
            return false;
        };
        if !self.nodes[group].children.is_empty() {
            return true;
        }
        for node in &mut self.nodes {
            node.children
                .retain(|child| !matches!(child, SvgChild::Element(idx) if *idx == group));
        }
        false
    }

    /// Creates a sub-group (Java `createSubGroup`
    /// :314-331) appended to the current group.
    pub fn create_sub_group(&mut self, transform: Option<&Matrix>, id: Option<&str>) -> usize {
        self.create_sub_group_tagged(transform, id, "g")
    }

    /// Creates a clip-path group (Java
    /// `createClipPath` :306-312).
    pub fn create_clip_path(&mut self, transform: Option<&Matrix>, id: Option<&str>) -> usize {
        self.create_sub_group_tagged(transform, id, "clipPath")
    }

    fn create_sub_group_tagged(
        &mut self,
        transform: Option<&Matrix>,
        id: Option<&str>,
        tag_name: &str,
    ) -> usize {
        let mut attrs: Vec<(String, String)> = Vec::new();
        if let Some(id) = id {
            attrs.push(("id".to_string(), id.to_string()));
        }
        if let Some(transform) = transform {
            attrs.push((
                "transform".to_string(),
                transform.get_svg_transformation_string(UNIT_DIVISOR, 1.0),
            ));
        }
        let group = self.new_element(tag_name, attrs);
        let parent = *self.group_stack.last().unwrap_or(&self.root);
        self.nodes[parent].children.push(SvgChild::Element(group));
        self.group_stack.push(group);
        group
    }

    /// Appends a raw fragment to the current group
    /// (Java `addToGroup` for pre-rendered nodes).
    pub fn add_raw_to_group(&mut self, raw: String) {
        let parent = *self.group_stack.last().unwrap_or(&self.root);
        self.nodes[parent].children.push(SvgChild::Raw(raw));
    }

    /// Appends a raw fragment to `<defs>` (Java
    /// `addToDefs` :337-339).
    pub fn add_raw_to_defs(&mut self, raw: String) {
        let defs = self.ensure_defs();
        self.nodes[defs].children.push(SvgChild::Raw(raw));
    }

    /// Creates an element in the current group and
    /// returns its arena index (Java `createElement`
    /// + append; callers then use `set_element_attr`).
    pub fn add_element(&mut self, name: &str) -> usize {
        let element = self.new_element(name, Vec::new());
        let parent = *self.group_stack.last().unwrap_or(&self.root);
        self.nodes[parent].children.push(SvgChild::Element(element));
        element
    }

    /// Sets an attribute on an arena element
    /// (Java `Element.setAttribute`).
    pub fn set_element_attr(&mut self, element: usize, name: &str, value: &str) {
        let attrs = &mut self.nodes[element].attrs;
        if let Some(slot) = attrs.iter_mut().find(|entry| entry.0 == name) {
            slot.1 = value.to_string();
        } else {
            attrs.push((name.to_string(), value.to_string()));
        }
    }

    /// Appends CSS to the lazy `<style>` CDATA in
    /// `<defs>` (Java `addStyle` :660-666 over
    /// `getStyle` :237-245).
    pub fn add_style(&mut self, css: &str) {
        if self.style_owner.is_none() {
            let style = self.new_element("style", Vec::new());
            let defs = self.ensure_defs();
            self.nodes[defs].children.push(SvgChild::Element(style));
            self.nodes[style]
                .children
                .push(SvgChild::CData(String::new()));
            self.style_owner = Some(style);
        }
        if let Some(style) = self.style_owner
            && let Some(SvgChild::CData(text)) = self.nodes[style].children.first_mut()
        {
            text.push_str(css);
        }
    }

    /// Whether any path/use in the current group
    /// carries `ffdec:has-small-stroke="true"`
    /// (Java `hasSmallStrokes` :251-267).
    #[must_use]
    pub fn has_small_strokes(&self) -> bool {
        let top = *self.group_stack.last().unwrap_or(&self.root);
        self.subtree_has_small_stroke(top)
    }

    fn subtree_has_small_stroke(&self, element: usize) -> bool {
        let node = &self.nodes[element];
        if (node.name == "path" || node.name == "use")
            && node
                .attrs
                .iter()
                .any(|entry| entry.0 == "ffdec:has-small-stroke" && entry.1 == "true")
        {
            return true;
        }
        node.children.iter().any(|child| match child {
            SvgChild::Element(idx) => self.subtree_has_small_stroke(*idx),
            _ => false,
        })
    }

    /// Unique id with a running counter per prefix
    /// (Java `getUniqueId` :729-741).
    #[must_use]
    pub fn get_unique_id(&mut self, prefix: &str) -> String {
        let slot = if let Some(entry) = self.last_ids.iter_mut().find(|entry| entry.0 == prefix) {
            entry.1 += 1;
            entry.1
        } else {
            self.last_ids.push((prefix.to_string(), 0));
            0
        };
        format!("{prefix}{slot}")
    }

    /// Serializes the document (Java `getSVG`
    /// :345-359: XML declaration + SVG 1.0 doctype +
    /// indent-2 tree; formatting follows the
    /// Transformer shape, not byte-identical).
    #[must_use]
    pub fn get_svg(&self) -> String {
        use ash_print::xml::{XmlPrintOptions, print_node_with_options};
        let options = XmlPrintOptions::standalone();
        let mut out = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.0//EN\" \
             \"http://www.w3.org/TR/2001/REC-SVG-20010904/DTD/svg10.dtd\">\n",
        );
        let root = self.element_tree(self.root, 0);
        out.push_str(
            &print_node_with_options(&root, &|_: &String| ash_doc_ir::Doc::empty(), &options)
                .render(&ash_doc_ir::RenderOptions {
                    max_width: usize::MAX,
                    ..ash_doc_ir::RenderOptions::default()
                }),
        );
        out.push('\n');
        out
    }

    /// Arena element as an ash-xml tree node: empty elements
    /// self-close, a single CDATA child (the `<style>` body)
    /// stays inline, other children sit on their own
    /// 2-space-indented lines (Raw fragments ride verbatim).
    fn element_tree(&self, index: usize, depth: usize) -> ash_ast::xml::XmlNode<String> {
        use ash_print::xml::{XmlPrintOptions, cdata, element, empty_element, text};
        let options = XmlPrintOptions::standalone();
        let node = &self.nodes[index];
        let attr_refs: Vec<(&str, &str)> = node
            .attrs
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        if node.children.is_empty() {
            return empty_element(&node.name, &attr_refs, &options);
        }
        // Single CDATA child (the <style> body) stays inline.
        if node.children.len() == 1
            && let SvgChild::CData(text) = &node.children[0]
        {
            return element(&node.name, &attr_refs, vec![cdata(text.as_str())], &options);
        }
        let child_indent = "  ".repeat(depth + 1);
        let mut children: Vec<ash_ast::xml::XmlNode<String>> = Vec::new();
        for child in &node.children {
            children.push(text(&format!("\n{child_indent}")));
            children.push(match child {
                SvgChild::Element(idx) => self.element_tree(*idx, depth + 1),
                SvgChild::Raw(fragment) => ash_print::xml::raw::<String>(fragment),
                SvgChild::CData(text) => cdata(text.as_str()),
            });
        }
        children.push(text(&format!("\n{}", "  ".repeat(depth))));
        element(&node.name, &attr_refs, children, &options)
    }
}

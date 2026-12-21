//! Companion generated classes for `itemRenderer` values (Java
//! `MxmlDocument` inline-component / `ClassReference` lowering).

use genco::quote;

use crate::dom::{Attribute, Document, Node, Tag};

use super::exprs::attr_value;
use super::{Codegen, GenError, GenOptions, SupportDef, SupportEntry};

/// One companion generated class from an `itemRenderer` value.
#[derive(Debug, Clone)]
pub struct GeneratedUnit {
    pub name: String,
    pub code: String,
    /// The unit carries bindings, so it needs a watcher-setup companion.
    pub watcher: bool,
    pub watcher_chains: Option<Vec<(usize, Vec<String>)>>,
    /// Inline `<fx:Component>` companion (Java
    /// `InterfaceCompiler.createInlineComponentUnit`): the generated
    /// class references its host document (`outerDocument`), unlike a
    /// named renderer backed by a real `.mxml` file unit.
    pub inline: bool,
}

/// Build the synthetic document for an inline `<fx:Component>` used as a
/// renderer: its children become the new root component's content.
pub(crate) fn inline_document(children: &[Node]) -> Option<Document> {
    let [Node::InlineComponent { children: body, .. }] = children
        .iter()
        .filter(|node| !matches!(node, Node::Text(_)))
        .collect::<Vec<_>>()
        .as_slice()
    else {
        return None;
    };
    inline_body_document(body)
}

/// Synthetic document from an inline component body (its single
/// root component element becomes the document root).
fn inline_body_document(body: &[Node]) -> Option<Document> {
    let (tag, attributes, root_children) =
        match body.iter().find(|node| !matches!(node, Node::Text(_)))? {
            Node::Component {
                tag,
                attributes,
                children,
            } => (tag.clone(), attributes.clone(), children.clone()),
            _ => return None,
        };
    Some(Document {
        root: Node::Application {
            tag: Tag {
                line: 0,
                col: 0,
                end_line: 0,
                ..tag.clone()
            },
            // The root element's own attributes (bindings included)
            // belong to the companion document root.
            attributes,
            children: root_children,
        },
        language_namespace: None,
        pi_warnings: Vec::new(),
        prefix_ns: Vec::new(),
    })
}

/// Render one companion class with the document generator.
pub(crate) fn render(
    doc: &Document,
    opts: &GenOptions,
    name: &str,
) -> Result<GeneratedUnit, GenError> {
    let mut child_opts = opts.clone();
    // A named renderer is a real `.mxml` unit in Java
    // (`ImplementationCompiler.java:266-280`): its package is the
    // qname's package part, the class name the simple name. Passing
    // the dotted qname as the class name emitted invalid
    // `public class pkg.Rend` declarations.
    let (package, simple) = match name.rsplit_once('.') {
        Some((pkg, simple)) => (pkg, simple),
        None => ("", name),
    };
    child_opts.class_name = simple.to_string();
    child_opts.package = package.to_string();
    child_opts.renderer = true;
    let generated = super::generate(doc, &child_opts)?;
    // Watcher presence is the generation event (bindings collected
    // during codegen; `DataBindingExtension.java:153-160` generates
    // the companion when the binding-info list is non-empty), not a
    // substring of the emitted text.
    let watcher = generated.has_bindings;
    let watcher_chains = generated
        .watcher_chains
        .or_else(|| watcher.then(|| vec![(0, vec!["data".to_string()])]));
    // Renderer MXML bodies bind to `data` by *name* (the generated
    // `Binding`/`PropertyWatcher` sources are the string `"data"`),
    // and the reference declares no local `data` slot: it is the
    // inherited `IDataRenderer.data` slot of the renderer base
    // (already a trait of the base class in the merged ABC).
    let code = generated.code;
    Ok(GeneratedUnit {
        name: name.to_string(),
        code,
        watcher,
        watcher_chains,
        inline: false,
    })
}

/// Resolve a string-valued renderer through the source-path provider.
pub(crate) fn named(opts: &GenOptions, name: &str) -> Option<Result<GeneratedUnit, GenError>> {
    let text = opts.renderer_source.as_ref()?.resolve(name)?;
    let doc = crate::parser::parse(&text).ok()?;
    Some(render(&doc, opts, name))
}

/// Emit the `ClassFactory` function for a named renderer and return its
/// call expression (the assignment line is built by the caller).
/// Factory lines carry the owning element's line.
pub(crate) fn named_factory(
    codegen: &mut Codegen<'_>,
    value: &str,
    line: u32,
) -> Result<Option<genco_lang_as3::Tokens>, GenError> {
    let name = value.trim();
    let opts = codegen.opts.clone();
    let Some(unit) = named(&opts, name) else {
        return Ok(None);
    };
    codegen.renderer_units.push(unit?);
    codegen.imports.insert(name.to_string());
    let n = codegen.next_num("ClassFactory");
    let fname = format!("_{}_ClassFactory{n}_c", opts.class_name);
    codegen.support.push(SupportEntry::Def(SupportDef {
        name: fname.clone(),
        ret: "mx.core.ClassFactory".to_string(),
        body: super::genco_render::frag_lines(&[
            quote!(var temp : mx.core.ClassFactory = new mx.core.ClassFactory();),
            quote!(temp.generator = $name;),
            super::genco_render::raw("return temp;"),
        ]),
        line,
        body_lines: Vec::new(),
    }));
    Ok(Some(quote!($fname())))
}

/// Emit the `ClassFactory` function for an inline `fx:Component`
/// property value and return its call expression. Java wraps every
/// inline-component rvalue in a `ClassFactory`
/// (`InlineComponentBuilder.analyze` -> `factoryFromClass`,
/// `InlineComponentBuilder.java:50-54`,
/// `AbstractBuilder.java:1112-1163`), whatever property holds it —
/// `itemRenderer`, `itemEditor`, descriptor properties alike; the
/// inner class itself is minted in document order by
/// `createInlineComponentUnit` (`InterfaceCompiler.java:1418-1473`).
/// `None` when `children` is not a single inline component.
pub(crate) fn inline_factory_expr(
    codegen: &mut Codegen<'_>,
    children: &[Node],
    owner_line: u32,
) -> Result<Option<genco_lang_as3::Tokens>, GenError> {
    let Some(doc) = inline_document(children) else {
        return Ok(None);
    };
    let opts = codegen.opts.clone();
    let k = codegen.next_num("InnerClass") - 1;
    let unit_name = format!("{}InnerClass{k}", opts.class_name);
    let unit = finish_inline_unit(codegen, &doc, &unit_name)?;
    codegen.renderer_units.push(unit);
    let n = codegen.next_num("ClassFactory");
    let fname = format!("_{}_ClassFactory{n}_c", opts.class_name);
    // Factory lines split by owner: the `var temp`/`return` wiring
    // flushes the property element's line, the `generator`/
    // `properties` assignments the `fx:Component` element's line
    // (bin-SDK ABC probe, `_ClassFactory1_c`).
    let component_line = children
        .iter()
        .find_map(|child| match child {
            Node::InlineComponent { line, .. } => Some(*line),
            _ => None,
        })
        .filter(|line| *line > 0)
        .unwrap_or(owner_line);
    codegen.support.push(SupportEntry::Def(SupportDef {
        name: fname.clone(),
        ret: "mx.core.ClassFactory".to_string(),
        body: super::genco_render::frag_lines(&[
            quote!(var temp : mx.core.ClassFactory = new mx.core.ClassFactory();),
            quote!(temp.generator = $unit_name;),
            quote!(temp.properties = {outerDocument: this};),
            super::genco_render::raw("return temp;"),
        ]),
        line: owner_line,
        body_lines: vec![owner_line, component_line, component_line, owner_line],
    }));
    Ok(Some(quote!($fname())))
}

/// Render one inline companion unit with its host reference
/// declared (`GenOptions.inline_outer` seeding makes bindings
/// rooted at `outerDocument` type-walk like any id member) and
/// the `[ExcludeClass]` / `_document` post-processing applied.
fn finish_inline_unit(
    codegen: &mut Codegen<'_>,
    doc: &Document,
    unit_name: &str,
) -> Result<GeneratedUnit, GenError> {
    let mut opts = codegen.opts.clone();
    let outer = if opts.package.is_empty() {
        opts.class_name.clone()
    } else {
        format!("{}.{}", opts.package, opts.class_name)
    };
    opts.inline_outer = Some(outer.clone());
    let mut unit = render(doc, &opts, unit_name)?;
    unit.inline = true;
    unit.code = unit.code.replacen(
        "package \n{\n\n",
        &format!("package \n{{\n\nimport {outer};\n"),
        1,
    );
    unit.code = unit.code.replacen(
        &format!("public class {unit_name}"),
        &format!("[ExcludeClass]\n\npublic class {unit_name}"),
        1,
    );
    let ctor = format!("    public function {unit_name}()\n    {{\n        super();\n");
    unit.code = unit.code.replacen(
        &ctor,
        &format!("{ctor}\n        mx_internal::_document = this;\n\n"),
        1,
    );
    codegen.imports.insert(outer);
    codegen.imports.insert(unit_name.to_string());
    Ok(unit)
}

/// One `<fx:Component>` declaration: mint its companion unit
/// (`createInlineComponentUnit`, `InterfaceCompiler.java:
/// 1418-1473`) and, when it carries an `id`, the `_i` ClassFactory
/// declaration assigning the typed member (the reference emits
/// `public var <id>: mx.core.ClassFactory` initialized by
/// `_Host_ClassFactoryN_i()`).
pub(crate) fn declaration_inline_unit(
    codegen: &mut Codegen<'_>,
    attributes: &[Attribute],
    children: &[Node],
    line: u32,
) -> Result<(), GenError> {
    let Some(doc) = inline_body_document(children) else {
        return Ok(());
    };
    let unit_name = if let Some(name) = attr_value(attributes, "className") {
        name
    } else {
        let k = codegen.next_num("InnerClass") - 1;
        format!("{}InnerClass{k}", codegen.opts.class_name)
    };
    let unit = finish_inline_unit(codegen, &doc, &unit_name)?;
    codegen.renderer_units.push(unit);
    let Some(id) = attr_value(attributes, "id") else {
        return Ok(());
    };
    codegen.import("mx.core.ClassFactory");
    codegen.declare(&id, "mx.core.ClassFactory", false, false, line)?;
    let n = codegen.next_num("ClassFactory");
    let fname = format!("_{}_ClassFactory{n}_i", codegen.opts.class_name);
    let id_ref = &id;
    let def = SupportEntry::Def(SupportDef {
        name: fname.clone(),
        ret: "mx.core.ClassFactory".to_string(),
        body: super::genco_render::frag_lines(&[
            quote!(var temp : mx.core.ClassFactory = new mx.core.ClassFactory();),
            quote!(temp.generator = $unit_name;),
            quote!(temp.properties = {outerDocument: this};),
            quote!($id_ref = temp;),
            quote!(mx.binding.BindingManager.executeBindings(this, $(super::genco_render::quoted(&id)), $id_ref);),
            super::genco_render::raw("return temp;"),
        ]),
        line,
        body_lines: Vec::new(),
    });
    codegen.decl_calls.insert(id.clone(), quote!($fname();));
    codegen.decl_defs.entry(id).or_default().push(def);
    Ok(())
}

/// Push `{target}.{prop} = <inline ClassFactory call>;` when the named
/// property value is an inline `fx:Component`. Returns `true` when the
/// assignment was handled here.
pub(crate) fn inline_factory_assignment(
    codegen: &mut Codegen<'_>,
    target: &str,
    prop: &str,
    children: &[Node],
    lines: &mut Vec<genco_lang_as3::Tokens>,
    owner_line: u32,
) -> Result<bool, GenError> {
    let Some(expr) = inline_factory_expr(codegen, children, owner_line)? else {
        return Ok(false);
    };
    lines.push(quote!($target.$prop = $expr;));
    Ok(true)
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Flex MXML generation (split of
//! `AS3ScriptExporter.java`: `prettyFormatXML`
//! :127-129, `handleMxmlMethod` :138-211,
//! `handleMxmlArrMethod` :213-251, `getTagName`
//! :253-286, `generateMxml` :288-383).
//!
//! Documented deviations:
//! - `XmlPrettyFormat` runs an XSLT identity
//!   transform with `indent-number=5` and
//!   strip-space (XmlPrettyFormat.java:41-85).
//!   The port approximates it with a deterministic
//!   element indenter (5 spaces per level) over
//!   the generated element-only XML; on malformed
//!   input it returns the input unchanged, like
//!   the Java catch path.
//! - The namespaces map is a Java `HashMap`
//!   (iteration order unspecified); the port
//!   keeps insertion order.
//! - Upstream quirks preserved: root-tag
//!   attributes (`tagProp`) are dropped when the
//!   tag has no content (:366-373), and the
//!   deferred-instance scan re-checks the
//!   construct's property name where the call's
//!   was meant (:169-176, same outcome there).

use crate::flash::abc::types::method_body::to_source::ConvertMethodBodyItemsArgs;
use std::collections::HashSet;

use ash_abc_core::structured::Trait;

use crate::flash::EcmaValue;

pub mod mxml_methods;
pub mod mxml_tag;
use mxml_tag::{get_tag_name_for_member, get_tag_name_named, matching_method_traits_by_name};
pub mod xml_pretty;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::abc::types::method_body::convert_method_body_items;
use crate::flash::abc::types::traits::trait_convert::script_pack::{ScriptPack, find_body_rc};
use crate::flash::ecma::number_to_string;
use crate::flash::xfl::initializer_analysis::stmt_assign_parts;
use crate::ir::query::call_parts;
use crate::ir::query::const_ecma_value;
use mxml_methods::{handle_mxml_arr_method, handle_mxml_method};
use xml_pretty::pretty_format_xml;

/// Insertion-ordered namespace map (Java
/// `Map<String, String>` namespaces).
type Namespaces = Vec<(String, String)>;

pub(super) fn ns_put(namespaces: &mut Namespaces, key: &str, value: &str) {
    namespaces.push((key.to_string(), value.to_string()));
}

pub(super) fn ns_value_for_key<'a>(namespaces: &'a Namespaces, key: &str) -> Option<&'a str> {
    namespaces
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

pub(super) fn ns_key_for_value<'a>(namespaces: &'a Namespaces, value: &str) -> Option<&'a str> {
    namespaces
        .iter()
        .find(|(_, v)| v == value)
        .map(|(k, _)| k.as_str())
}

/// Java `(int) dn == dn` representability check
/// (EcmaScript.java:594); exact comparison is the
/// semantics here.
#[expect(
    clippy::float_cmp,
    clippy::cast_possible_truncation,
    reason = "(int) dn == dn check; truncation is the semantics"
)]
fn java_int_value(d: f64) -> Option<i32> {
    if d == d.trunc() && d >= f64::from(i32::MIN) && d <= f64::from(i32::MAX) {
        Some(d as i32)
    } else {
        None
    }
}

/// `EcmaScript.toString(Object)` (EcmaScript.java:585-613);
/// object/array values fall through to `toString()`.
pub(super) fn ecma_to_string(value: Option<EcmaValue>) -> String {
    match value {
        None | Some(EcmaValue::Null) => "null".to_string(),
        Some(EcmaValue::Undefined) => "undefined".to_string(),
        Some(EcmaValue::Bool(b)) => b.to_string(),
        Some(EcmaValue::Str(s)) => s,
        Some(EcmaValue::Number(d)) => {
            if d.is_nan() {
                "NaN".to_string()
            } else if d == f64::INFINITY {
                "Infinity".to_string()
            } else if d == f64::NEG_INFINITY {
                "-Infinity".to_string()
            } else if let Some(i) = java_int_value(d) {
                i.to_string()
            } else {
                number_to_string(d)
            }
        }
        Some(EcmaValue::Object(object)) => object.display_string().to_string(),
        Some(EcmaValue::Array(array)) => array.display_string(),
        // Java falls through to NotCompileTime.toString().
        Some(EcmaValue::NotCompileTime(_)) => "not_compile_time".to_string(),
        Some(EcmaValue::Decimal(decimal)) => decimal.to_string(),
        Some(EcmaValue::Float4(float4)) => format!(
            "float4({},{},{},{})",
            number_to_string(f64::from(float4.values[0])),
            number_to_string(f64::from(float4.values[1])),
            number_to_string(f64::from(float4.values[2])),
            number_to_string(f64::from(float4.values[3]))
        ),
    }
}

/// Convert one method body for the MXML scan
/// (Java `MethodBody.convert(..., new NulWriter(),
pub(super) fn convert_for_mxml(
    abc_index: &AbcIndexing,
    pack: &ScriptPack,
    method_index: u32,
    class_index: i32,
    trait_: &Trait,
    swf_version: i32,
    deobfuscation_mode: i32,
) -> crate::ir::Body {
    let Some(body) = find_body_rc(&pack.abc, method_index) else {
        return crate::ir::Body::default_as3();
    };
    let mut convert_data = ConvertData::new();
    convert_data.deobfuscation_mode = deobfuscation_mode;
    convert_method_body_items(ConvertMethodBodyItemsArgs {
        abc: &pack.abc,
        abc_index,
        body: &body,
        swf_version,
        script_index: pack.script_index,
        class_index,
        convert_data: &mut convert_data,
        call_stack: vec![body.clone()],
        path: "??",
        fully_qualified_names: &[],
        is_static: false,
        initializer_type: 0,
        init_traits: Some(vec![trait_.clone()]),
        seen_methods: &mut HashSet::new(),
        used_deobfuscations: &HashSet::new(),
    })
}

/// Tag name with namespace prefix (Java
pub(super) fn get_tag_name(
    pack: &ScriptPack,
    class_multiname: i32,
    name_multiname: i32,
    namespaces: &mut Namespaces,
) -> String {
    let pool = Avm2ConstantPool::new(pack.abc.clone());
    let parent_name = pool.multiname_get_name(name_multiname, &HashSet::new(), &[], true, true);
    let mut pkg = pool
        .multiname_simple_namespace_name(class_multiname)
        .map_or_else(String::new, |chain| chain.to_raw_string());
    pkg.push_str(".*");
    let ns: String = if pkg.starts_with("spark.") {
        ns_put(namespaces, "s", "library://ns.adobe.com/flex/spark");
        "s".to_string()
    } else if pkg.starts_with("mx.") {
        ns_put(namespaces, "mx", "library://ns.adobe.com/flex/mx");
        "mx".to_string()
    } else if let Some(existing) = ns_key_for_value(namespaces, &pkg) {
        existing.to_string()
    } else {
        let mut candidate = "pkg".to_string();
        let mut i = 1_i32;
        while ns_value_for_key(namespaces, &candidate).is_some() {
            i += 1;
            candidate = format!("pkg{i}");
        }
        ns_put(namespaces, &candidate, &pkg);
        candidate
    };
    format!("{ns}:{parent_name}")
}

/// One generated MXML element string via the shared XML
/// printer: `None` body renders the spaced self-closing
/// shape (`<name … />`, the reference dump shape), a
/// `Some` body rides as a raw fragment between paired
/// tags. Attribute values are printer-escaped.
/// The assembled document is then re-indented by
/// [`xml_pretty::pretty_format_xml`], which preserves
/// start-tag contents verbatim.
pub(super) fn render_element(name: &str, attrs: &[(String, String)], body: Option<&str>) -> String {
    use ash_print::xml::{XmlPrintOptions, element, empty_element, print_node_with_options, raw};
    let mut options = XmlPrintOptions::standalone();
    options.empty_element_space = true;
    let attr_refs: Vec<(&str, &str)> = attrs
        .iter()
        .map(|(attr_name, value)| (attr_name.as_str(), value.as_str()))
        .collect();
    let node = match body {
        None => empty_element::<String>(name, &attr_refs, &options),
        Some(inner) => element::<String>(name, &attr_refs, vec![raw(inner)], &options),
    };
    print_node_with_options(&node, &|_: &String| ash_doc_ir::Doc::empty(), &options).render(
        &ash_doc_ir::RenderOptions {
            max_width: usize::MAX,
            ..ash_doc_ir::RenderOptions::default()
        },
    )
}

/// MXML for one method's constructed object (Java
#[must_use]
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
pub fn generate_mxml(
    swf_version: i32,
    abc_index: &AbcIndexing,
    pack: &ScriptPack,
    deobfuscation_mode: i32,
) -> String {
    let mut out = String::new();
    let mut namespaces: Namespaces = vec![(
        "fx".to_string(),
        "http://ns.adobe.com/mxml/2009".to_string(),
    )];
    let Some(script) = pack
        .abc
        .scripts
        .get(usize::try_from(pack.script_index).unwrap_or(usize::MAX))
    else {
        return out;
    };
    let _pool = Avm2ConstantPool::new(pack.abc.clone());
    for ti in &pack.trait_indices {
        let Some(trait_) = script.traits.get(*ti) else {
            continue;
        };
        if trait_.tag() != 4 {
            continue;
        }
        let class_index = i32::try_from(trait_.type_or_target).unwrap_or(i32::MAX);
        let Some(instance) = pack
            .abc
            .instances
            .get(usize::try_from(class_index).unwrap_or(usize::MAX))
        else {
            continue;
        };
        let super_index = i32::try_from(instance.super_name).unwrap_or(i32::MAX);
        let tag_name = get_tag_name(pack, super_index, super_index, &mut namespaces);
        let mut tag_prop: Vec<(String, String)> = Vec::new();
        let mut tag_content = String::new();
        let items = convert_for_mxml(
            abc_index,
            pack,
            instance.init_method,
            class_index,
            trait_,
            swf_version,
            deobfuscation_mode,
        );
        for item in &items.stmts {
            let Some((target, value, init_property)) = stmt_assign_parts(item) else {
                continue;
            };
            if !init_property {
                continue;
            }
            let crate::ir::ExprKind::Member {
                base: Some(base),
                eval_name: Some(prop_name),
                ..
            } = &target.kind
            else {
                continue;
            };
            if !matches!(base.kind, crate::ir::ExprKind::This { .. }) {
                continue;
            }
            let prop_name = prop_name.to_string();
            let Some(val) = value.as_ref() else {
                continue;
            };
            if let Some((_receiver, Some(call_name), _args)) = call_parts(val) {
                let subtag = get_tag_name_named(pack, super_index, &prop_name, &mut namespaces);
                let mut inner = String::new();
                for matched in matching_method_traits_by_name(pack, class_index, &call_name) {
                    inner.push_str(&handle_mxml_method(
                        swf_version,
                        abc_index,
                        &mut namespaces,
                        pack,
                        class_index,
                        matched,
                        deobfuscation_mode,
                    ));
                }
                tag_content.push_str(&render_element(&subtag, &[], Some(&inner)));
            } else if let crate::ir::ExprKind::New { callee, args } = &val.kind {
                if let crate::ir::ExprKind::Member { display, .. } = &callee.kind {
                    let qualified = display.replace("::", ".");
                    if qualified == "mx.core.DeferredInstanceFromFunction"
                        && let Some(arg) = args.first()
                        && let crate::ir::ExprKind::Member {
                            base: Some(arg_base),
                            eval_name: Some(gp_name),
                            ..
                        } = &arg.kind
                        && matches!(arg_base.kind, crate::ir::ExprKind::This { .. })
                    {
                        for matched in matching_method_traits_by_name(pack, class_index, gp_name) {
                            tag_content.push_str(&handle_mxml_arr_method(
                                swf_version,
                                abc_index,
                                &mut namespaces,
                                pack,
                                class_index,
                                matched,
                                deobfuscation_mode,
                            ));
                        }
                    }
                }
            } else {
                tag_prop.push((prop_name.clone(), ecma_to_string(const_ecma_value(val))));
            }
        }
        let mut attrs: Vec<(String, String)> = namespaces
            .iter()
            .map(|(ns, uri)| (format!("xmlns:{ns}"), uri.clone()))
            .collect();
        if !tag_content.is_empty() {
            attrs.extend(tag_prop.iter().cloned());
        }
        out.push_str(&render_element(
            &tag_name,
            &attrs,
            if tag_content.is_empty() {
                None
            } else {
                Some(&tag_content)
            },
        ));
    }
    let hdr = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n";
    format!("{hdr}{}", pretty_format_xml(&out, 5))
}

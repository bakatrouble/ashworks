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

use std::collections::HashSet;
use std::fmt::Write as _;

use abc::structured::Trait;

use crate::flash::EcmaValue;

pub mod mxml_methods;
pub mod xml_pretty;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::model::call_property_avm2_item::CallPropertyAvm2Item;
use crate::flash::abc::avm2::model::construct_prop_avm2_item::ConstructPropAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::init_property_avm2_item::InitPropertyAvm2Item;
use crate::flash::abc::avm2::model::this_avm2_item::ThisAvm2Item;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::abc::types::method_body::convert_method_body_items;
use crate::flash::abc::types::traits::trait_convert::script_pack::{ScriptPack, find_body_rc};
use crate::graph::graph_target_item::GraphTargetItem;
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
#[allow(
    clippy::float_cmp,
    clippy::cast_possible_truncation,
    reason = "Java (int)dn == dn check; truncation is the semantics"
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
                crate::flash::ecma::number_to_string(d)
            }
        }
        Some(EcmaValue::Object(object)) => object.display_string().to_string(),
        Some(EcmaValue::Array(array)) => array.display_string(),
        // Java falls through to NotCompileTime.toString().
        Some(EcmaValue::NotCompileTime(_)) => "not_compile_time".to_string(),
        Some(EcmaValue::Decimal(decimal)) => decimal.to_string(),
        Some(EcmaValue::Float4(float4)) => format!(
            "float4({},{},{},{})",
            crate::flash::ecma::number_to_string(f64::from(float4.values[0])),
            crate::flash::ecma::number_to_string(f64::from(float4.values[1])),
            crate::flash::ecma::number_to_string(f64::from(float4.values[2])),
            crate::flash::ecma::number_to_string(f64::from(float4.values[3]))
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
) -> Vec<Box<dyn GraphTargetItem>> {
    let Some(body) = find_body_rc(&pack.abc, method_index) else {
        return Vec::new();
    };
    let mut convert_data = ConvertData::new();
    convert_data.deobfuscation_mode = deobfuscation_mode;
    convert_method_body_items(
        &pack.abc,
        abc_index,
        &body,
        swf_version,
        pack.script_index,
        class_index,
        &mut convert_data,
        vec![body.clone()],
        "??",
        &[],
        false,
        0,
        Some(vec![trait_.clone()]),
        &mut HashSet::new(),
        &HashSet::new(),
    )
}

/// Instance method/getter/setter traits named by a
/// multiname index (Java trait scans at
pub(super) fn matching_method_traits(
    pack: &ScriptPack,
    class_index: i32,
    name_index: i32,
) -> Vec<&Trait> {
    let mut ret = Vec::new();
    let Some(instance) = pack
        .abc
        .instances
        .get(usize::try_from(class_index).unwrap_or(usize::MAX))
    else {
        return ret;
    };
    for trait_ in &instance.traits {
        if i32::try_from(trait_.name).unwrap_or(0) == name_index && (1..=3).contains(&trait_.tag())
        {
            ret.push(trait_);
        }
    }
    ret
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

/// MXML for one method's constructed object (Java
#[must_use]
#[allow(
    clippy::too_many_lines,
    reason = "single Java method port (generateMxml)"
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
    let pool = Avm2ConstantPool::new(pack.abc.clone());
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
        let mut tag_prop = String::new();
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
        for item in &items {
            let Some(ip) = item.as_any().downcast_ref::<InitPropertyAvm2Item>() else {
                continue;
            };
            if ip.object.as_any().downcast_ref::<ThisAvm2Item>().is_none() {
                continue;
            }
            let prop_name = pool.multiname_get_name(
                ip.property_name.multiname_index,
                &HashSet::new(),
                &[],
                true,
                true,
            );
            let Some(val) = ip.base().value.as_ref() else {
                continue;
            };
            if let Some(call) = val.as_any().downcast_ref::<CallPropertyAvm2Item>() {
                if let Some(call_name) = call
                    .property_name
                    .as_any()
                    .downcast_ref::<FullMultinameAvm2Item>()
                {
                    let subtag = get_tag_name(
                        pack,
                        super_index,
                        ip.property_name.multiname_index,
                        &mut namespaces,
                    );
                    tag_content.push('<');
                    tag_content.push_str(&subtag);
                    tag_content.push('>');
                    for matched in
                        matching_method_traits(pack, class_index, call_name.multiname_index)
                    {
                        tag_content.push_str(&handle_mxml_method(
                            swf_version,
                            abc_index,
                            &mut namespaces,
                            pack,
                            class_index,
                            matched,
                            deobfuscation_mode,
                        ));
                    }
                    tag_content.push_str("</");
                    tag_content.push_str(&subtag);
                    tag_content.push('>');
                }
            } else if let Some(construct) = val.as_any().downcast_ref::<ConstructPropAvm2Item>() {
                if let Some(cp_name) = construct
                    .property_name
                    .as_any()
                    .downcast_ref::<FullMultinameAvm2Item>()
                {
                    let qualified = pool
                        .multiname_get_name_with_namespace(
                            cp_name.multiname_index,
                            &HashSet::new(),
                            true,
                        )
                        .to_raw_string();
                    if qualified == "mx.core.DeferredInstanceFromFunction"
                        && let Some(arg) = construct.args.first()
                        && let Some(get) = arg.as_any().downcast_ref::<GetPropertyAvm2Item>()
                        && get.object.as_any().downcast_ref::<ThisAvm2Item>().is_some()
                        && let Some(gp_name) = get
                            .property_name
                            .as_any()
                            .downcast_ref::<FullMultinameAvm2Item>()
                    {
                        for matched in
                            matching_method_traits(pack, class_index, gp_name.multiname_index)
                        {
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
                let _ = write!(
                    tag_prop,
                    " {prop_name}=\"{}\"",
                    ecma_to_string(val.get_result())
                );
            }
        }
        out.push('<');
        out.push_str(&tag_name);
        for (ns, uri) in &namespaces {
            let _ = write!(out, " xmlns:{ns}=\"{uri}\"");
        }
        if tag_content.is_empty() {
            out.push_str(" />");
        } else {
            out.push_str(&tag_prop);
            out.push('>');
            out.push_str(&tag_content);
            out.push_str("</");
            out.push_str(&tag_name);
            out.push('>');
        }
    }
    let hdr = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n";
    format!("{hdr}{}", pretty_format_xml(&out, 5))
}

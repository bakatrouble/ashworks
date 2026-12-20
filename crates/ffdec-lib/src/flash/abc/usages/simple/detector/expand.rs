// SPDX-License-Identifier: LGPL-3.0-or-later
//! Usage-expansion helpers of the simple detector
//! (Java private walker methods in `detect()`,
//! ABCSimpleUsageDetector.java:189-317,402-433).

use ash_abc_core::constant_pool::Multiname;
use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::generated::definition_table::{
    DAT_DECIMAL_INDEX, DAT_DOUBLE_INDEX, DAT_FLOAT_INDEX, DAT_INT_INDEX, DAT_MULTINAME_INDEX,
    DAT_NAMESPACE_INDEX, DAT_STRING_INDEX, DAT_UINT_INDEX,
};

use super::super::walker::find_body_index;
use super::{
    FLAG_HAS_OPTIONAL, FLAG_HAS_PARAMNAMES, ItemKind, UsagesMap, handle_usage, has_float_support,
};

/// Value kind: UTF-8 string (Java
/// `ValueKind.CONSTANT_Utf8 = 0x01`, ValueKind.java:53).
pub const VC_UTF8: u8 = 0x01;
/// Value kind: decimal-or-float (Java
/// `CONSTANT_DecimalOrFloat = 0x02`, ValueKind.java:33).
pub const VC_DECIMAL_OR_FLOAT: u8 = 0x02;
/// Value kind: int (Java `CONSTANT_Int = 0x03`,
/// ValueKind.java:38).
pub const VC_INT: u8 = 0x03;
/// Value kind: uint (Java `CONSTANT_UInt = 0x04`,
/// ValueKind.java:43).
pub const VC_UINT: u8 = 0x04;
/// Value kind: double (Java `CONSTANT_Double = 0x06`,
/// ValueKind.java:48).
pub const VC_DOUBLE: u8 = 0x06;
/// Value kind: namespace (Java `CONSTANT_Namespace
/// = 0x08`, ValueKind.java:78).
pub const VC_NAMESPACE: u8 = 0x08;
/// Value kind: private namespace (Java
/// `CONSTANT_PrivateNs = 0x05`, ValueKind.java:108).
pub const VC_PRIVATE_NS: u8 = 0x05;
/// Value kind: package namespace (Java
/// `CONSTANT_PackageNamespace = 0x16`, ValueKind.java:83).
pub const VC_PACKAGE_NAMESPACE: u8 = 0x16;
/// Value kind: package-internal namespace (Java
/// `CONSTANT_PackageInternalNs = 0x17`, ValueKind.java:88).
pub const VC_PACKAGE_INTERNAL_NS: u8 = 0x17;
/// Value kind: protected namespace (Java
/// `CONSTANT_ProtectedNamespace = 0x18`, ValueKind.java:93).
pub const VC_PROTECTED_NAMESPACE: u8 = 0x18;
/// Value kind: explicit namespace (Java
/// `CONSTANT_ExplicitNamespace = 0x19`, ValueKind.java:98).
pub const VC_EXPLICIT_NAMESPACE: u8 = 0x19;
/// Value kind: static-protected namespace (Java
/// `CONSTANT_StaticProtectedNs = 0x1A`, ValueKind.java:103).
pub const VC_STATIC_PROTECTED_NS: u8 = 0x1A;
/// Value kind: float4 (Java `CONSTANT_Float4 = 0x1E`,
/// ValueKind.java:113; used by the cleaner remap).
pub const VC_FLOAT4: u8 = 0x1E;

/// Namespace-value kinds routed to the namespace
/// expander (Java switch arms,
/// ABCSimpleUsageDetector.java:423-431).
#[must_use]
pub const fn is_namespace_value_kind(kind: u8) -> bool {
    matches!(
        kind,
        VC_NAMESPACE
            | VC_PACKAGE_NAMESPACE
            | VC_PACKAGE_INTERNAL_NS
            | VC_PROTECTED_NAMESPACE
            | VC_EXPLICIT_NAMESPACE
            | VC_STATIC_PROTECTED_NS
            | VC_PRIVATE_NS
    )
}

/// Records a namespace usage and, when new, its name
/// string usage (Java `handleUsageNamespace`,
/// ABCSimpleUsageDetector.java:189-198).
pub fn handle_usage_namespace(
    usages: &mut UsagesMap,
    abc: &Abc,
    index: i32,
    usage_description: &str,
) {
    if !handle_usage(usages, ItemKind::Namespace, index, usage_description) {
        return;
    }
    let Some(ns) = usize::try_from(index)
        .ok()
        .and_then(|pos| abc.pool.namespaces.get(pos))
    else {
        return;
    };
    let name_index = i32::try_from(ns.1).unwrap_or(i32::MAX);
    handle_usage(
        usages,
        ItemKind::String,
        name_index,
        &format!("ns{index}/name"),
    );
}

/// Records a namespace-set usage and, when new, each
/// member namespace (Java `handleUsageNamespaceSet`,
/// ABCSimpleUsageDetector.java:200-211).
pub fn handle_usage_namespace_set(
    usages: &mut UsagesMap,
    abc: &Abc,
    index: i32,
    usage_description: &str,
) {
    if !handle_usage(usages, ItemKind::NamespaceSet, index, usage_description) {
        return;
    }
    let Some(members) = usize::try_from(index)
        .ok()
        .and_then(|pos| abc.pool.ns_sets.get(pos))
    else {
        return;
    };
    let members: Vec<i32> = members
        .iter()
        .map(|m| i32::try_from(*m).unwrap_or(-1))
        .collect();
    for member in members {
        handle_usage_namespace(usages, abc, member, &format!("nss{index}/ns{member}"));
    }
}

/// Records a multiname usage and, when new, its owned
/// name/namespace/namespace-set and typename parts
/// (Java `handleUsageMultiname`,
/// ABCSimpleUsageDetector.java:213-236).
pub fn handle_usage_multiname(
    usages: &mut UsagesMap,
    abc: &Abc,
    index: i32,
    usage_description: &str,
) {
    if !handle_usage(usages, ItemKind::Multiname, index, usage_description) {
        return;
    }
    let Some(multiname) = usize::try_from(index)
        .ok()
        .and_then(|pos| abc.pool.multinames.get(pos))
    else {
        return;
    };
    // Java hasOwnName / hasOwnNamespace /
    // hasOwnNamespaceSet dispatch over Multiname kinds
    // (ABCSimpleUsageDetector.java:221-229).
    let own_name: Option<u32> = match multiname {
        Multiname::QName { name, .. }
        | Multiname::QNameA { name, .. }
        | Multiname::RTQName { name, .. }
        | Multiname::RTQNameA { name, .. }
        | Multiname::Multiname { name, .. }
        | Multiname::MultinameA { name, .. }
        | Multiname::TypeName { name, .. } => Some(*name),
        Multiname::RTQNameL
        | Multiname::RTQNameLA
        | Multiname::MultinameL { .. }
        | Multiname::MultinameLA { .. } => None,
    };
    if let Some(name) = own_name {
        handle_usage(
            usages,
            ItemKind::String,
            i32::try_from(name).unwrap_or(i32::MAX),
            &format!("mn{index}/name"),
        );
    }
    let own_namespace: Option<u32> = match multiname {
        Multiname::QName { ns, .. } | Multiname::QNameA { ns, .. } => Some(*ns),
        _ => None,
    };
    if let Some(ns) = own_namespace {
        handle_usage_namespace(
            usages,
            abc,
            i32::try_from(ns).unwrap_or(i32::MAX),
            &format!("mn{index}/namespace"),
        );
    }
    let own_ns_set: Option<u32> = match multiname {
        Multiname::Multiname { ns_set, .. }
        | Multiname::MultinameA { ns_set, .. }
        | Multiname::MultinameL { ns_set }
        | Multiname::MultinameLA { ns_set } => Some(*ns_set),
        _ => None,
    };
    if let Some(ns_set) = own_ns_set {
        handle_usage_namespace_set(
            usages,
            abc,
            i32::try_from(ns_set).unwrap_or(i32::MAX),
            &format!("mn{index}/namespace_set"),
        );
    }
    if let Multiname::TypeName { name, params } = multiname {
        let qname_index = i32::try_from(*name).unwrap_or(i32::MAX);
        let params: Vec<i32> = params
            .iter()
            .map(|p| i32::try_from(*p).unwrap_or(-1))
            .collect();
        handle_usage_multiname(usages, abc, qname_index, &format!("mn{index}/qname"));
        for (i, param) in params.iter().enumerate() {
            handle_usage_multiname(usages, abc, *param, &format!("mn{index}/param{i}"));
        }
    }
}

/// Records a method-info usage and, when new, its
/// name/param-name/optional/param-type/return-type
/// usages and its body (Java `handleUsageMethodInfo`,
/// ABCSimpleUsageDetector.java:238-267).
pub fn handle_usage_method_info(
    usages: &mut UsagesMap,
    abc: &Abc,
    index: i32,
    usage_description: &str,
) {
    if !handle_usage(usages, ItemKind::MethodInfo, index, usage_description) {
        return;
    }
    let Some(method) = usize::try_from(index)
        .ok()
        .and_then(|pos| abc.methods.get(pos))
    else {
        return;
    };
    handle_usage(
        usages,
        ItemKind::String,
        i32::try_from(method.name).unwrap_or(i32::MAX),
        &format!("{usage_description}/name"),
    );
    if method.flags & FLAG_HAS_PARAMNAMES != 0 {
        for (i, param_name) in method.param_names.iter().enumerate() {
            handle_usage(
                usages,
                ItemKind::String,
                i32::try_from(*param_name).unwrap_or(i32::MAX),
                &format!("{usage_description}/param_names/pn{i}"),
            );
        }
    }
    if method.flags & FLAG_HAS_OPTIONAL != 0 {
        for (i, (value_index, value_kind)) in method.optional.iter().enumerate() {
            handle_usage_value_kind(
                usages,
                abc,
                *value_kind,
                i32::try_from(*value_index).unwrap_or(i32::MAX),
                &format!("{usage_description}/optional/op{i}"),
            );
        }
    }
    for (i, param_type) in method.params.iter().enumerate() {
        handle_usage_multiname(
            usages,
            abc,
            i32::try_from(*param_type).unwrap_or(i32::MAX),
            &format!("{usage_description}/param_types/pt{i}"),
        );
    }
    handle_usage_multiname(
        usages,
        abc,
        i32::try_from(method.return_type).unwrap_or(i32::MAX),
        &format!("{usage_description}/return_type"),
    );
    let body_index = find_body_index(abc, index);
    if body_index > -1 {
        handle_usage_method_body(
            usages,
            abc,
            body_index,
            &format!("{usage_description}/method_body"),
        );
    }
}

/// Records a method-body usage and, when new, its
/// exception and code-operand usages (Java
/// `handleUsageMethodBody`,
/// ABCSimpleUsageDetector.java:269-317). The upstream
/// `DAT_CLASS_INDEX` arm is a no-op and the
/// `DAT_METHOD_INDEX` arm is commented out; both are
/// preserved as written.
pub fn handle_usage_method_body(
    usages: &mut UsagesMap,
    abc: &Abc,
    index: i32,
    usage_description: &str,
) {
    if !handle_usage(usages, ItemKind::MethodBody, index, usage_description) {
        return;
    }
    let Some(body) = usize::try_from(index)
        .ok()
        .and_then(|pos| abc.bodies.get(pos))
    else {
        return;
    };
    for (i, exception) in body.exceptions.iter().enumerate() {
        handle_usage_multiname(
            usages,
            abc,
            i32::try_from(exception.variable_name).unwrap_or(i32::MAX),
            &format!("{usage_description}/exceptions/ex{i}/name"),
        );
        handle_usage_multiname(
            usages,
            abc,
            i32::try_from(exception.type_name).unwrap_or(i32::MAX),
            &format!("{usage_description}/exceptions/ex{i}/type"),
        );
    }
    let decoded = Avm2Code::from_code_bytes(&body.code, Some(body));
    for (i, ins) in decoded.code.iter().enumerate() {
        for (operand_pos, operand_kind) in ins.definition.operands.iter().enumerate() {
            let operand = ins.operands.get(operand_pos).copied().unwrap_or(0);
            let operand_description = format!("{usage_description}/code/ins{i}/op{operand_pos}");
            // Upstream DAT_CLASS_INDEX arm is a no-op
            // and DAT_METHOD_INDEX is commented out
            // (ABCSimpleUsageDetector.java:285-295);
            // both fall through to the wildcard here.
            match *operand_kind {
                DAT_DOUBLE_INDEX => {
                    handle_usage(usages, ItemKind::Double, operand, &operand_description);
                }
                DAT_INT_INDEX => {
                    handle_usage(usages, ItemKind::Int, operand, &operand_description);
                }
                DAT_MULTINAME_INDEX => {
                    handle_usage_multiname(usages, abc, operand, &operand_description);
                }
                DAT_NAMESPACE_INDEX => {
                    handle_usage_namespace(usages, abc, operand, &operand_description);
                }
                DAT_STRING_INDEX => {
                    handle_usage(usages, ItemKind::String, operand, &operand_description);
                }
                DAT_UINT_INDEX => {
                    handle_usage(usages, ItemKind::Uint, operand, &operand_description);
                }
                DAT_FLOAT_INDEX => {
                    handle_usage(usages, ItemKind::Float, operand, &operand_description);
                }
                DAT_DECIMAL_INDEX => {
                    handle_usage(usages, ItemKind::Decimal, operand, &operand_description);
                }
                _ => {}
            }
        }
    }
}

/// Records a typed constant usage routed by value
/// kind (Java `handleUsageValueKind`,
/// ABCSimpleUsageDetector.java:402-433).
pub fn handle_usage_value_kind(
    usages: &mut UsagesMap,
    abc: &Abc,
    value_kind: u8,
    value_index: i32,
    description: &str,
) {
    match value_kind {
        VC_INT => {
            handle_usage(usages, ItemKind::Int, value_index, description);
        }
        VC_UINT => {
            handle_usage(usages, ItemKind::Uint, value_index, description);
        }
        VC_DOUBLE => {
            handle_usage(usages, ItemKind::Double, value_index, description);
        }
        VC_UTF8 => {
            handle_usage(usages, ItemKind::String, value_index, description);
        }
        VC_DECIMAL_OR_FLOAT => {
            if has_float_support(abc) {
                handle_usage(usages, ItemKind::Float, value_index, description);
            } else {
                handle_usage(usages, ItemKind::Decimal, value_index, description);
            }
        }
        kind if is_namespace_value_kind(kind) => {
            handle_usage_namespace(usages, abc, value_index, description);
        }
        _ => {}
    }
}

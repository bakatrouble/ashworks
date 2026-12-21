//! Resolver: class and interface definition resolution.
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/internal/as2/resolver.rs (split)`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository: moved from resolver.rs verbatim except imports; `resolve_intrinsic_class` added.

use super::ModuleContext;
use super::expr::{resolve_expr, resolve_function, resolve_opt_type_name};
use crate::ast;
use crate::hir;
use crate::span::{Span, Spanned};
use indexmap::IndexMap;
use std::collections::{HashMap, HashSet};

pub(super) fn resolve_interface(
    context: &mut ModuleContext,
    name: String,
    extends: Option<&Spanned<String>>,
    body: &[Spanned<ast::FunctionSignature>],
) -> hir::Interface {
    let expanded_extends = if let Some(extends) = extends {
        let expanded = context.expand_typename(&extends.value);
        context.add_dependency(extends.span, &expanded, true);
        Some(expanded)
    } else {
        None
    };
    let mut functions = IndexMap::new();
    for function in body {
        let Some(function_name) = function.name.as_ref() else {
            context.error("All member functions need to have names.", function.span);
            continue;
        };
        if function.function_type != ast::FunctionType::Regular {
            context.error(
                "Getter/setter declarations are not permitted in interfaces.",
                function.span,
            );
            continue;
        }
        if functions
            .insert(
                function_name.value.clone(),
                hir::FunctionSignature {
                    name: Some(Spanned::new(
                        function_name.span,
                        function_name.value.clone(),
                    )),
                    args: function
                        .args
                        .iter()
                        .map(|arg| hir::FunctionArgument {
                            name: arg.name.clone(),
                            type_name: resolve_opt_type_name(context, arg.type_name.as_ref()),
                            register: None,
                        })
                        .collect(),
                    return_type: resolve_opt_type_name(context, function.return_type.as_ref()),
                },
            )
            .is_some()
        {
            context.error(
                "The same member name may not be repeated more than once.",
                function_name.span,
            );
        }
    }
    hir::Interface {
        name,
        extends: expanded_extends,
        functions,
    }
}

/// Function-member registration extracted from `resolve_class`
/// (layout/complexity split; body unchanged apart from
/// `continue` → `return`).
#[expect(
    clippy::too_many_arguments,
    reason = "class-member registration state bundle (upstream resolve_class locals)"
)]
fn resolve_function_member<'m>(
    context: &mut ModuleContext,
    function: &'m ast::Function,
    member: &Spanned<ast::ClassMember>,
    attributes: &'m std::collections::HashMap<ast::ClassMemberAttribute, Span>,
    class_name_value: &str,
    seen_names: &mut HashSet<String>,
    virtual_properties: &mut IndexMap<String, hir::VirtualProperty>,
    functions: &mut IndexMap<
        String,
        (
            &'m ast::Function,
            &'m std::collections::HashMap<ast::ClassMemberAttribute, Span>,
        ),
    >,
    constructor: &mut Option<&'m ast::Function>,
) {
    let Some(function_name) = function.signature.name.clone() else {
        context.error("All member functions need to have names.", member.span);
        return;
    };
    let internal_name = match function.signature.function_type {
        ast::FunctionType::Getter => format!("__get__{}", function_name.value),
        ast::FunctionType::Setter => format!("__set__{}", function_name.value),
        ast::FunctionType::GetterSetter => {
            context.error(
                "Combined get/set member declarations cannot be compiled (printer-only form).",
                function_name.span,
            );
            function_name.value.clone()
        }
        ast::FunctionType::Regular => function_name.value.clone(),
    };
    if !seen_names.insert(internal_name.clone()) {
        context.error(
            "The same member name may not be repeated more than once.",
            function_name.span,
        );
        return;
    }
    if function.signature.function_type != ast::FunctionType::Regular {
        let property = virtual_properties
            .entry(function_name.value.clone())
            .or_insert_with(|| hir::VirtualProperty {
                name: function_name.value.clone(),
                getter: None,
                setter: None,
                // See a bug here? The first definition classes the staticness for the whole property. This matches Flash.
                is_static: attributes.contains_key(&ast::ClassMemberAttribute::Static),
            });
        match function.signature.function_type {
            ast::FunctionType::Regular => unreachable!(),
            ast::FunctionType::Getter => {
                property.getter = Some(internal_name.clone());
            }
            ast::FunctionType::Setter => {
                property.setter = Some(internal_name.clone());
            }
            ast::FunctionType::GetterSetter => {
                // Rejected above (printer-only form); no
                // accessor registration.
            }
        }
    }
    if function_name.value == class_name_value {
        if let Some(attr_span) = attributes.get(&ast::ClassMemberAttribute::Static) {
            context.error(
                "The only attributes allowed for constructor functions are public and private.",
                *attr_span,
            );
            return;
        }
        if function.signature.function_type != ast::FunctionType::Regular {
            context.error(
                "The only attributes allowed for constructor functions are public and private.",
                function_name.span,
            );
            return;
        }
        *constructor = Some(function);
    } else {
        context.add_class_member(
            &function_name.value,
            attributes.contains_key(&ast::ClassMemberAttribute::Static),
        );
        functions.insert(internal_name, (function, attributes));
    }
}

/// Variable-member resolution extracted from `resolve_class`
/// (layout/complexity split; body unchanged apart from
/// `continue` → `return`).
fn resolve_field_member(
    context: &mut ModuleContext,
    declaration: &ast::Declaration,
    attributes: &std::collections::HashMap<ast::ClassMemberAttribute, Span>,
    seen_names: &mut HashSet<String>,
    fields: &mut IndexMap<String, hir::Field>,
) {
    if !seen_names.insert(declaration.name.value.clone()) {
        context.error(
            "The same member name may not be repeated more than once.",
            declaration.name.span,
        );
        return;
    }
    context.add_class_member(
        &declaration.name.value,
        attributes.contains_key(&ast::ClassMemberAttribute::Static),
    );
    // If the value is anything other than a constant (not identifier), throw an error
    if let Some(value) = &declaration.value {
        if let ast::ExprKind::Constant(
            ast::ConstantKind::String(_)
            | ast::ConstantKind::Float(_)
            | ast::ConstantKind::Integer(_),
        ) = &value.value
        {
        } else {
            context.error(
                "Variables may only be initialized with constants.",
                value.span,
            );
            return;
        }
    }
    fields.insert(
        declaration.name.value.clone(),
        hir::Field {
            type_name: resolve_opt_type_name(context, declaration.type_name.as_ref()),
            value: declaration
                .value
                .as_ref()
                .map(|expr| resolve_expr(context, expr)),
            is_static: attributes.contains_key(&ast::ClassMemberAttribute::Static),
        },
    );
}

pub(super) fn resolve_class(
    context: &mut ModuleContext,
    class_name: Spanned<String>,
    extends: Option<&Spanned<String>>,
    implements: &[Spanned<String>],
    members: &[(
        Spanned<ast::ClassMember>,
        HashMap<ast::ClassMemberAttribute, Span>,
    )],
) -> hir::Class {
    // Implicit `import path.to.MyOwnClass`
    let segments: Vec<&str> = class_name.split('.').collect();
    if segments.len() > 1 {
        context.import(
            class_name.span,
            segments[..segments.len() - 1]
                .iter()
                .map(|s| (*s).to_owned())
                .collect(),
            segments[segments.len() - 1].to_owned(),
        );
    }

    let expanded_extends = if let Some(extends) = extends {
        let expanded = context.expand_typename(&extends.value);
        context.add_dependency(extends.span, &expanded, true);
        Some(expanded)
    } else {
        None
    };
    let mut expanded_implements = vec![];
    for interface in implements {
        let expanded = context.expand_typename(&interface.value);
        context.add_dependency(interface.span, &expanded, true);
        expanded_implements.push(expanded);
    }
    let mut seen_names = HashSet::new();
    let mut fields = IndexMap::new();

    // Functions/constructor will be resolved later, once we know all the class member names
    let mut functions = IndexMap::new();
    let mut virtual_properties = IndexMap::new();
    let mut constructor = None;

    for (member, attributes) in members {
        if attributes.contains_key(&ast::ClassMemberAttribute::Intrinsic) {
            context.error(
                "`intrinsic` members are only permitted in intrinsic classes.",
                member.span,
            );
            continue;
        }
        match &member.value {
            ast::ClassMember::Function(function) => {
                resolve_function_member(
                    context,
                    function,
                    member,
                    attributes,
                    &class_name.value,
                    &mut seen_names,
                    &mut virtual_properties,
                    &mut functions,
                    &mut constructor,
                );
            }
            ast::ClassMember::Variable(declaration) => {
                resolve_field_member(
                    context,
                    declaration,
                    attributes,
                    &mut seen_names,
                    &mut fields,
                );
            }
        }
    }

    let mut resolved_functions = IndexMap::new();
    for (name, (function, attributes)) in functions {
        resolved_functions.insert(
            name,
            hir::Method {
                function: resolve_function(
                    context,
                    function,
                    attributes.contains_key(&ast::ClassMemberAttribute::Static),
                ),
                is_static: attributes.contains_key(&ast::ClassMemberAttribute::Static),
            },
        );
    }
    let resolved_constructor = constructor.map_or_else(
        || hir::Function {
            signature: hir::FunctionSignature {
                name: Some(class_name.clone()),
                ..Default::default()
            },
            body: vec![], // TODO super()
            ..Default::default()
        },
        |function| resolve_function(context, function, false),
    );

    hir::Class {
        name: class_name.value,
        extends: expanded_extends,
        implements: expanded_implements,
        functions: resolved_functions,
        fields,
        constructor: resolved_constructor,
        virtual_properties,
    }
}

/// `intrinsic class` resolution (addition): signatures
/// only, emitted interface-style so player builtins are never
/// shadowed. Bodies and variable members are loud errors.
pub(super) fn resolve_intrinsic_class(
    context: &mut ModuleContext,
    name: String,
    extends: Option<&Spanned<String>>,
    members: &[(
        Spanned<ast::ClassMember>,
        std::collections::HashMap<ast::ClassMemberAttribute, Span>,
    )],
) -> hir::Interface {
    let mut signatures = vec![];
    for (member, _attributes) in members {
        match &member.value {
            ast::ClassMember::Function(function) => {
                if !function.body.is_empty() {
                    context.error("Intrinsic functions must not have bodies.", member.span);
                    continue;
                }
                signatures.push(Spanned::new(member.span, function.signature.clone()));
            }
            ast::ClassMember::Variable(_) => {
                context.error("Intrinsic classes may only declare functions.", member.span);
            }
        }
    }
    resolve_interface(context, name, extends, &signatures)
}

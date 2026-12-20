//! `primitive_expr` split from `exprs` for the layout cap.

use crate::dom::{Attribute, PrimitiveKind};

use super::super::Codegen;

impl Codegen<'_> {
    /// `parsePrimitive` leaves → AS3 literals: the typed
    /// `TextParser.parseValue` dispatch (`PrimitiveBuilder.java:214-230`
    /// — flags are CDATA-only there, desc is the type name) rendered
    /// through `ValueInitializer.formatExpr`; failures log the same
    /// diagnostics and fall back to the legacy literal so emission
    /// stays total. Empty text keeps the legacy default (Java splits
    /// `<fx:int/>` InitializerRequired from `<fx:int></fx:int>`
    /// InvalidTextForType, and the DOM keeps no text-node presence).
    pub(crate) fn primitive_expr(
        &mut self,
        kind: PrimitiveKind,
        text: &str,
        attributes: &[Attribute],
        line: u32,
    ) -> genco_lang_as3::Tokens {
        let _ = attributes;
        let t = text.trim();
        let ty = super::primitive_type(kind);
        match super::super::values::parse_typed_value(
            t,
            ty,
            super::super::values::TextFlags::default(),
        ) {
            Ok(parsed) => {
                // Class-typed values name a class (`ImportGenerator`
                // picks the import up during DOM processing in Java;
                // here, directly).
                if let super::super::values::ParsedValue::Bare(s) = &parsed
                    && s.contains('.')
                {
                    self.import(s);
                }
                parsed.format_for(ty)
            }
            Err(diags) => {
                if !t.is_empty() {
                    for diag in &diags {
                        self.validation_errors
                            .push(super::super::model::ValidationError {
                                line,
                                message: diag.message(ty),
                            });
                    }
                }
                match kind {
                    PrimitiveKind::String => super::super::genco_render::quoted(t),
                    PrimitiveKind::Number | PrimitiveKind::Int | PrimitiveKind::UInt => {
                        if t.is_empty() {
                            super::super::genco_render::raw("0")
                        } else {
                            super::super::genco_render::raw(t)
                        }
                    }
                    PrimitiveKind::Boolean => {
                        if t.is_empty() {
                            super::super::genco_render::raw("false")
                        } else {
                            super::super::genco_render::raw(t)
                        }
                    }
                    PrimitiveKind::Class => {
                        if t.contains('.') {
                            self.import(t);
                        }
                        super::super::genco_render::raw(t)
                    }
                    PrimitiveKind::Function => super::super::genco_render::raw(t),
                }
            }
        }
    }
}

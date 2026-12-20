//! `fx:Binding` entry emission and public-source detection
//! (split from `mod.rs` for the 400-line cap).

use genco::quote;

use super::super::genco_render::{indented, quoted};
use super::super::{Codegen, Emitter};

impl Codegen<'_> {
    /// One `fx:Binding` entry (`emitBindingsSetup`, `fromBindingNode`):
    /// bare public sources take the `null` source function plus the
    /// trailing source name; other sources take the untyped
    /// `function():*` form. The destination setter is always a closure
    /// (template `isSimpleChain` excludes binding-node expressions).
    pub(super) fn emit_fx_binding_entry(
        &self,
        e: &mut Emitter,
        idx: usize,
        source: &genco_lang_as3::Tokens,
        dest: &genco_lang_as3::Tokens,
        line: u32,
    ) {
        e.push_tokens(super::super::genco_render::binding_head(
            "        ",
            "mx.binding.Binding",
            idx,
        ));
        let source_text = super::super::genco_render::render_line(source);
        let dest_text = super::super::genco_render::render_line(dest);
        let public_src = self.is_public_source(&source_text);
        if public_src {
            e.push_tokens(super::super::genco_render::indented(
                "            ",
                genco::quote!(null,),
            ));
        } else {
            e.push_tokens(super::super::genco_render::indented(
                "            ",
                genco::quote!(function():*),
            ));
            e.push_tokens(super::super::genco_render::open_brace("            "));
            e.embed_tokens_compile_only(
                indented("                ", quote!(return ($source);)),
                usize::try_from(line).unwrap_or(0),
            );
            e.push_tokens(super::super::genco_render::punct_line("            ", "},"));
        }
        e.push_tokens(super::super::genco_render::indented(
            "            ",
            genco::quote!(function(value:*):void),
        ));
        e.push_tokens(super::super::genco_render::open_brace("            "));
        e.embed_tokens_compile_only(
            indented("                ", quote!($dest = value;)),
            usize::try_from(line).unwrap_or(0),
        );
        e.push_tokens(super::super::genco_render::punct_line("            ", "},"));
        if public_src {
            e.push_tokens(indented("            ", quote!($(quoted(&dest_text)),)));
            let mut close = quoted(&source_text);
            close.append(");");
            e.push_tokens(indented("            ", close));
        } else {
            let mut close = quoted(&dest_text);
            close.append(");");
            e.push_tokens(indented("            ", close));
        }
        e.push_blank();
    }

    /// Whether `source` names a public document property (template
    /// `isSourcePublicProperty`, `BindingExpression.java:202-232`):
    /// a bare identifier the skeleton class carries as a public
    /// *instance* property — an own member, a script `public var`,
    /// or an inherited instance trait of the document superclass
    /// chain (sibling `.as`/`.mxml` or SWC). Statics never qualify
    /// (`Type.getProperty` reads the instance trait table).
    pub(super) fn is_public_source(&self, source: &str) -> bool {
        let name = source.trim().trim_start_matches('(').trim_end_matches(')');
        super::super::scope::is_valid_identifier(name)
            && (self.members.contains_key(name)
                || self.script_has_public_var(name)
                || self
                    .component_info_for(&self.root_class)
                    .and_then(|info| info.properties.get(name).cloned())
                    .is_some_and(|prop| !prop.is_static))
    }

    /// Whether `source` names a *static* trait of the document
    /// class: a script `public static var/const`, or a static
    /// property anywhere in the document superclass chain (the
    /// sibling-`.as` superclass case). Java's
    /// `isSourcePublicProperty` reads the skeleton class's
    /// *instance* trait table (`Type.getProperty`,
    /// `BindingExpression.java:202-232`), so a bare static never
    /// takes the 5-argument `null` form — it compiles to the
    /// function form like any other expression. Names resolving
    /// nowhere (globals such as `NaN`) keep the legacy bare shape.
    pub(super) fn is_static_doc_source(&self, source: &str) -> bool {
        let name = source.trim().trim_start_matches('(').trim_end_matches(')');
        if !super::super::scope::is_valid_identifier(name) {
            return false;
        }
        self.scripts.iter().any(|script| {
            script.split(';').any(|stmt| {
                stmt.split_whitespace()
                    .collect::<Vec<_>>()
                    .windows(4)
                    .any(|w| {
                        w[0] == "public"
                            && w[1] == "static"
                            && matches!(w[2], "var" | "const")
                            && w[3].split(':').next() == Some(name)
                    })
            })
        }) || self
            .component_info_for(&self.root_class)
            .and_then(|info| info.properties.get(name).cloned())
            .is_some_and(|prop| prop.is_static)
    }

    /// Whether a `<fx:Script>` body declares `public var <name>`.
    fn script_has_public_var(&self, name: &str) -> bool {
        self.scripts.iter().any(|script| {
            script.split(';').any(|stmt| {
                stmt.split_whitespace()
                    .collect::<Vec<_>>()
                    .windows(3)
                    .any(|w| {
                        w[0] == "public" && w[1] == "var" && w[2].split(':').next() == Some(name)
                    })
            })
        })
    }
}

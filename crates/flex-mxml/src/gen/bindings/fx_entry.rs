//! `fx:Binding` entry emission and public-source detection
//! (split from `mod.rs` for the 400-line cap).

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
        source: &str,
        dest: &str,
    ) {
        e.push_line(&format!(
            "        result[{idx}] = new mx.binding.Binding(this,"
        ));
        let public_src = self.is_public_source(source);
        if public_src {
            e.push_line("            null,");
        } else {
            e.push_line("            function():*");
            e.push_line("            {");
            e.push_line(&format!("                return ({source});"));
            e.push_line("            },");
        }
        e.push_line("            function(value:*):void");
        e.push_line("            {");
        e.push_line(&format!("                {dest} = value;"));
        e.push_line("            },");
        if public_src {
            e.push_line(&format!("            \"{dest}\","));
            e.push_line(&format!("            \"{source}\");"));
        } else {
            e.push_line(&format!("            \"{dest}\");"));
        }
        e.push_blank();
    }

    /// Whether `source` names a public document property (template
    /// `isSourcePublicProperty`): a bare identifier declared as a
    /// member or a script `public var`.
    pub(super) fn is_public_source(&self, source: &str) -> bool {
        let name = source.trim().trim_start_matches('(').trim_end_matches(')');
        super::super::scope::is_valid_identifier(name)
            && (self.members.contains_key(name) || self.script_has_public_var(name))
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

//! File-internal private namespace: `<basename>$<ticket>` pool entry.

use crate::constant_pool::C_PRIVATE_NS;

impl super::Emitter<'_> {
    /// File-internal private namespace pool index, created once: the
    /// reference names it `<basename>$<ticket>`
    /// (`Context.getFileInternalNamespaceName`, process-wide ticket
    /// counter). The merge zeroes private names when debugging is off,
    /// so only the unoptimized ABC size observes the string. Classes
    /// whose only ancestor is `Object` materialize the namespace before
    /// any superclass chain loads consume tickets (`$1`, verified on
    /// single-file probes); anything deeper keeps the `$30` size class
    /// (exact per-compilation tickets need driver-side simulation).
    pub(super) fn file_private_ns(&mut self) -> u32 {
        if let Some(ns) = self.file_private_ns {
            return ns;
        }
        let object_only =
            matches!(&self.cur_class, Some(cur) if cur.chain.as_slice() == ["Object"]);
        // Generated-unit kinds seed structurally (per-unit constants in
        // the reference, verified independent of program shape): the
        // FlexInit and Styles generated sources take `$0`, the
        // SystemManager loader wrapper `$1`, the FlexModuleFactory
        // generated subclass `$2`. User files keep the chain rule below.
        let kind_ticket = |base: &str| -> Option<u32> {
            if base.ends_with("_FlexInit-generated.as") || base.ends_with("_Styles.as") {
                Some(0)
            } else if base.contains("_mx_managers_SystemManager") {
                Some(1)
            } else if base.contains("_mx_core_FlexModuleFactory") {
                Some(2)
            } else {
                None
            }
        };
        let name = match &self.source_name {
            Some(src) => {
                let base = src.rsplit(['/', '\\']).next().unwrap_or(src.as_str());
                let ticket = kind_ticket(base).unwrap_or(if object_only { 1 } else { 30 });
                format!("{base}${ticket}")
            }
            None => String::new(),
        };
        let name_idx = self.pool.string(&name);
        let ns = self.pool.namespace(C_PRIVATE_NS, name_idx);
        self.file_private_ns = Some(ns);
        ns
    }
}

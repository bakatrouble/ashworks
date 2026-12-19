//! File-internal private namespace: `<basename>$<rank>` pool entry.

use abc_core::constant_pool::C_PRIVATE_NS;

impl super::Emitter<'_> {
    /// File-internal private namespace pool index, created once: the
    /// reference names it `<basename>$<ticket>`
    /// (`Context.getFileInternalNamespaceName`, process-wide ticket
    /// counter). The merge zeroes private names when debugging is off,
    /// so only the unoptimized ABC size observes the string. The rank
    /// is driver-supplied verbatim ([`Emitter::set_file_private_rank`]:
    /// the unit's index in sorted source-name order, see
    /// `docs/workflow/file-private-namespaces.md`); emission without a
    /// driver rank defaults to `0`.
    pub(super) fn file_private_ns(&mut self) -> u32 {
        if let Some(ns) = self.file_private_ns {
            return ns;
        }
        let name = match &self.source_name {
            Some(src) => {
                let base = src.rsplit(['/', '\\']).next().unwrap_or(src.as_str());
                format!("{base}${}", self.file_private_rank.unwrap_or(0))
            }
            None => String::new(),
        };
        let name_idx = self.pool.string(&name);
        let ns = self.pool.namespace(C_PRIVATE_NS, name_idx);
        self.file_private_ns = Some(ns);
        ns
    }
}

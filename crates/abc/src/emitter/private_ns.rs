//! File-internal private namespace: `<basename>$<ticket>` pool entry.

use crate::constant_pool::C_PRIVATE_NS;

impl super::Emitter<'_> {
    /// File-internal private namespace pool index, created once: the
    /// reference names it `<basename>$<ticket>`
    /// (`Context.getFileInternalNamespaceName`, process-wide ticket
    /// counter). The merge zeroes private names when debugging is off,
    /// so only the unoptimized ABC size observes the string. The
    /// ticket is driver-supplied verbatim ([`Emitter::set_file_private_ticket`],
    /// exact per-compilation batch simulation); emission without a
    /// driver ticket defaults to `0`, the counter's first value.
    pub(super) fn file_private_ns(&mut self) -> u32 {
        if let Some(ns) = self.file_private_ns {
            return ns;
        }
        let name = match &self.source_name {
            Some(src) => {
                let base = src.rsplit(['/', '\\']).next().unwrap_or(src.as_str());
                format!("{base}${}", self.file_private_ticket.unwrap_or(0))
            }
            None => String::new(),
        };
        let name_idx = self.pool.string(&name);
        let ns = self.pool.namespace(C_PRIVATE_NS, name_idx);
        self.file_private_ns = Some(ns);
        ns
    }
}

//! Parse-payload codec helpers for resolve state and census
//! rows (split from `cache_parse` for the layout cap).

use crate::cache_codec::Reader;
use crate::cache_codec::{put_bytes, put_len, put_opt_text, put_text, put_texts};
use crate::resolve_state::{MultiName, UnitResolveState};

pub(crate) fn put_opt_bytes(w: &mut Vec<u8>, value: Option<&Vec<u8>>) {
    match value {
        Some(bytes) => {
            w.push(1);
            put_bytes(w, bytes);
        }
        None => w.push(0),
    }
}

fn put_multiname(w: &mut Vec<u8>, name: &MultiName) {
    put_texts(w, &name.namespaces);
    put_text(w, &name.local);
}

fn put_multinames(w: &mut Vec<u8>, names: &[MultiName]) {
    put_len(w, names.len());
    for name in names {
        put_multiname(w, name);
    }
}

fn put_histories(w: &mut Vec<u8>, history: &[(MultiName, String)]) {
    put_len(w, history.len());
    for (name, qname) in history {
        put_multiname(w, name);
        put_text(w, qname);
    }
}

pub(crate) fn put_resolve_state(w: &mut Vec<u8>, state: &UnitResolveState) {
    put_multinames(w, &state.inheritance);
    put_multinames(w, &state.namespaces);
    put_multinames(w, &state.types);
    put_multinames(w, &state.expressions);
    put_histories(w, &state.inheritance_history);
    put_histories(w, &state.namespace_history);
    put_histories(w, &state.type_history);
    put_histories(w, &state.expression_history);
    put_texts(w, &state.import_packages);
    put_texts(w, &state.import_definitions);
    put_len(w, state.ambiguous.len());
    for (name, first, second) in &state.ambiguous {
        put_multiname(w, name);
        put_text(w, first);
        put_text(w, second);
    }
}

pub(crate) fn put_census(w: &mut Vec<u8>, census: &[abc::emitter::ClassCensus]) {
    put_len(w, census.len());
    for row in census {
        put_text(w, &row.dotted);
        w.push(u8::from(row.dynamic));
        put_opt_text(w, row.base.as_ref());
        w.push(u8::from(row.interface));
        put_texts(w, &row.iface_bases);
        let mut members: Vec<String> = row.members.iter().cloned().collect();
        members.sort();
        put_texts(w, &members);
    }
}

impl Reader<'_> {
    fn multiname(&mut self) -> Option<MultiName> {
        Some(MultiName {
            namespaces: self.texts()?,
            local: self.text()?,
        })
    }

    fn multinames(&mut self) -> Option<Vec<MultiName>> {
        let count = self.len()?;
        let mut out = Vec::with_capacity(count.min(1 << 16));
        for _ in 0..count {
            out.push(self.multiname()?);
        }
        Some(out)
    }

    fn histories(&mut self) -> Option<Vec<(MultiName, String)>> {
        let count = self.len()?;
        let mut out = Vec::with_capacity(count.min(1 << 16));
        for _ in 0..count {
            out.push((self.multiname()?, self.text()?));
        }
        Some(out)
    }

    pub(crate) fn resolve_state(&mut self) -> Option<UnitResolveState> {
        let inheritance = self.multinames()?;
        let namespaces = self.multinames()?;
        let types = self.multinames()?;
        let expressions = self.multinames()?;
        let inheritance_history = self.histories()?;
        let namespace_history = self.histories()?;
        let type_history = self.histories()?;
        let expression_history = self.histories()?;
        let import_packages = self.texts()?;
        let import_definitions = self.texts()?;
        let ambiguous_count = self.len()?;
        let mut ambiguous = Vec::with_capacity(ambiguous_count.min(1 << 16));
        for _ in 0..ambiguous_count {
            ambiguous.push((self.multiname()?, self.text()?, self.text()?));
        }
        Some(UnitResolveState {
            inheritance,
            namespaces,
            types,
            expressions,
            inheritance_history,
            namespace_history,
            type_history,
            expression_history,
            import_packages,
            import_definitions,
            ambiguous,
        })
    }

    pub(crate) fn census(&mut self) -> Option<Vec<abc::emitter::ClassCensus>> {
        let count = self.len()?;
        let mut out = Vec::with_capacity(count.min(1 << 16));
        for _ in 0..count {
            out.push(abc::emitter::ClassCensus {
                dotted: self.text()?,
                dynamic: self.boolean()?,
                base: match self.u8()? {
                    0 => None,
                    1 => Some(self.text()?),
                    _ => return None,
                },
                interface: self.boolean()?,
                iface_bases: self.texts()?,
                members: self.texts()?.into_iter().collect(),
            });
        }
        Some(out)
    }
}

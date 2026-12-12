//! Class traits: `ctraits`/`itraits` assembly in reference pool order.

use super::TraitRec;
use super::classes::{BuiltMember, SplitMembers};
use super::decls::method_trait_flags;
use super::metadata::span_offset;
use super::{TRAIT_CLASS, TRAIT_CONST, TRAIT_GETTER, TRAIT_METHOD, TRAIT_SETTER, TRAIT_SLOT};
use asc_frontend::ast as A;

impl super::Emitter<'_> {
    /// Static var/const and namespace traits plus static member traits,
    /// in reference pool order.
    pub(super) fn build_ctraits(
        &mut self,
        pkg_uri: &str,
        c: &A::ClassDef,
        private_ns: u32,
        split: &SplitMembers,
        built: &[BuiltMember],
    ) -> Vec<TraitRec> {
        // Slot counter (static vars/namespaces/nested classes) starts at
        // 1; static callables (methods/getters/setters) carry the method
        // table index starting at 3 (`ClassBuilder.local_method_count`
        // counting `$cinit`/$init pastes first — the reference shows the
        // first static at disp 3 in every class).
        let mut cslot: u32 = 1;
        let mut mdisp: u32 = 3;
        let mut ctraits: Vec<TraitRec> = Vec::new();
        for (attrs, is_const, b, metas) in &split.static_vars {
            let ty = b.ty.as_ref().map_or(0, |t| self.type_to_mn(t));
            let (vindex, vkind) = b
                .init
                .as_ref()
                .and_then(|e| self.const_value(e))
                .unwrap_or((0, 0));
            let mns = self.class_ns_of(attrs, pkg_uri, &c.name, private_ns);
            let nm = self.pool.qname(mns, &b.name);
            let metadata = self.member_metadata(metas, Some(b.span.offset));
            ctraits.push(TraitRec {
                name_idx: nm,
                kind: if *is_const { TRAIT_CONST } else { TRAIT_SLOT },
                method_flags: 0,
                data1: cslot,
                data2: ty,
                vindex,
                vkind,
                metadata,
            });
            cslot += 1;
        }
        for (attrs, n, _) in &split.static_nss {
            let mns = self.class_ns_of(attrs, pkg_uri, &c.name, private_ns);
            let nm = self.pool.qname(mns, n);
            let ty = self.qname_public("Namespace");
            ctraits.push(TraitRec {
                name_idx: nm,
                kind: TRAIT_SLOT,
                method_flags: 0,
                data1: cslot,
                data2: ty,
                vindex: 0,
                vkind: 0,
                // Namespace definitions carry no trait metadata
                // (`MetaDataEvaluator` never attaches to their slots).
                metadata: None,
            });
            cslot += 1;
        }
        // Static member methods/classes (reference pools them before itrait
        // names/defaults). Instance members are skipped entirely here so
        // their names intern in the itraits phase below.
        for b in built {
            let is_static = matches!(
                b,
                BuiltMember::Method(_, true, _)
                    | BuiltMember::Class(_, true, _)
                    | BuiltMember::Interface(_, true, _)
            );
            if !is_static {
                continue;
            }
            let tr =
                self.static_member_ctrait(pkg_uri, &c.name, private_ns, &mut cslot, &mut mdisp, b);
            ctraits.push(tr);
        }
        ctraits
    }

    /// One static member's class trait: slot traits (nested classes and
    /// interfaces) take the next slot; callables (methods, getters,
    /// setters) take the next method-table index and read as final (the
    /// reference quirk for statics: no virtual dispatch).
    fn static_member_ctrait(
        &mut self,
        pkg_uri: &str,
        class: &str,
        private_ns: u32,
        cslot: &mut u32,
        mdisp: &mut u32,
        b: &BuiltMember,
    ) -> TraitRec {
        match b {
            BuiltMember::Method(f, _, mi) => {
                let fname = f.name.clone().unwrap_or_default();
                let mns = self.class_ns_of(&f.attrs, pkg_uri, class, private_ns);
                let nm = self.pool.qname(mns, &fname);
                let kind = if f.is_getter {
                    TRAIT_GETTER
                } else if f.is_setter {
                    TRAIT_SETTER
                } else {
                    TRAIT_METHOD
                };
                // Static callables take a method-table index, not a trait
                // slot (reference quirk: no virtual dispatch for statics).
                let disp = *mdisp;
                *mdisp += 1;
                let metadata = self.member_metadata(&f.metadata, span_offset(f.name_span.as_ref()));
                TraitRec {
                    name_idx: nm,
                    kind,
                    method_flags: method_trait_flags(&f.attrs) | 0x01,
                    data1: disp,
                    data2: *mi,
                    vindex: 0,
                    vkind: 0,
                    metadata,
                }
            }
            BuiltMember::Class(k, _, ci) => {
                let mns = self.class_ns_of(&k.attrs, pkg_uri, class, private_ns);
                let nm = self.pool.qname(mns, &k.name);
                let metadata = self.member_metadata(&k.metadata, span_offset(k.name_span.as_ref()));
                let slot = *cslot;
                *cslot += 1;
                TraitRec {
                    name_idx: nm,
                    kind: TRAIT_CLASS,
                    method_flags: 0,
                    data1: slot,
                    data2: *ci,
                    vindex: 0,
                    vkind: 0,
                    metadata,
                }
            }
            BuiltMember::Interface(k, _, ci) => {
                let mns = self.class_ns_of(&k.attrs, pkg_uri, class, private_ns);
                let nm = self.pool.qname(mns, &k.name);
                let metadata = self.member_metadata(&k.metadata, span_offset(k.name_span.as_ref()));
                let slot = *cslot;
                *cslot += 1;
                TraitRec {
                    name_idx: nm,
                    kind: TRAIT_CLASS,
                    method_flags: 0,
                    data1: slot,
                    data2: *ci,
                    vindex: 0,
                    vkind: 0,
                    metadata,
                }
            }
        }
    }

    /// Instance var/const and namespace traits plus instance member
    /// traits, in reference pool order.
    pub(super) fn build_itraits(
        &mut self,
        pkg_uri: &str,
        c: &A::ClassDef,
        private_ns: u32,
        split: &SplitMembers,
        built: &[BuiltMember],
    ) -> Vec<TraitRec> {
        let mut itraits: Vec<TraitRec> = Vec::new();
        for (attrs, is_const, b, metas) in &split.inst_vars {
            let ty = b.ty.as_ref().map_or(0, |t| self.type_to_mn(t));
            let (vindex, vkind) = b
                .init
                .as_ref()
                .and_then(|e| self.const_value(e))
                .unwrap_or((0, 0));
            let mns = self.class_ns_of(attrs, pkg_uri, &c.name, private_ns);
            let nm = self.pool.qname(mns, &b.name);
            let metadata = self.member_metadata(metas, Some(b.span.offset));
            itraits.push(TraitRec {
                name_idx: nm,
                kind: if *is_const { TRAIT_CONST } else { TRAIT_SLOT },
                method_flags: 0,
                data1: 0,
                data2: ty,
                vindex,
                vkind,
                metadata,
            });
        }
        for (attrs, n, _) in &split.inst_nss {
            let mns = self.class_ns_of(attrs, pkg_uri, &c.name, private_ns);
            let nm = self.pool.qname(mns, n);
            let ty = self.qname_public("Namespace");
            itraits.push(TraitRec {
                name_idx: nm,
                kind: TRAIT_SLOT,
                method_flags: 0,
                data1: 0,
                data2: ty,
                vindex: 0,
                vkind: 0,
                metadata: None,
            });
        }
        for b in built {
            if let Some(tr) = self.instance_member_itrait(pkg_uri, &c.name, private_ns, b) {
                itraits.push(tr);
            }
        }
        itraits
    }

    /// One instance member's instance trait (`None` for statics, which
    /// were already recorded in the ctraits phase).
    fn instance_member_itrait(
        &mut self,
        pkg_uri: &str,
        class: &str,
        private_ns: u32,
        b: &BuiltMember,
    ) -> Option<TraitRec> {
        match b {
            BuiltMember::Method(f, is_static, mi) => {
                let fname = f.name.clone().unwrap_or_default();
                let mns = self.class_ns_of(&f.attrs, pkg_uri, class, private_ns);
                let nm = self.pool.qname(mns, &fname);
                let kind = if f.is_getter {
                    TRAIT_GETTER
                } else if f.is_setter {
                    TRAIT_SETTER
                } else {
                    TRAIT_METHOD
                };
                // Statics were recorded in the ctraits phase (their
                // metadata interned there); only kept traits attach here.
                let metadata = if *is_static {
                    None
                } else {
                    self.member_metadata(&f.metadata, span_offset(f.name_span.as_ref()))
                };
                let tr = TraitRec {
                    name_idx: nm,
                    kind,
                    method_flags: method_trait_flags(&f.attrs),
                    data1: 0,
                    data2: *mi,
                    vindex: 0,
                    vkind: 0,
                    metadata,
                };
                // Statics were already recorded in the ctraits phase above.
                if *is_static {
                    return None;
                }
                Some(tr)
            }
            BuiltMember::Class(k, is_static, ci) => {
                let mns = self.class_ns_of(&k.attrs, pkg_uri, class, private_ns);
                let nm = self.pool.qname(mns, &k.name);
                let metadata = if *is_static {
                    None
                } else {
                    self.member_metadata(&k.metadata, span_offset(k.name_span.as_ref()))
                };
                let slot = 0;
                let tr = TraitRec {
                    name_idx: nm,
                    kind: TRAIT_CLASS,
                    method_flags: 0,
                    data1: slot,
                    data2: *ci,
                    vindex: 0,
                    vkind: 0,
                    metadata,
                };
                // Statics were already recorded in the ctraits phase above.
                if *is_static {
                    return None;
                }
                Some(tr)
            }
            BuiltMember::Interface(k, is_static, ci) => {
                let mns = self.class_ns_of(&k.attrs, pkg_uri, class, private_ns);
                let nm = self.pool.qname(mns, &k.name);
                let metadata = if *is_static {
                    None
                } else {
                    self.member_metadata(&k.metadata, span_offset(k.name_span.as_ref()))
                };
                let slot = 0;
                let tr = TraitRec {
                    name_idx: nm,
                    kind: TRAIT_CLASS,
                    method_flags: 0,
                    data1: slot,
                    data2: *ci,
                    vindex: 0,
                    vkind: 0,
                    metadata,
                };
                // Statics were already recorded in the ctraits phase above.
                if *is_static {
                    return None;
                }
                Some(tr)
            }
        }
    }
}

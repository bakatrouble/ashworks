//! Structured expression values: XML/object literals, vectors,
//! nested functions and identifier loads.

use super::super::Result;
use super::super::frame::Frame;
use ash_abc_core::constant_pool::Multiname;
use ash_abc_core::op::{
    OP_ADD, OP_APPLYTYPE, OP_CONSTRUCT, OP_DUP, OP_ESC_XELEM, OP_FINDPROPSTRICT, OP_GETGLOBALSCOPE,
    OP_GETPROPERTY, OP_GETSLOT, OP_NEWFUNCTION, OP_PUSHSTRING, OP_SETPROPERTY,
};
use ash_asc_parser::ast as A;
use ash_ast::xml::{XmlAttrValue, XmlElement, XmlName, XmlNode};

impl super::super::Emitter<'_> {
    /// Enclosing-class object load (`Main` as a value, or as a member
    /// receiver): the reference loads it through its script slot
    /// (`getglobalscope; getslot`). Shadowed names (locals, activation
    /// slots, captured vars) keep the ordinary load paths.
    /// Placeholder (forward-referenced) classes publish in script
    /// slot 0 under their package QName instead of a numbered slot
    /// (see the script-init dance in `scripts`): load that QName
    /// lexically. Without this fallback the bare-load path finds the
    /// constructor as an own member named like the class and loads
    /// `this.<Class>`, which is `undefined` at runtime.
    pub(super) fn gen_own_class_object(&mut self, fr: &mut Frame, name: &str) -> bool {
        let Some(cur) = &self.cur_class else {
            return false;
        };
        if cur.short != name
            || fr.locals.contains_key(name)
            || fr.act_slot_map.contains_key(name)
            || self.captured_var(name).is_some()
        {
            return false;
        }
        if let Some(&slot) = self.script_slots.get(name) {
            fr.op0(OP_GETGLOBALSCOPE, 1);
            fr.op1(OP_GETSLOT, slot, 0);
            return true;
        }
        if !self
            .placeholders
            .contains(&super::super::namespaces::qualify_pkg(
                &cur.pkg_uri,
                &cur.short,
            ))
        {
            return false;
        }
        let pns = self.pool.package_ns(&cur.pkg_uri.clone());
        let mn = self.pool.qname(pns, name);
        Self::emit_getlex(fr, mn);
        true
    }

    /// XML literal: class lookup, part pushes, `+` folds and construction.
    /// The tree flattens back to the scanner's old part sequence
    /// (decoded markup text runs, verbatim CDATA/comment/PI runs,
    /// `{…}` holes with element-context escaping) so the emitted
    /// constants are unchanged.
    pub(super) fn gen_xml_value(
        &mut self,
        fr: &mut Frame,
        root: &ash_ast::xml::XmlDoc<Box<A::Expr>>,
        is_list: bool,
    ) -> Result<()> {
        let cls = if is_list { "XMLList" } else { "XML" };
        let qn = self.qname_public(cls);
        // The reference resolves the class as a property and `construct`s
        // it (not `constructprop`): `findpropstrict; getproperty; …; construct`.
        fr.op1(OP_FINDPROPSTRICT, qn, 1);
        fr.op1(OP_GETPROPERTY, qn, 0);
        let mut flat = XmlFlat::default();
        flat.node(&root.root);
        flat.flush();
        let mut n = 0u32;
        for part in &mut flat.parts {
            match part {
                XmlSeg::Text(t) => {
                    let i = self.pool.string(t);
                    fr.op1(OP_PUSHSTRING, i, 1);
                }
                XmlSeg::Expr(x) => {
                    self.gen_value(fr, x)?;
                    // Element context escaping (attribute embeddings
                    // share the flat part list; see module docs).
                    fr.op0(OP_ESC_XELEM, 0);
                }
            }
            n += 1;
        }
        if n == 0 {
            let i = self.pool.string("");
            fr.op1(OP_PUSHSTRING, i, 1);
            n = 1;
        }
        for _ in 1..n {
            fr.op0(OP_ADD, -1);
        }
        fr.op1(OP_CONSTRUCT, 1, -1);
        Ok(())
    }

    /// `new <T>[a, …]` (reference shape, probe-verified): the class
    /// lookup is `findpropstrict` over the single-namespace
    /// `__AS3__.vec` multiname, then `getproperty` with the scope-set
    /// multiname (the two operands differ, so no `getlex` fusion);
    /// `applytype`, `construct` with the element *count*, then per
    /// element `dup; <index>; <value>; setproperty MultinameL`.
    pub(super) fn gen_vector_value(
        &mut self,
        fr: &mut Frame,
        ty: &A::TypeRef,
        items: &[A::Expr],
    ) -> Result<()> {
        let vec_ns = self.pool.package_ns("__AS3__.vec");
        let find_set = self.pool.ns_set(&[vec_ns]);
        let vec_name = self.pool.string("Vector");
        let find_mn = self.pool.multiname(Multiname::Multiname {
            ns_set: find_set,
            name: vec_name,
        });
        fr.op1(OP_FINDPROPSTRICT, find_mn, 1);
        let vec = self.vector_callee_mn();
        fr.op1(OP_GETPROPERTY, vec, 0);
        let mn = self.type_to_mn(ty);
        self.gen_multiname_value(fr, mn)?;
        fr.op1(OP_APPLYTYPE, 1, -1);
        self.gen_int_value(fr, i32::try_from(items.len()).unwrap_or(i32::MAX));
        fr.op1(OP_CONSTRUCT, 1, -1);
        if !items.is_empty() {
            let pkg_ns = self.pool.package_ns("");
            let elem_set = self.pool.ns_set(&[pkg_ns]);
            let elem_mn = self
                .pool
                .multiname(Multiname::MultinameL { ns_set: elem_set });
            for (i, it) in items.iter().enumerate() {
                fr.op0(OP_DUP, 1);
                self.gen_int_value(fr, i32::try_from(i).unwrap_or(i32::MAX));
                self.gen_value(fr, it)?;
                fr.op1(OP_SETPROPERTY, elem_mn, -3);
            }
        }
        Ok(())
    }

    /// Closure value: reuse the pre-built method or build inline.
    /// Named function expressions take their pending entry by the same
    /// nested key as declarations (building inline instead would leave
    /// the pre-built method orphaned in the table). A named function
    /// expression binds its name in a fresh `with` object around the
    /// closure creation (reference shape): `newobject; pushwith;
    /// newfunction; dup; getscopeobject <act+1>; swap; setproperty
    /// <name>; popscope`, leaving the closure on the stack.
    pub(super) fn gen_function_value(&mut self, fr: &mut Frame, f: &A::FunctionDef) -> Result<()> {
        // Definition-site depth: the frame's declared init depth plus
        // one per enclosing `with`/`catch` body (the reference scope
        // chain at the definition; prologue pushes are not counted —
        // they are already inside `init_scope`).
        let scope = fr.init_scope + fr.with_depth + fr.catch_depth;
        let region = self.region_path();
        let key = super::super::functions::nested_key(&region, f);
        let named = f.name.is_some();
        let emit_scope = if named { scope + 1 } else { scope };
        let mi = if let Some(mi) = fr.take_pending(key.as_ref()) {
            mi
        } else {
            // Lazy build inside a body: nested by definition (see
            // `gen_function_decl`); named expressions keep their
            // `this` push via the `is_expr` flag regardless.
            self.fn_depth += 1;
            let r = self.emit_function(f, key.as_deref(), emit_scope, true);
            self.fn_depth -= 1;
            r?
        };
        if let Some(name) = &f.name {
            fr.op1(ash_abc_core::op::OP_NEWOBJECT, 0, 1);
            fr.op0(ash_abc_core::op::OP_PUSHWITH, -1);
            fr.push_scope_extra(1);
            fr.op1(OP_NEWFUNCTION, mi, 1);
            fr.op0(OP_DUP, 1);
            fr.op1(ash_abc_core::op::OP_GETSCOPEOBJECT, fr.act_depth + 1, 1);
            fr.op0(ash_abc_core::op::OP_SWAP, 0);
            let mn = self.qname_public(name);
            fr.op1(OP_SETPROPERTY, mn, -2);
            fr.op0(ash_abc_core::op::OP_POPSCOPE, 0);
            fr.pop_scope_extra(1);
            return Ok(());
        }
        fr.op1(OP_NEWFUNCTION, mi, 1);
        // Evaluating the nested function re-dirties the debug file
        // (the reference resets its origin after nested evaluation).
        fr.dbg.file_dirty = true;
        Ok(())
    }

    /// Identifier value: `undefined`, `arguments`, locals, else bare load.
    pub(super) fn gen_ident_value(&mut self, fr: &mut Frame, name: &str) {
        if name == "undefined"
            && !fr.locals.contains_key(name)
            && !fr.act_slot_map.contains_key(name)
        {
            // Bare `undefined` resolves through the scope chain like any
            // other global name (reference: findpropstrict + getproperty,
            // fused to getlex by the peephole), unless user-shadowed.
            let mn = self.qname_public(name);
            Self::emit_getlex(fr, mn);
        } else if (fr.filter_depth > 0 || fr.with_depth > 0)
            && let Some(mn) = self.scope_set_mn(name, false)
        {
            // Filter predicate / `with` body: bare names resolve
            // dynamically through the scope chain (optimizer-fused
            // lexical load), ahead of any static slot/local.
            Self::emit_getlex(fr, mn);
        } else if name == "arguments" && fr.act_slot_map.contains_key(name) {
            // Reserved pseudo-param slot (activation frames with a
            // direct `arguments` use).
            Self::act_load(fr, fr.act_slot_map[name]);
        } else if name == "arguments" && fr.locals.contains_key(name) {
            // Reserved arguments register (register frames).
            fr.getlocal(fr.locals[name]);
        } else if name == "arguments" {
            fr.needs_activation = true;
            let qn = self.qname_public(name);
            Self::emit_getlex(fr, qn);
        } else if fr.is_catch_param(name) {
            // Catch variable: exception object slot 1, one scope deeper
            // than the activation object (`getscopeobject act+1;
            // getslot 1`).
            fr.op1(ash_abc_core::op::OP_GETSCOPEOBJECT, fr.act_depth + 1, 1);
            fr.op1(OP_GETSLOT, 1, 0);
        } else if let Some(&slot) = fr.act_slot_map.get(name) {
            Self::act_load(fr, slot);
        } else if let Some(&r) = fr.locals.get(name) {
            fr.getlocal(r);
        } else if self.gen_own_class_object(fr, name) {
            // Enclosing class name as a value: the reference loads
            // the class object through its script slot
            // (`getglobalscope; getslot`), never a name lookup.
        } else {
            self.gen_bare_load(fr, name);
        }
    }
}

/// One flattened XML-literal segment in the scanner's old part
/// order: decoded markup text or an embedded expression.
enum XmlSeg<'a> {
    Text(String),
    Expr(&'a A::Expr),
}

/// Rebuilds the pre-tree part sequence from an XML tree: markup
/// accumulates into one text run flushed at holes and verbatim
/// (CDATA/comment/PI/declaration) nodes, exactly where the old
/// segment scanner flushed its buffer. Computed names and empty
/// closes contribute no markup text (the scanner dropped them);
/// a quoted attribute hole keeps the scanner's synthetic quotes.
#[derive(Default)]
struct XmlFlat<'a> {
    text: String,
    parts: Vec<XmlSeg<'a>>,
}

impl<'a> XmlFlat<'a> {
    fn flush(&mut self) {
        if !self.text.is_empty() {
            self.parts
                .push(XmlSeg::Text(std::mem::take(&mut self.text)));
        }
    }

    fn raw(&mut self, text: String) {
        self.flush();
        self.parts.push(XmlSeg::Text(text));
    }

    fn hole(&mut self, expr: &'a A::Expr) {
        self.flush();
        self.parts.push(XmlSeg::Expr(expr));
    }

    fn name(&mut self, name: &'a XmlName<Box<A::Expr>>, open: bool) {
        match name {
            XmlName::Named(qname) => {
                if open {
                    self.text.push('<');
                }
                self.text.push_str(&qname.written());
            }
            XmlName::Computed(expr) => self.hole(expr),
            XmlName::Empty => {
                if open {
                    self.text.push('<');
                }
            }
        }
    }

    fn element(&mut self, element: &'a XmlElement<Box<A::Expr>>) {
        self.name(&element.name, true);
        for attr in &element.attrs {
            match &attr.name {
                XmlName::Computed(expr) => self.hole(expr),
                XmlName::Empty => {}
                XmlName::Named(qname) => {
                    self.text.push(' ');
                    self.text.push_str(&qname.written());
                    match &attr.value {
                        None => {}
                        Some(XmlAttrValue::Quoted { decoded, quote }) => {
                            self.text.push('=');
                            self.text.push(*quote);
                            self.text.push_str(decoded);
                            self.text.push(*quote);
                        }
                        Some(XmlAttrValue::Hole(expr)) => {
                            self.text.push_str("=\"");
                            self.hole(expr);
                            self.text.push('"');
                        }
                    }
                }
            }
        }
        if element.self_closing {
            self.text.push_str("/>");
            return;
        }
        self.text.push('>');
        for child in &element.children {
            self.node(child);
        }
        match &element.close_name {
            Some(XmlName::Named(qname)) => {
                self.text.push_str("</");
                self.text.push_str(&qname.written());
                self.text.push('>');
            }
            Some(XmlName::Computed(expr)) => {
                self.hole(expr);
                self.text.push('>');
            }
            Some(XmlName::Empty) | None => {}
        }
    }

    fn node(&mut self, node: &'a XmlNode<Box<A::Expr>>) {
        match node {
            XmlNode::Element(element) => self.element(element),
            XmlNode::Fragment(fragment) => {
                for child in &fragment.children {
                    self.node(child);
                }
                match &fragment.close_name {
                    Some(XmlName::Named(qname)) => {
                        self.text.push_str("</");
                        self.text.push_str(&qname.written());
                        self.text.push('>');
                    }
                    Some(XmlName::Computed(expr)) => {
                        self.hole(expr);
                        self.text.push('>');
                    }
                    Some(XmlName::Empty) | None => {}
                }
            }
            XmlNode::Text { decoded, .. } => self.text.push_str(decoded),
            XmlNode::CData { text, .. } => self.raw(format!("<![CDATA[{text}]]>")),
            XmlNode::Comment { text, .. } => self.raw(format!("<!--{text}-->")),
            XmlNode::Pi { text, .. } => self.raw(format!("<?{text}?>")),
            XmlNode::Decl { text, .. } => self.raw(format!("<!{text}>")),
            XmlNode::Raw { text, .. } => self.raw(text.clone()),
            XmlNode::Hole(expr) => self.hole(expr),
        }
    }
}

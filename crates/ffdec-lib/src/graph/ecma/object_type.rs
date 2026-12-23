// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.ecma.ObjectType`.
//!
//! The Java anonymous-subclass `toString()` overrides
//! (`ThisAVM2Item` basic-object `"[object <class>]"`,
//! `GlobalAVM2Item` `"global"`) are modeled with an
//! explicit display string fixed at construction.
//! `EMPTY_OBJECT` is a shared per-thread singleton,
//! preserving Java `==` identity for execute checks.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::graph::ecma::ecma_script::java_parse_double;
use crate::graph::eval_value::EcmaValue;
use crate::graph::model::callable::Callable;

/// ECMA object value (Java `ObjectType`).
///
/// `cached_number` is a memo for
/// `value_of_number` (display parse per call
/// dominated execute walks); excluded from
/// equality (manual `PartialEq` below compares
/// attributes + display, as the derived impl did)
/// and invalidated by `set_attribute`.
#[derive(Debug, Clone)]
pub struct ObjectType {
    attributes: HashMap<String, EcmaValue>,
    display: String,
    cached_number: std::cell::Cell<Option<f64>>,
}

impl PartialEq for ObjectType {
    fn eq(&self, other: &Self) -> bool {
        self.attributes == other.attributes && self.display == other.display
    }
}

impl ObjectType {
    /// Constructs an object with attributes (Java
    /// `ObjectType(Map)`; plain `toString` is
    /// `"[object Object]"`).
    #[must_use]
    pub fn new(attributes: HashMap<String, EcmaValue>) -> Self {
        Self {
            attributes,
            display: "[object Object]".to_string(),
            cached_number: std::cell::Cell::new(None),
        }
    }

    /// Constructs an object with a custom `toString`
    /// (Java anonymous subclass override).
    #[must_use]
    pub fn with_display(attributes: HashMap<String, EcmaValue>, display: String) -> Self {
        Self {
            attributes,
            display,
            cached_number: std::cell::Cell::new(None),
        }
    }

    /// The empty object singleton (Java
    /// `EMPTY_OBJECT`; identity preserved per thread —
    /// `Rc` values cannot live in a static, so this
    /// mirrors the port's thread-local cache precedent).
    #[must_use]
    pub fn empty_object() -> Rc<Self> {
        thread_local! {
            static EMPTY_OBJECT: RefCell<Option<Rc<ObjectType>>> = const { RefCell::new(None) };
        }
        EMPTY_OBJECT.with(|cell| {
            let mut slot = cell.borrow_mut();
            slot.get_or_insert_with(|| Rc::new(Self::new(HashMap::new())))
                .clone()
        })
    }

    /// Cached empty-attributes object for a display
    /// string (`getResult` on this/global
    /// items allocated a fresh `HashMap` + `format!`
    /// string per call — 57% of idx372 flag-on time
    /// in `ObjectType::with_display` via
    /// `ThisAvm2Item::get_result`). Java allocates
    /// per call too, but its empty `HashMap` is lazy
    /// and its concat is cheaper; the port caches
    /// per display string in a thread-local exactly
    /// like `empty_object` above. Structural
    /// equality is unchanged; no port path mutates
    /// `get_result` objects (`set_attribute` has no
    /// callers outside this type).
    #[must_use]
    pub fn cached_empty_display(display: &str) -> Rc<Self> {
        thread_local! {
            static DISPLAY_CACHE: RefCell<HashMap<String, Rc<ObjectType>>> =
                RefCell::new(HashMap::new());
        }
        DISPLAY_CACHE.with(|cache| {
            let mut slot = cache.borrow_mut();
            slot.entry(display.to_string())
                .or_insert_with(|| Rc::new(Self::with_display(HashMap::new(), display.to_string())))
                .clone()
        })
    }

    /// Cached `this` basic object for a class last
    /// name (keyed by the short class name
    /// so the hit path allocates nothing — no
    /// `format!` for the display string).
    #[must_use]
    pub fn cached_this_object(last: &str) -> Rc<Self> {
        // Linear-scan vec: distinct class
        // names per SWF are few; a HashMap hit path
        // paid SipHash13 of the name per call
        // (measured ~15% of idx372 flag-on time).
        thread_local! {
            static THIS_CACHE: RefCell<Vec<(String, Rc<ObjectType>)>> =
                const { RefCell::new(Vec::new()) };
        }
        THIS_CACHE.with(|cache| {
            let mut slot = cache.borrow_mut();
            if let Some((_, hit)) = slot.iter().find(|(key, _)| key == last) {
                return hit.clone();
            }
            let mut display = String::from("[object ");
            display.push_str(last);
            display.push(']');
            let rc = Rc::new(Self::with_display(HashMap::new(), display));
            slot.push((last.to_string(), rc.clone()));
            rc
        })
    }

    /// Sets an attribute (Java `setAttribute`).
    pub fn set_attribute(&mut self, name: String, value: EcmaValue) {
        self.attributes.insert(name, value);
        self.cached_number.set(None);
    }

    /// Attribute names (Java `getAttributeNames`).
    pub fn get_attribute_names(&self) -> impl Iterator<Item = &String> {
        self.attributes.keys()
    }

    /// Gets an attribute; absent yields `Undefined`
    /// (Java `getAttribute`).
    #[must_use]
    pub fn get_attribute(&self, name: &str) -> EcmaValue {
        self.attributes
            .get(name)
            .cloned()
            .unwrap_or(EcmaValue::Undefined)
    }

    /// Java `toString()` result for this object.
    #[must_use]
    pub fn display_string(&self) -> &str {
        &self.display
    }

    /// Java `getTypeName` (`"Object"`).
    #[must_use]
    pub fn type_name(&self) -> &'static str {
        "Object"
    }

    /// Java `valueOf`: `EcmaScript.toNumber(toString())`.
    /// parse the display in place instead
    /// of cloning it into a temporary `EcmaValue::Str`
    /// (empty display maps to 0.0 via the string arm),
    /// memoized in `cached_number` (invalidated by
    /// `set_attribute`).
    #[must_use]
    pub fn value_of_number(&self) -> f64 {
        if let Some(cached) = self.cached_number.get() {
            return cached;
        }
        let value = if self.display.is_empty() {
            0.0
        } else {
            java_parse_double(&self.display)
        };
        self.cached_number.set(Some(value));
        value
    }
}

impl Callable for ObjectType {
    fn call_named(&self, method_name: &str, _args: &[EcmaValue]) -> Option<EcmaValue> {
        // Java call(String, List): toString/valueOf only,
        // everything else Undefined (marked `//?` upstream).
        match method_name {
            "toString" => Some(EcmaValue::Str(self.display.clone())),
            "valueOf" => Some(EcmaValue::Number(self.value_of_number())),
            _ => Some(EcmaValue::Undefined),
        }
    }

    fn call(&self, _args: &[EcmaValue]) -> Option<EcmaValue> {
        Some(EcmaValue::Undefined)
    }
}

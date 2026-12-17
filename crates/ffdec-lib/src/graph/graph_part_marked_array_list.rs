// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.GraphPartMarkedArrayList`:
//! a list where each element remembers the graph parts current
//! when it was added.
//!
//! Java stores the *same* `List<GraphPart>` object (`currentParts`)
//! for several elements until `clearCurrentParts()` swaps in a new
//! list; `startPart` therefore affects earlier elements sharing
//! the list. Rust preserves that aliasing with
//! `Rc<RefCell<Vec<GraphPartRef>>>` per entry ([`PartsList`]).

use std::cell::RefCell;
use std::rc::Rc;

use crate::graph::graph_part::{GraphPartRef, part_eq};

/// Shared parts list for one or more elements (Java `currentParts`
/// list object).
pub type PartsList = Rc<RefCell<Vec<GraphPartRef>>>;

fn new_parts_list() -> PartsList {
    Rc::new(RefCell::new(Vec::new()))
}

/// List storing parts for each element (Java
/// `GraphPartMarkedArrayList<E>`).
#[derive(Debug)]
pub struct GraphPartMarkedArrayList<E> {
    items: Vec<E>,
    list_parts: Vec<PartsList>,
    current_parts: PartsList,
}

impl<E> GraphPartMarkedArrayList<E> {
    /// Constructs an empty list (Java no-arg constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            list_parts: Vec::new(),
            current_parts: new_parts_list(),
        }
    }

    /// Elements (Java `ArrayList` view).
    #[must_use]
    pub fn items(&self) -> &[E] {
        &self.items
    }

    /// Mutable elements (Java `ArrayList` view; part
    /// marks are not maintained through this accessor —
    /// same limitation as the restore path).
    pub fn items_mut(&mut self) -> &mut Vec<E> {
        &mut self.items
    }

    /// Number of elements.
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether the list is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Starts a new part: added to the current parts list
    /// (Java `startPart`).
    pub fn start_part(&self, part: GraphPartRef) {
        self.current_parts.borrow_mut().push(part);
    }

    /// Includes the source's current parts (Java `startParts`):
    /// their elements are copied into this list's current parts.
    pub fn start_parts(&self, source: &[GraphPartRef]) {
        self.current_parts
            .borrow_mut()
            .extend(source.iter().cloned());
    }

    /// Current parts list object (Java `currentParts`).
    #[must_use]
    pub fn current_parts(&self) -> &PartsList {
        &self.current_parts
    }

    /// Clears current parts by swapping in a new list (Java
    /// `clearCurrentParts`); earlier entries keep the old list.
    pub fn clear_current_parts(&mut self) {
        self.current_parts = new_parts_list();
    }

    /// Adds an element with the current parts (Java `add(E)`).
    pub fn add(&mut self, element: E) {
        self.list_parts.push(self.current_parts.clone());
        self.items.push(element);
    }

    /// Inserts an element at `index` with the current parts
    /// (Java `add(int, E)`).
    pub fn add_at(&mut self, index: usize, element: E) {
        self.list_parts.insert(index, self.current_parts.clone());
        self.items.insert(index, element);
    }

    /// Parts at `index` (Java `getPartsAt`).
    #[must_use]
    pub fn get_parts_at(&self, index: usize) -> &PartsList {
        &self.list_parts[index]
    }

    /// Index of the first element whose parts contain `part`
    /// (Java `indexOfPart`), or -1.
    pub fn index_of_part(&self, part: &GraphPartRef) -> i32 {
        for (i, list) in self.list_parts.iter().enumerate() {
            if list.borrow().iter().any(|p| part_eq(p, part)) {
                return i32::try_from(i).unwrap_or(i32::MAX);
            }
        }
        -1
    }

    /// Removes the element at `index` (Java `remove(int)`).
    pub fn remove_at(&mut self, index: usize) -> E {
        self.list_parts.remove(index);
        self.items.remove(index)
    }

    /// Takes all items out (leaves the list empty; used when
    /// moving a checked-out command list into an item field).
    pub fn take_all(&mut self) -> Vec<E> {
        self.list_parts.clear();
        std::mem::take(&mut self.items)
    }

    /// Clears items and their parts (Java `clear()`); the current
    /// parts list object is kept (Java only clears `listParts`).
    pub fn clear(&mut self) {
        self.list_parts.clear();
        self.items.clear();
    }

    /// Sub-list `[from, to)` sharing part-list objects with the
    /// source (Java `subList`).
    #[must_use]
    pub fn sub_list(&self, from: usize, to: usize) -> GraphPartMarkedArrayList<E>
    where
        E: Clone,
    {
        Self {
            items: self.items[from..to].to_vec(),
            list_parts: self.list_parts[from..to].to_vec(),
            current_parts: self.current_parts.clone(),
        }
    }
}

impl<E: Clone> GraphPartMarkedArrayList<E> {
    /// Constructs from another marked list (Java
    /// `GraphPartMarkedArrayList(Collection)` copy path and
    /// `clone()`): per-element parts lists and the current parts
    /// list are shared with the source.
    #[must_use]
    pub fn from_marked(source: &GraphPartMarkedArrayList<E>) -> Self {
        Self {
            items: source.items.clone(),
            list_parts: source.list_parts.clone(),
            current_parts: source.current_parts.clone(),
        }
    }

    /// Constructs from plain elements, each sharing the (empty)
    /// current parts list (Java `GraphPartMarkedArrayList(Collection)`
    /// non-marked path).
    #[must_use]
    pub fn from_plain(items: Vec<E>) -> Self {
        let current_parts = new_parts_list();
        let list_parts = items.iter().map(|_| current_parts.clone()).collect();
        Self {
            items,
            list_parts,
            current_parts,
        }
    }

    /// Shallow copy sharing parts lists (Java `clone()`).
    #[must_use]
    pub fn clone_marked(&self) -> Self {
        Self::from_marked(self)
    }

    /// Appends all elements of a marked list, keeping their parts
    /// lists (Java `addAll` marked path).
    pub fn add_all_marked(&mut self, other: &GraphPartMarkedArrayList<E>) {
        self.list_parts.extend(other.list_parts.iter().cloned());
        self.items.extend(other.items.iter().cloned());
    }

    /// Appends plain elements with the current parts (Java
    /// `addAll` plain path).
    pub fn add_all_plain(&mut self, elements: &[E]) {
        for _ in elements {
            self.list_parts.push(self.current_parts.clone());
        }
        self.items.extend(elements.iter().cloned());
    }

    /// Inserts marked elements at `index` (Java
    /// `addAll(int, Collection)` marked path).
    pub fn add_all_marked_at(&mut self, index: usize, other: &GraphPartMarkedArrayList<E>) {
        for (i, parts) in other.list_parts.iter().enumerate() {
            self.list_parts.insert(index + i, parts.clone());
        }
        let drained: Vec<E> = other.items.clone();
        for (i, item) in drained.into_iter().enumerate() {
            self.items.insert(index + i, item);
        }
    }

    /// Inserts plain elements at `index` (Java `addAll(int, ...)`
    /// plain path).
    pub fn add_all_plain_at(&mut self, index: usize, elements: &[E]) {
        for i in 0..elements.len() {
            self.list_parts
                .insert(index + i, self.current_parts.clone());
        }
        for (i, item) in elements.iter().cloned().enumerate() {
            self.items.insert(index + i, item);
        }
    }
}

impl<E: PartialEq> GraphPartMarkedArrayList<E> {
    /// Index of the first element equal to `value`, or `None`
    /// (Java `indexOf(Object)`).
    pub fn index_of(&self, value: &E) -> Option<usize> {
        self.items.iter().position(|item| item == value)
    }

    /// Whether the list contains `value` (Java `contains`).
    pub fn contains(&self, value: &E) -> bool {
        self.index_of(value).is_some()
    }

    /// Removes the first occurrence of `value` (Java
    /// `remove(Object)`); returns whether anything was removed.
    pub fn remove_value(&mut self, value: &E) -> bool {
        match self.index_of(value) {
            Some(index) => {
                self.remove_at(index);
                true
            }
            None => false,
        }
    }

    /// Removes all listed values (Java `removeAll`, which loops
    /// removing each present value's first occurrence).
    pub fn remove_all_values(&mut self, values: &[E]) -> bool {
        let mut changed = false;
        for value in values {
            changed |= self.remove_value(value);
        }
        changed
    }
}

impl<E> Default for GraphPartMarkedArrayList<E> {
    fn default() -> Self {
        Self::new()
    }
}

impl<E: PartialEq> PartialEq for GraphPartMarkedArrayList<E> {
    /// Java `ArrayList.equals`: elementwise equality (parts lists
    /// are not compared).
    fn eq(&self, other: &Self) -> bool {
        self.items == other.items
    }
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `com.jpexs.decompiler.flash.action.Action`:
//! the abstract AS1/2 action base. Java inheritance maps to
//! the established port pattern: concrete actions embed
//! [`ActionBase`] as their first field and implement the
//! [`Action`] trait; the [`GraphSourceItem`] implementation
//! is a blanket delegation to the base state plus the
//! trait's Java-override hooks (Java `Action` defaults:
//! stack pop/push counts 0 at `Action.java:881/893`,
//! `isJump`/`isBranch`/`isExit` false, empty branches).
//!
//! Documented deviations:
//! - `translate` is a no-op by default until the per-batch
//!   AS1/2 translate slices land (Java dispatches to the
//!   long overload per subclass; the model items they emit
//!   are a later slice). `ActionDeobfuscatePop` overrides
//!   it already (its Java override uses the short form).
//! - `execute` (the `LocalDataArea` interpreter), ASM
//!   source export, byte serialization
//!   (`getBytes`/`getContentBytes`), `actionsPartToTree`
//!   and the FlasmLexer constructors are deferred to later
//!   slices; `content_bytes_length` mirrors Java
//!   `getContentBytesLength` so `getBytesLength` and
//!   `getTotalActionLength` already match the wire.
//! - Charset is always the port's UTF-8 stand-in
//!   ([`UTF8_CHARSET`], Java `Utf8Helper.charsetName`):
//!   the ported `SwfInputStream` is UTF-8-only (see its
//!   module doc), so `sis.getCharset()` reads as this.
//! - Java `getFile()` returns `null`; the port's
//!   `GraphSourceItem` returns `String`, so it is empty.

use std::any::Any;
use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::translate_stack::TranslateStack;

/// Charset name stand-in (Java `Utf8Helper.charsetName`).
pub const UTF8_CHARSET: &str = "UTF-8";

/// Maximum argument count for which missing operands may
/// be expanded (Java `MAX_UNKNOWN_ARGUMENTS`).
pub const MAX_UNKNOWN_ARGUMENTS: i32 = 65536;

/// ActionScript property names (Java `propertyNames`).
pub const PROPERTY_NAMES: [&str; 22] = [
    "_X",
    "_Y",
    "_xscale",
    "_yscale",
    "_currentframe",
    "_totalframes",
    "_alpha",
    "_visible",
    "_width",
    "_height",
    "_rotation",
    "_target",
    "_framesloaded",
    "_name",
    "_droptarget",
    "_url",
    "_highquality",
    "_focusrect",
    "_soundbuftime",
    "_quality",
    "_xmouse",
    "_ymouse",
];

/// Lower-cased property names (Java
/// `propertyNamesListLowerCase`, computed by a Java static
/// initializer; recomputed per call here).
#[must_use]
pub fn property_names_lowercase() -> Vec<String> {
    PROPERTY_NAMES
        .iter()
        .map(|name| name.to_lowercase())
        .collect()
}

/// Shared action state (Java `Action` fields).
#[derive(Debug, Clone)]
pub struct ActionBase {
    /// Action type identifier (Java `actionCode`).
    pub action_code: i32,
    /// Length of action data (Java `actionLength`).
    pub action_length: i32,
    /// Charset (Java `charset`).
    pub charset: String,
    /// Address of this action (Java `address`).
    pub address: i64,
    /// File offset (Java `fileOffset`, default -1).
    pub file_offset: i64,
    ignored: Cell<bool>,
    virtual_address: Cell<i64>,
}

impl ActionBase {
    /// Constructs the base state (Java `(actionCode,
    /// actionLength, charset)` constructor).
    #[must_use]
    pub fn new(action_code: i32, action_length: i32, charset: &str) -> Self {
        Self {
            action_code,
            action_length,
            charset: charset.to_string(),
            address: 0,
            file_offset: -1,
            ignored: Cell::new(false),
            virtual_address: Cell::new(-1),
        }
    }

    /// Total length including header (Java
    /// `getTotalActionLength`).
    #[must_use]
    pub const fn get_total_action_length(&self) -> i32 {
        self.action_length + 1 + (if self.action_code >= 0x80 { 2 } else { 0 })
    }

    /// Byte length for a content length (Java
    /// `getBytesLength`: content + 1 or 3 header bytes).
    #[must_use]
    pub const fn bytes_length_for(&self, content_length: i32) -> i32 {
        content_length + (if self.action_code >= 0x80 { 3 } else { 1 })
    }

    /// Updates `actionLength` from the content length
    /// (Java `updateLength`).
    pub fn update_length(&mut self, content_length: i32) {
        let length = self.bytes_length_for(content_length);
        self.action_length = length - 1 - (if self.action_code >= 0x80 { 2 } else { 0 });
    }

    /// Whether ignored (Java `isIgnored`).
    #[must_use]
    pub fn is_ignored(&self) -> bool {
        self.ignored.get()
    }

    /// Sets ignored (Java `setIgnored`; the `pos`
    /// sub-position is not modeled, as in Java's base).
    pub fn set_ignored(&self, ignored: bool) {
        self.ignored.set(ignored);
    }

    /// Virtual address (Java `getVirtualAddress`).
    #[must_use]
    pub fn get_virtual_address(&self) -> i64 {
        self.virtual_address.get()
    }

    /// Sets virtual address (Java `setVirtualAddress`).
    pub fn set_virtual_address(&self, virtual_address: i64) {
        self.virtual_address.set(virtual_address);
    }
}

/// AS1/2 action interface (Java `Action`, extending
/// `GraphSourceItem`). The blanket `GraphSourceItem` impl
/// below delegates to the base state and these hooks,
/// which mirror the Java override points on `Action`
/// subclasses.
pub trait Action: GraphSourceItem {
    /// Shared action state.
    fn action_base(&self) -> &ActionBase;

    /// Mutable shared action state.
    fn action_base_mut(&mut self) -> &mut ActionBase;

    /// Deep clone as a trait object (Java shares the
    /// object reference; the port clones, see the crate's
    /// clone-identity notes).
    fn clone_box(&self) -> Box<dyn Action>;

    /// Deep clone as a shared source item (Java returns
    /// the shared action object from `GraphSource.get`;
    /// the port clones, as with `clone_box`).
    fn clone_rc(&self) -> Rc<dyn GraphSourceItem> {
        let boxed: Box<dyn GraphSourceItem> = self.clone_box();
        Rc::from(boxed)
    }

    /// Any view for downcasts (Java `instanceof`).
    fn as_any(&self) -> &dyn Any;

    /// Mutable any view for downcasts.
    fn as_any_mut(&mut self) -> &mut dyn Any;

    /// Content byte length (Java `getContentBytesLength`,
    /// default 0).
    fn content_bytes_length(&self) -> i32 {
        0
    }

    /// Stack items popped (Java `getStackPopCount`,
    /// default 0).
    fn action_stack_pop_count(
        &self,
        _local_data: &dyn BaseLocalData,
        _stack: &TranslateStack,
    ) -> i32 {
        0
    }

    /// Stack items pushed (Java `getStackPushCount`,
    /// default 0).
    fn action_stack_push_count(
        &self,
        _local_data: &dyn BaseLocalData,
        _stack: &TranslateStack,
    ) -> i32 {
        0
    }

    /// Whether a jump (Java `isJump`, default false).
    fn action_is_jump(&self) -> bool {
        false
    }

    /// Whether a branch (Java `isBranch`, default false).
    fn action_is_branch(&self) -> bool {
        false
    }

    /// Whether an exit (Java `isExit`, default false).
    fn action_is_exit(&self) -> bool {
        false
    }

    /// Whether a deobfuscate-pop (Java
    /// `isDeobfuscatePop`, default false).
    fn action_is_deobfuscate_pop(&self) -> bool {
        false
    }

    /// Branch targets (Java `getBranches`, default empty;
    /// overridden by jump/if actions).
    fn action_get_branches(&self, _code: &dyn GraphSource) -> Vec<i32> {
        Vec::new()
    }

    /// Container window (Java `GraphSourceItemContainer`
    /// header size + part sizes; default none).
    fn action_container_window(&self) -> Option<(i64, Vec<i64>)> {
        None
    }

    /// Container translation (Java `translateContainer`);
    /// default no-op (non-container actions).
    #[allow(
        clippy::too_many_arguments,
        clippy::type_complexity,
        reason = "mirrors the Java translateContainer signature"
    )]
    fn action_translate_container(
        &self,
        _content: Vec<Vec<Box<dyn GraphTargetItem>>>,
        _line_start_item: Option<Rc<dyn GraphSourceItem>>,
        _stack: &mut TranslateStack,
        _output: &mut Vec<Box<dyn GraphTargetItem>>,
        _reg_names: &super::action_graph_source::SharedRegNames,
        _variables: &super::action_graph_source::SharedActionItems,
        _functions: &super::action_graph_source::SharedActionItems,
    ) {
    }

    /// Translation (Java per-subclass `translate`);
    /// no-op until the per-batch translate slices land.
    fn action_translate(
        &self,
        _local_data: &mut dyn BaseLocalData,
        _stack: &mut TranslateStack,
        _output: &mut Vec<Box<dyn GraphTargetItem>>,
        _static_operation: i32,
        _path: &str,
    ) {
    }

    /// Action code (Java `getActionCode`).
    fn action_code(&self) -> i32 {
        self.action_base().action_code
    }

    /// Total length including header (Java
    /// `getTotalActionLength`).
    fn get_total_action_length(&self) -> i32 {
        self.action_base().get_total_action_length()
    }

    /// Sets address (Java `setAddress`).
    fn set_address(&mut self, address: i64) {
        self.action_base_mut().address = address;
    }

    /// Referenced addresses (Java `getRef`, default
    /// none; overridden by jump/if actions).
    fn get_ref(&self, _refs: &mut HashSet<i64>) {}

    /// Java `toString` form (default `"Action<code>"`).
    fn java_to_string(&self) -> String {
        format!("Action{}", self.action_code())
    }
}

impl<T: Action> GraphSourceItem for T {
    fn translate(
        &self,
        local_data: &mut dyn BaseLocalData,
        stack: &mut TranslateStack,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
        static_operation: i32,
        path: &str,
    ) {
        self.action_translate(local_data, stack, output, static_operation, path);
    }

    fn get_stack_pop_count(&self, local_data: &dyn BaseLocalData, stack: &TranslateStack) -> i32 {
        self.action_stack_pop_count(local_data, stack)
    }

    fn get_stack_push_count(&self, local_data: &dyn BaseLocalData, stack: &TranslateStack) -> i32 {
        self.action_stack_push_count(local_data, stack)
    }

    fn get_file_offset(&self) -> i64 {
        self.action_base().file_offset
    }

    fn is_jump(&self) -> bool {
        self.action_is_jump()
    }

    fn is_branch(&self) -> bool {
        self.action_is_branch()
    }

    fn is_exit(&self) -> bool {
        self.action_is_exit()
    }

    fn get_address(&self) -> i64 {
        self.action_base().address
    }

    fn get_line_offset(&self) -> i64 {
        self.action_base().file_offset
    }

    fn get_branches(&self, code: &dyn GraphSource) -> Vec<i32> {
        self.action_get_branches(code)
    }

    fn is_ignored(&self) -> bool {
        self.action_base().is_ignored()
    }

    fn set_ignored(&self, ignored: bool, _pos: i32) {
        self.action_base().set_ignored(ignored);
    }

    fn is_deobfuscate_pop(&self) -> bool {
        self.action_is_deobfuscate_pop()
    }

    fn get_line(&self) -> i32 {
        0
    }

    fn get_file(&self) -> String {
        String::new()
    }

    fn get_bytes_length(&self) -> i32 {
        self.action_base()
            .bytes_length_for(self.content_bytes_length())
    }

    fn get_virtual_address(&self) -> i64 {
        self.action_base().get_virtual_address()
    }

    fn set_virtual_address(&self, virtual_address: i64) {
        self.action_base().set_virtual_address(virtual_address);
    }

    fn container_window(&self) -> Option<(i64, Vec<i64>)> {
        self.action_container_window()
    }

    fn source_as_any(&self) -> &dyn std::any::Any {
        Action::as_any(self)
    }
}

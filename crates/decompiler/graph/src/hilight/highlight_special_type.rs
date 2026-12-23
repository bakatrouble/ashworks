// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.helpers.hilight.HighlightSpecialType`:
//! special types of highlighting, in Java declaration order.

/// Special highlighting kind (Java `HighlightSpecialType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HighlightSpecialType {
    /// Parameter name.
    ParamName,
    /// Parameter.
    Param,
    /// Optional.
    Optional,
    /// Returns.
    Returns,
    /// Type name.
    TypeName,
    /// Class name.
    ClassName,
    /// Method name.
    MethodName,
    /// Trait type.
    TraitType,
    /// Trait name.
    TraitName,
    /// Trait type name.
    TraitTypeName,
    /// Trait value.
    TraitValue,
    /// Slot id.
    SlotId,
    /// Dispatch id.
    DispId,
    /// Flag need rest.
    FlagNeedRest,
    /// Flag native.
    FlagNative,
    /// Flag has optional.
    FlagHasOptional,
    /// Flag has param names.
    FlagHasParamNames,
    /// Flag ignore rest.
    FlagIgnoreRest,
    /// Flag need activation.
    FlagNeedActivation,
    /// Flag need arguments.
    FlagNeedArguments,
    /// Flag set dxns.
    FlagSetDxns,
    /// Try type.
    TryType,
    /// Try name.
    TryName,
    /// Text.
    Text,
    /// Attr metadata.
    AttrMetadata,
    /// Attr final.
    AttrFinal,
    /// Attr override.
    AttrOverride,
    /// Attr 0x8.
    Attr0x8,
    /// Property type.
    PropertyType,
    /// Instance name.
    InstanceName,
    /// Implements.
    Implements,
    /// Extends.
    Extends,
    /// Protected namespace.
    ProtectedNs,
}

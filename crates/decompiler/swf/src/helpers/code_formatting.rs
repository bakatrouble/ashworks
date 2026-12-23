// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.helpers.CodeFormatting`:
//! source-formatting options (flag bits with Java defaults).

/// Code formatting options (Java `CodeFormatting`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeFormatting {
    /// New line characters (Java `newLineChars`).
    pub new_line_chars: String,
    /// Indent string (Java `indentString`).
    pub indent_string: String,
    /// Option bits (see the `*_FLAG` consts below).
    flags: u32,
}

impl CodeFormatting {
    pub const BEGIN_BLOCK_ON_NEW_LINE_FLAG: u32 = 1 << 0;
    pub const SPACE_BEFORE_PARENTHESES_METHOD_CALL_PARENTHESES_FLAG: u32 = 1 << 1;
    pub const SPACE_BEFORE_PARENTHESES_METHOD_CALL_EMPTY_PARENTHESES_FLAG: u32 = 1 << 2;
    pub const SPACE_BEFORE_ARRAY_ACCESS_BRACKETS_FLAG: u32 = 1 << 3;
    pub const SPACE_BEFORE_PARENTHESES_METHOD_DECLARATION_PARENTHESES_FLAG: u32 = 1 << 4;
    pub const SPACE_BEFORE_PARENTHESES_METHOD_DECLARATION_EMPTY_PARENTHESES_FLAG: u32 = 1 << 5;
    pub const SPACE_BEFORE_PARENTHESES_IF_PARENTHESES_FLAG: u32 = 1 << 6;
    pub const SPACE_BEFORE_PARENTHESES_WITH_PARENTHESES_FLAG: u32 = 1 << 7;
    pub const SPACE_BEFORE_PARENTHESES_WHILE_PARENTHESES_FLAG: u32 = 1 << 8;
    pub const SPACE_BEFORE_PARENTHESES_CATCH_PARENTHESES_FLAG: u32 = 1 << 9;
    pub const SPACE_BEFORE_PARENTHESES_SWITCH_PARENTHESES_FLAG: u32 = 1 << 10;
    pub const SPACE_BEFORE_PARENTHESES_FOR_PARENTHESES_FLAG: u32 = 1 << 11;
    pub const SPACE_BEFORE_PARENTHESES_FOR_EACH_PARENTHESES_FLAG: u32 = 1 << 12;
    pub const SPACE_AROUND_OPERATORS_ASSIGNMENT_OPERATORS_FLAG: u32 = 1 << 13;
    pub const SPACE_AROUND_OPERATORS_LOGICAL_OPERATORS_FLAG: u32 = 1 << 14;
    pub const SPACE_AROUND_OPERATORS_EQUALITY_OPERATORS_FLAG: u32 = 1 << 15;
    pub const SPACE_AROUND_OPERATORS_RELATIONAL_OPERATOR_FLAG: u32 = 1 << 16;
    pub const SPACE_AROUND_OPERATORS_BITWISE_OPERATOR_FLAG: u32 = 1 << 17;
    pub const SPACE_AROUND_OPERATORS_ADDITIVE_OPERATOR_FLAG: u32 = 1 << 18;
    pub const SPACE_AROUND_OPERATORS_MULTIPLICATIVE_OPERATOR_FLAG: u32 = 1 << 19;

    #[must_use]
    pub fn begin_block_on_new_line(&self) -> bool {
        self.flags & Self::BEGIN_BLOCK_ON_NEW_LINE_FLAG != 0
    }

    pub fn set_begin_block_on_new_line(&mut self, on: bool) {
        if on {
            self.flags |= Self::BEGIN_BLOCK_ON_NEW_LINE_FLAG;
        } else {
            self.flags &= !Self::BEGIN_BLOCK_ON_NEW_LINE_FLAG;
        }
    }

    #[must_use]
    pub fn space_before_parentheses_method_call_parentheses(&self) -> bool {
        self.flags & Self::SPACE_BEFORE_PARENTHESES_METHOD_CALL_PARENTHESES_FLAG != 0
    }

    pub fn set_space_before_parentheses_method_call_parentheses(&mut self, on: bool) {
        if on {
            self.flags |= Self::SPACE_BEFORE_PARENTHESES_METHOD_CALL_PARENTHESES_FLAG;
        } else {
            self.flags &= !Self::SPACE_BEFORE_PARENTHESES_METHOD_CALL_PARENTHESES_FLAG;
        }
    }

    #[must_use]
    pub fn space_before_parentheses_method_call_empty_parentheses(&self) -> bool {
        self.flags & Self::SPACE_BEFORE_PARENTHESES_METHOD_CALL_EMPTY_PARENTHESES_FLAG != 0
    }

    pub fn set_space_before_parentheses_method_call_empty_parentheses(&mut self, on: bool) {
        if on {
            self.flags |= Self::SPACE_BEFORE_PARENTHESES_METHOD_CALL_EMPTY_PARENTHESES_FLAG;
        } else {
            self.flags &= !Self::SPACE_BEFORE_PARENTHESES_METHOD_CALL_EMPTY_PARENTHESES_FLAG;
        }
    }

    #[must_use]
    pub fn space_before_array_access_brackets(&self) -> bool {
        self.flags & Self::SPACE_BEFORE_ARRAY_ACCESS_BRACKETS_FLAG != 0
    }

    pub fn set_space_before_array_access_brackets(&mut self, on: bool) {
        if on {
            self.flags |= Self::SPACE_BEFORE_ARRAY_ACCESS_BRACKETS_FLAG;
        } else {
            self.flags &= !Self::SPACE_BEFORE_ARRAY_ACCESS_BRACKETS_FLAG;
        }
    }

    #[must_use]
    pub fn space_before_parentheses_method_declaration_parentheses(&self) -> bool {
        self.flags & Self::SPACE_BEFORE_PARENTHESES_METHOD_DECLARATION_PARENTHESES_FLAG != 0
    }

    pub fn set_space_before_parentheses_method_declaration_parentheses(&mut self, on: bool) {
        if on {
            self.flags |= Self::SPACE_BEFORE_PARENTHESES_METHOD_DECLARATION_PARENTHESES_FLAG;
        } else {
            self.flags &= !Self::SPACE_BEFORE_PARENTHESES_METHOD_DECLARATION_PARENTHESES_FLAG;
        }
    }

    #[must_use]
    pub fn space_before_parentheses_method_declaration_empty_parentheses(&self) -> bool {
        self.flags & Self::SPACE_BEFORE_PARENTHESES_METHOD_DECLARATION_EMPTY_PARENTHESES_FLAG != 0
    }

    pub fn set_space_before_parentheses_method_declaration_empty_parentheses(&mut self, on: bool) {
        if on {
            self.flags |= Self::SPACE_BEFORE_PARENTHESES_METHOD_DECLARATION_EMPTY_PARENTHESES_FLAG;
        } else {
            self.flags &= !Self::SPACE_BEFORE_PARENTHESES_METHOD_DECLARATION_EMPTY_PARENTHESES_FLAG;
        }
    }

    #[must_use]
    pub fn space_before_parentheses_if_parentheses(&self) -> bool {
        self.flags & Self::SPACE_BEFORE_PARENTHESES_IF_PARENTHESES_FLAG != 0
    }

    pub fn set_space_before_parentheses_if_parentheses(&mut self, on: bool) {
        if on {
            self.flags |= Self::SPACE_BEFORE_PARENTHESES_IF_PARENTHESES_FLAG;
        } else {
            self.flags &= !Self::SPACE_BEFORE_PARENTHESES_IF_PARENTHESES_FLAG;
        }
    }

    #[must_use]
    pub fn space_before_parentheses_with_parentheses(&self) -> bool {
        self.flags & Self::SPACE_BEFORE_PARENTHESES_WITH_PARENTHESES_FLAG != 0
    }

    pub fn set_space_before_parentheses_with_parentheses(&mut self, on: bool) {
        if on {
            self.flags |= Self::SPACE_BEFORE_PARENTHESES_WITH_PARENTHESES_FLAG;
        } else {
            self.flags &= !Self::SPACE_BEFORE_PARENTHESES_WITH_PARENTHESES_FLAG;
        }
    }

    #[must_use]
    pub fn space_before_parentheses_while_parentheses(&self) -> bool {
        self.flags & Self::SPACE_BEFORE_PARENTHESES_WHILE_PARENTHESES_FLAG != 0
    }

    pub fn set_space_before_parentheses_while_parentheses(&mut self, on: bool) {
        if on {
            self.flags |= Self::SPACE_BEFORE_PARENTHESES_WHILE_PARENTHESES_FLAG;
        } else {
            self.flags &= !Self::SPACE_BEFORE_PARENTHESES_WHILE_PARENTHESES_FLAG;
        }
    }

    #[must_use]
    pub fn space_before_parentheses_catch_parentheses(&self) -> bool {
        self.flags & Self::SPACE_BEFORE_PARENTHESES_CATCH_PARENTHESES_FLAG != 0
    }

    pub fn set_space_before_parentheses_catch_parentheses(&mut self, on: bool) {
        if on {
            self.flags |= Self::SPACE_BEFORE_PARENTHESES_CATCH_PARENTHESES_FLAG;
        } else {
            self.flags &= !Self::SPACE_BEFORE_PARENTHESES_CATCH_PARENTHESES_FLAG;
        }
    }

    #[must_use]
    pub fn space_before_parentheses_switch_parentheses(&self) -> bool {
        self.flags & Self::SPACE_BEFORE_PARENTHESES_SWITCH_PARENTHESES_FLAG != 0
    }

    pub fn set_space_before_parentheses_switch_parentheses(&mut self, on: bool) {
        if on {
            self.flags |= Self::SPACE_BEFORE_PARENTHESES_SWITCH_PARENTHESES_FLAG;
        } else {
            self.flags &= !Self::SPACE_BEFORE_PARENTHESES_SWITCH_PARENTHESES_FLAG;
        }
    }

    #[must_use]
    pub fn space_before_parentheses_for_parentheses(&self) -> bool {
        self.flags & Self::SPACE_BEFORE_PARENTHESES_FOR_PARENTHESES_FLAG != 0
    }

    pub fn set_space_before_parentheses_for_parentheses(&mut self, on: bool) {
        if on {
            self.flags |= Self::SPACE_BEFORE_PARENTHESES_FOR_PARENTHESES_FLAG;
        } else {
            self.flags &= !Self::SPACE_BEFORE_PARENTHESES_FOR_PARENTHESES_FLAG;
        }
    }

    #[must_use]
    pub fn space_before_parentheses_for_each_parentheses(&self) -> bool {
        self.flags & Self::SPACE_BEFORE_PARENTHESES_FOR_EACH_PARENTHESES_FLAG != 0
    }

    pub fn set_space_before_parentheses_for_each_parentheses(&mut self, on: bool) {
        if on {
            self.flags |= Self::SPACE_BEFORE_PARENTHESES_FOR_EACH_PARENTHESES_FLAG;
        } else {
            self.flags &= !Self::SPACE_BEFORE_PARENTHESES_FOR_EACH_PARENTHESES_FLAG;
        }
    }

    #[must_use]
    pub fn space_around_operators_assignment_operators(&self) -> bool {
        self.flags & Self::SPACE_AROUND_OPERATORS_ASSIGNMENT_OPERATORS_FLAG != 0
    }

    pub fn set_space_around_operators_assignment_operators(&mut self, on: bool) {
        if on {
            self.flags |= Self::SPACE_AROUND_OPERATORS_ASSIGNMENT_OPERATORS_FLAG;
        } else {
            self.flags &= !Self::SPACE_AROUND_OPERATORS_ASSIGNMENT_OPERATORS_FLAG;
        }
    }

    #[must_use]
    pub fn space_around_operators_logical_operators(&self) -> bool {
        self.flags & Self::SPACE_AROUND_OPERATORS_LOGICAL_OPERATORS_FLAG != 0
    }

    pub fn set_space_around_operators_logical_operators(&mut self, on: bool) {
        if on {
            self.flags |= Self::SPACE_AROUND_OPERATORS_LOGICAL_OPERATORS_FLAG;
        } else {
            self.flags &= !Self::SPACE_AROUND_OPERATORS_LOGICAL_OPERATORS_FLAG;
        }
    }

    #[must_use]
    pub fn space_around_operators_equality_operators(&self) -> bool {
        self.flags & Self::SPACE_AROUND_OPERATORS_EQUALITY_OPERATORS_FLAG != 0
    }

    pub fn set_space_around_operators_equality_operators(&mut self, on: bool) {
        if on {
            self.flags |= Self::SPACE_AROUND_OPERATORS_EQUALITY_OPERATORS_FLAG;
        } else {
            self.flags &= !Self::SPACE_AROUND_OPERATORS_EQUALITY_OPERATORS_FLAG;
        }
    }

    #[must_use]
    pub fn space_around_operators_relational_operator(&self) -> bool {
        self.flags & Self::SPACE_AROUND_OPERATORS_RELATIONAL_OPERATOR_FLAG != 0
    }

    pub fn set_space_around_operators_relational_operator(&mut self, on: bool) {
        if on {
            self.flags |= Self::SPACE_AROUND_OPERATORS_RELATIONAL_OPERATOR_FLAG;
        } else {
            self.flags &= !Self::SPACE_AROUND_OPERATORS_RELATIONAL_OPERATOR_FLAG;
        }
    }

    #[must_use]
    pub fn space_around_operators_bitwise_operator(&self) -> bool {
        self.flags & Self::SPACE_AROUND_OPERATORS_BITWISE_OPERATOR_FLAG != 0
    }

    pub fn set_space_around_operators_bitwise_operator(&mut self, on: bool) {
        if on {
            self.flags |= Self::SPACE_AROUND_OPERATORS_BITWISE_OPERATOR_FLAG;
        } else {
            self.flags &= !Self::SPACE_AROUND_OPERATORS_BITWISE_OPERATOR_FLAG;
        }
    }

    #[must_use]
    pub fn space_around_operators_additive_operator(&self) -> bool {
        self.flags & Self::SPACE_AROUND_OPERATORS_ADDITIVE_OPERATOR_FLAG != 0
    }

    pub fn set_space_around_operators_additive_operator(&mut self, on: bool) {
        if on {
            self.flags |= Self::SPACE_AROUND_OPERATORS_ADDITIVE_OPERATOR_FLAG;
        } else {
            self.flags &= !Self::SPACE_AROUND_OPERATORS_ADDITIVE_OPERATOR_FLAG;
        }
    }

    #[must_use]
    pub fn space_around_operators_multiplicative_operator(&self) -> bool {
        self.flags & Self::SPACE_AROUND_OPERATORS_MULTIPLICATIVE_OPERATOR_FLAG != 0
    }

    pub fn set_space_around_operators_multiplicative_operator(&mut self, on: bool) {
        if on {
            self.flags |= Self::SPACE_AROUND_OPERATORS_MULTIPLICATIVE_OPERATOR_FLAG;
        } else {
            self.flags &= !Self::SPACE_AROUND_OPERATORS_MULTIPLICATIVE_OPERATOR_FLAG;
        }
    }

    /// Constructs with Java defaults (Java constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            new_line_chars: "\r\n".to_string(),
            indent_string: "   ".to_string(),
            flags: Self::BEGIN_BLOCK_ON_NEW_LINE_FLAG,
        }
    }
}

impl Default for CodeFormatting {
    fn default() -> Self {
        Self::new()
    }
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.helpers.CodeFormatting`:
//! source-formatting options (plain field bag, Java defaults).

/// Code formatting options (Java `CodeFormatting`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "Java field bag mirrored one-to-one (spaceBefore*/spaceAround* options)"
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeFormatting {
    /// New line characters (Java `newLineChars`).
    pub new_line_chars: String,
    /// Indent string (Java `indentString`).
    pub indent_string: String,
    /// Begin block on new line (Java `beginBlockOnNewLine`).
    pub begin_block_on_new_line: bool,
    /// Space before method-call parentheses (Java
    /// `spaceBeforeParenthesesMethodCallParentheses`).
    pub space_before_parentheses_method_call_parentheses: bool,
    /// Space before empty method-call parentheses (Java
    /// `spaceBeforeParenthesesMethodCallEmptyParentheses`).
    pub space_before_parentheses_method_call_empty_parentheses: bool,
    /// Space before array-access brackets (Java
    /// `spaceBeforeArrayAccessBrackets`).
    pub space_before_array_access_brackets: bool,
    /// Space before method-declaration parentheses (Java
    /// `spaceBeforeParenthesesMethodDeclarationParentheses`).
    pub space_before_parentheses_method_declaration_parentheses: bool,
    /// Space before empty method-declaration parentheses (Java
    /// `spaceBeforeParenthesesMethodDeclarationEmptyParentheses`).
    pub space_before_parentheses_method_declaration_empty_parentheses: bool,
    /// Space before if parentheses (Java
    /// `spaceBeforeParenthesesIfParentheses`).
    pub space_before_parentheses_if_parentheses: bool,
    /// Space before with parentheses (Java
    /// `spaceBeforeParenthesesWithParentheses`).
    pub space_before_parentheses_with_parentheses: bool,
    /// Space before while parentheses (Java
    /// `spaceBeforeParenthesesWhileParentheses`).
    pub space_before_parentheses_while_parentheses: bool,
    /// Space before catch parentheses (Java
    /// `spaceBeforeParenthesesCatchParentheses`).
    pub space_before_parentheses_catch_parentheses: bool,
    /// Space before switch parentheses (Java
    /// `spaceBeforeParenthesesSwitchParentheses`).
    pub space_before_parentheses_switch_parentheses: bool,
    /// Space before for parentheses (Java
    /// `spaceBeforeParenthesesForParentheses`).
    pub space_before_parentheses_for_parentheses: bool,
    /// Space before foreach parentheses (Java
    /// `spaceBeforeParenthesesForEachParentheses`).
    pub space_before_parentheses_for_each_parentheses: bool,
    /// Spaces around assignment operators (Java
    /// `spaceAroundOperatorsAssignmentOperators`).
    pub space_around_operators_assignment_operators: bool,
    /// Spaces around logical operators (Java
    /// `spaceAroundOperatorsLogicalOperators`).
    pub space_around_operators_logical_operators: bool,
    /// Spaces around equality operators (Java
    /// `spaceAroundOperatorsEqualityOperators`).
    pub space_around_operators_equality_operators: bool,
    /// Spaces around relational operators (Java
    /// `spaceAroundOperatorsRelationalOperator`).
    pub space_around_operators_relational_operator: bool,
    /// Spaces around bitwise operators (Java
    /// `spaceAroundOperatorsBitwiseOperator`).
    pub space_around_operators_bitwise_operator: bool,
    /// Spaces around additive operators (Java
    /// `spaceAroundOperatorsAdditiveOperator`).
    pub space_around_operators_additive_operator: bool,
    /// Spaces around multiplicative operators (Java
    /// `spaceAroundOperatorsMultiplicativeOperator`).
    pub space_around_operators_multiplicative_operator: bool,
}

impl Default for CodeFormatting {
    fn default() -> Self {
        Self::new()
    }
}

impl CodeFormatting {
    /// Constructs with Java defaults (Java constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            new_line_chars: "\r\n".to_string(),
            indent_string: "   ".to_string(),
            begin_block_on_new_line: true,
            space_before_parentheses_method_call_parentheses: false,
            space_before_parentheses_method_call_empty_parentheses: false,
            space_before_array_access_brackets: false,
            space_before_parentheses_method_declaration_parentheses: false,
            space_before_parentheses_method_declaration_empty_parentheses: false,
            space_before_parentheses_if_parentheses: false,
            space_before_parentheses_with_parentheses: false,
            space_before_parentheses_while_parentheses: false,
            space_before_parentheses_catch_parentheses: false,
            space_before_parentheses_switch_parentheses: false,
            space_before_parentheses_for_parentheses: false,
            space_before_parentheses_for_each_parentheses: false,
            space_around_operators_assignment_operators: false,
            space_around_operators_logical_operators: false,
            space_around_operators_equality_operators: false,
            space_around_operators_relational_operator: false,
            space_around_operators_bitwise_operator: false,
            space_around_operators_additive_operator: false,
            space_around_operators_multiplicative_operator: false,
        }
    }
}

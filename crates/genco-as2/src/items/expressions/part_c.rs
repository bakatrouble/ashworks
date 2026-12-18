// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped item modules (type_operator_item, comma_item, assignment_item, delete_item, undefined_item, null_item) — FLEX-264 S4 shard of
//! `items::expressions`; each inline module is one former per-item file.

pub mod type_operator_item {
    //! `TypeOperatorItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `type_operator` expression language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct TypeOperatorItem {
        pub value: Tokens,
        pub operator: String,
        pub ty: String,
    }

    impl ItemFormat for TypeOperatorItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let value = &this.value;
                let operator = this.operator.as_str();
                let ty = this.ty.as_str();
                let spaced = config.insert_space_binary_operators
                    || operator
                        .chars()
                        .any(|ch| ch.is_ascii_alphanumeric() || ch == '_');
                let mut result = crate::GroupItem::tokens(value);
                if spaced {
                    result.append(" ");
                }
                result.append(operator.to_owned());
                if spaced {
                    result.append(" ");
                }
                result.append(ty.to_owned());
                crate::Expression::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl TypeOperatorItem {
        /// Construct an AS2 type test or coercion, such as `value as Type`.
        /// `operator` and `ty` are trusted AS2 source.
        #[must_use]
        pub fn new(value: &Tokens, operator: &str, ty: &str) -> Self {
            TypeOperatorItem {
                value: value.clone(),
                operator: operator.to_owned(),
                ty: ty.to_owned(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(value: &Tokens, operator: &str, ty: &str) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(value, operator, ty));
            result
        }
    }
}

pub mod comma_item {
    //! `CommaItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `comma` expression language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct CommaItem {
        pub expressions: Vec<Tokens>,
    }

    impl ItemFormat for CommaItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let expressions = this.expressions.as_slice();
                let mut result = Tokens::new();
                result.append("(");
                for (index, expression) in expressions.iter().enumerate() {
                    if index != 0 {
                        result.append(config.comma());
                    }
                    result.append(expression);
                }
                result.append(")");
                crate::Expression::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl CommaItem {
        /// Construct a parenthesized comma expression.
        #[must_use]
        pub fn new(expressions: &[Tokens]) -> Self {
            CommaItem {
                expressions: expressions.to_vec(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(expressions: &[Tokens]) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(expressions));
            result
        }
    }
}

pub mod assignment_item {
    //! `AssignmentItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// An assignment expression: `target = value`, `target += value`, and the
    /// other compound forms FFDec emits for `SetVariable`/`SetMember`
    /// (operators `=`, `+=`, `-=`, `*=`, `/=`, `%=`, `&=`, `|=`, `^=`, `<<=`,
    /// `>>=`, `>>>=`). The target is emitted ungrouped and must be assignable.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct AssignmentItem {
        pub target: Tokens,
        pub operator: String,
        pub value: Tokens,
    }

    impl ItemFormat for AssignmentItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let mut tokens = Tokens::new();
            tokens.append(&self.target);
            if config.insert_space_binary_operators {
                tokens.append(" ");
            }
            tokens.append(self.operator.clone());
            if config.insert_space_binary_operators {
                tokens.append(" ");
            }
            tokens.append(&self.value);
            tokens.format(out, config, format)
        }
    }

    impl AssignmentItem {
        /// Construct `<target> <operator> <value>`. `operator` is trusted AS2
        /// source, conventionally `=` or a compound assignment operator.
        #[must_use]
        pub fn new(target: &Tokens, operator: &str, value: &Tokens) -> Self {
            AssignmentItem {
                target: target.clone(),
                operator: operator.to_owned(),
                value: value.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(target: &Tokens, operator: &str, value: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(target, operator, value));
            result
        }
    }
}

pub mod delete_item {
    //! `DeleteItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// A `delete` expression (FFDec `DeleteActionItem`): `delete obj.prop`,
    /// `delete obj[key]`, or `delete (expr)` for the whole-expression form.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct DeleteItem {
        pub object: Tokens,
        pub selector: DeleteSelector,
    }

    /// What the `delete` operand selects.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum DeleteSelector {
        /// Delete the whole operand expression: `delete (expr)`.
        Whole,
        /// Delete a named property: `delete obj.prop`.
        Member(String),
        /// Delete a computed property: `delete obj[key]`.
        Index(Tokens),
    }

    impl ItemFormat for DeleteItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let mut tokens = Tokens::new();
            tokens.append("delete ");
            match &self.selector {
                DeleteSelector::Whole => {
                    tokens.append(crate::GroupItem::tokens(&self.object));
                }
                DeleteSelector::Member(name) => {
                    tokens.append(crate::GroupItem::tokens(&self.object));
                    tokens.append(".");
                    tokens.append(name.clone());
                }
                DeleteSelector::Index(key) => {
                    tokens.append(crate::GroupItem::tokens(&self.object));
                    tokens.append("[");
                    tokens.append(key);
                    tokens.append("]");
                }
            }
            tokens.format(out, config, format)
        }
    }

    impl DeleteItem {
        /// Construct `delete obj.<name>`. `name` is trusted AS2 source.
        #[must_use]
        pub fn new_member(object: &Tokens, name: &str) -> Self {
            DeleteItem {
                object: object.clone(),
                selector: DeleteSelector::Member(name.to_owned()),
            }
        }

        /// Construct `delete obj[<key>]`.
        #[must_use]
        pub fn new_index(object: &Tokens, key: &Tokens) -> Self {
            DeleteItem {
                object: object.clone(),
                selector: DeleteSelector::Index(key.clone()),
            }
        }

        /// Construct `delete (<expression>)`.
        #[must_use]
        pub fn new_whole(expression: &Tokens) -> Self {
            DeleteItem {
                object: expression.clone(),
                selector: DeleteSelector::Whole,
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens_member(object: &Tokens, name: &str) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new_member(object, name));
            result
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens_index(object: &Tokens, key: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new_index(object, key));
            result
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens_whole(expression: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new_whole(expression));
            result
        }
    }
}

pub mod undefined_item {
    //! `UndefinedItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// The `undefined` literal identifier (FFDec emits it for uninitialized
    /// values and `ActionPush` undefined constants).
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct UndefinedItem {}

    impl ItemFormat for UndefinedItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let mut result = Tokens::new();
            result.append("undefined");
            crate::Expression::tokens(result).format(out, config, format)
        }
    }

    impl Default for UndefinedItem {
        fn default() -> Self {
            Self::new()
        }
    }

    impl UndefinedItem {
        /// Construct the `undefined` literal.
        #[must_use]
        pub fn new() -> Self {
            UndefinedItem {}
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens() -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new());
            result
        }
    }
}

pub mod null_item {
    //! `NullItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// The `null` literal identifier.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct NullItem {}

    impl ItemFormat for NullItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let mut result = Tokens::new();
            result.append("null");
            crate::Expression::tokens(result).format(out, config, format)
        }
    }

    impl Default for NullItem {
        fn default() -> Self {
            Self::new()
        }
    }

    impl NullItem {
        /// Construct the `null` literal.
        #[must_use]
        pub fn new() -> Self {
            NullItem {}
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens() -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new());
            result
        }
    }
}

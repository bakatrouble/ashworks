//! Behavioral arms of the `config-exceptions-probe` that the strict
//! config walker raises: the `Token.*` failures from
//! `ConfigurationBuffer.processValues` (`ConfigurationBuffer.java:200-266`,
//! texts in `ConfigurationException_en.properties:27-31`), complementing
//! the `UnknownVariable`/`TypeMismatch`/`MissingArgument` arms already
//! covered in `strict.rs`. The probe's remaining nested classes are
//! asserted as localized texts in `flex-localization` and recorded as
//! gaps (no `ConfigurationException` type hierarchy in Rust).

use flex_config::{TokenContext, strict::validate_file, strict::validate_text};

#[test]
fn unknown_token_reports_token_name() {
    // `Token.UnknownToken` (`ConfigurationException_en.properties:29`):
    // a `${…}` name the token table cannot resolve fails the value.
    let err = validate_text(
        "<?xml version=\"1.0\"?>\n<flex-config><default-frame-rate>${nosuchtok}</default-frame-rate></flex-config>\n",
    )
    .unwrap_err();
    assert_eq!(
        err.body,
        "configuration variable 'default-frame-rate' value contains unknown token 'nosuchtok'"
    );
    assert_eq!(err.line, Some(2));
}

#[test]
fn unterminated_token_reports_missing_delimiter() {
    // `Token.MissingDelimiter` (`ConfigurationException_en.properties:27`):
    // the bundle text itself carries a stray leading `"`, which both
    // sides reproduce verbatim.
    let err = validate_text(
        "<?xml version=\"1.0\"?>\n<flex-config><default-frame-rate>${rate</default-frame-rate></flex-config>\n",
    )
    .unwrap_err();
    assert_eq!(
        err.body,
        "\"configuration variable 'default-frame-rate' contains token sequence without closing '}'"
    );
    assert_eq!(err.line, Some(2));
}

#[test]
fn self_referential_token_reports_recursion_limit() {
    // `Token.RecursionLimit` (`ConfigurationException_en.properties:30`):
    // `processValues` substitutes up to 100 rounds; a token that
    // expands to itself never settles and fails with this message.
    let ctx = TokenContext::new("/sdk/frameworks", "flex")
        .with_custom_tokens(vec![("loop".to_string(), "${loop}".to_string())]);
    let err = validate_file(
        "<?xml version=\"1.0\"?>\n<flex-config><default-frame-rate>${loop}</default-frame-rate></flex-config>\n",
        None,
        &ctx,
    )
    .unwrap_err();
    assert_eq!(
        err.body,
        "configuration variable 'default-frame-rate' value contains too many levels of recursive token indirection"
    );
    assert_eq!(err.line, Some(2));
}

#[test]
fn token_inside_named_argument_is_checked_at_its_line() {
    // `processValues` runs per committed argument (`buildArgList`), so
    // a bad token under a named argument reports that argument's line,
    // with the owning variable named.
    let err = validate_text(
        "<?xml version=\"1.0\"?>\n<flex-config><default-size><width>${nosuchtok}</width><height>600</height></default-size></flex-config>\n",
    )
    .unwrap_err();
    assert_eq!(
        err.body,
        "configuration variable 'default-size' value contains unknown token 'nosuchtok'"
    );
    assert_eq!(err.line, Some(2));
}

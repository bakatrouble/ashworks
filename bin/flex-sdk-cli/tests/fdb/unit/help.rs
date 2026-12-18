use flex_sdk_cli::fdb::help::{BANNER, topic};

#[test]
fn banner_matches_reference_about_and_copyright() {
    assert!(BANNER.starts_with("Apache fdb (Flash Player Debugger) [build development]"));
    assert!(BANNER.contains("Copyright 2017 The Apache Software Foundation."));
}

#[test]
fn help_topic_lists_commands() {
    let text = topic("help");
    assert!(text.contains("List of fdb commands:"));
    assert!(text.contains("break (b)"));
    assert!(text.contains("quit (q)"));
}

#[test]
fn break_topic_documents_forms() {
    let text = topic("break");
    assert!(text.contains("Set breakpoint at specified line or function."));
    assert!(text.contains("break myapp.mxml:56"));
}

#[test]
fn tutorial_topic_exists() {
    let text = topic("Tutorial");
    assert!(text.contains("A typical fdb session:"));
}

#[test]
fn unknown_topic_falls_back_to_question_section() {
    let text = topic("no-such-topic");
    assert!(text.contains("Undefined command."));
}

#[test]
fn sections_strip_delimiting_blank_lines() {
    let text = topic("quit");
    assert!(text.starts_with("Exit fdb."));
    assert!(!text.starts_with('\n'));
}

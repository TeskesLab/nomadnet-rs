//! Integration tests for Micron markup parsing interop with Python NomadNet.
//!
//! These tests load micron markup fixtures and validate that the Rust parser
//! produces the expected AST structure, matching what the Python parser would produce.

use nomadnet_rs::{micron_parser::InlineSegment, MicronBlock, MicronParser};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/micron");

fn load_text_fixture(name: &str) -> String {
    let path = std::path::Path::new(FIXTURES).join(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()))
}

#[test]
fn test_parse_python_micron_headings() {
    let doc_text = load_text_fixture("micron_full.mu");
    let doc = MicronParser::parse(&doc_text);

    let headings: Vec<&MicronBlock> = doc
        .blocks
        .iter()
        .filter(|b| matches!(b, MicronBlock::Heading { .. }))
        .collect();

    assert_eq!(headings.len(), 3, "should have 3 headings");

    match &headings[0] {
        MicronBlock::Heading { level, segments } => {
            assert_eq!(*level, 1);
            assert!(!segments.is_empty());
        }
        other => panic!("expected heading, got {:?}", other),
    }

    match &headings[1] {
        MicronBlock::Heading { level, .. } => assert_eq!(*level, 2),
        other => panic!("expected heading depth 2, got {:?}", other),
    }

    match &headings[2] {
        MicronBlock::Heading { level, .. } => assert_eq!(*level, 3),
        other => panic!("expected heading depth 3, got {:?}", other),
    }
}

#[test]
fn test_parse_python_micron_plain_text() {
    let doc_text = load_text_fixture("micron_full.mu");
    let doc = MicronParser::parse(&doc_text);

    let has_plain_text = doc.blocks.iter().any(|b| {
        if let MicronBlock::Text { segments, .. } = b {
            segments.iter().any(|s| {
                if let InlineSegment::Text { content, .. } = s {
                    content.contains("plain text")
                } else {
                    false
                }
            })
        } else {
            false
        }
    });
    assert!(has_plain_text, "should have plain text block");
}

#[test]
fn test_parse_python_micron_inline_formatting() {
    let doc_text = load_text_fixture("micron_full.mu");
    let doc = MicronParser::parse(&doc_text);

    let has_bold = doc.blocks.iter().any(|b| {
        if let MicronBlock::Text { segments, .. } = b {
            segments.iter().any(|s| {
                if let InlineSegment::Text { style, .. } = s {
                    style.bold
                } else {
                    false
                }
            })
        } else {
            false
        }
    });
    assert!(has_bold, "should have bold formatting");

    let has_italic = doc.blocks.iter().any(|b| {
        if let MicronBlock::Text { segments, .. } = b {
            segments.iter().any(|s| {
                if let InlineSegment::Text { style, .. } = s {
                    style.italic
                } else {
                    false
                }
            })
        } else {
            false
        }
    });
    assert!(has_italic, "should have italic formatting");

    let has_underline = doc.blocks.iter().any(|b| {
        if let MicronBlock::Text { segments, .. } = b {
            segments.iter().any(|s| {
                if let InlineSegment::Text { style, .. } = s {
                    style.underline
                } else {
                    false
                }
            })
        } else {
            false
        }
    });
    assert!(has_underline, "should have underline formatting");
}

#[test]
fn test_parse_python_micron_links() {
    let doc_text = load_text_fixture("micron_full.mu");
    let doc = MicronParser::parse(&doc_text);

    let has_link = doc.blocks.iter().any(|b| {
        if let MicronBlock::Text { segments, .. } = b {
            segments
                .iter()
                .any(|s| matches!(s, InlineSegment::Link { .. }))
        } else {
            false
        }
    });
    assert!(has_link, "should have a link segment");
}

#[test]
fn test_parse_python_micron_table() {
    let doc_text = load_text_fixture("micron_full.mu");
    let doc = MicronParser::parse(&doc_text);

    let has_table = doc
        .blocks
        .iter()
        .any(|b| matches!(b, MicronBlock::Table { .. }));
    assert!(has_table, "should have a table block");
}

#[test]
fn test_parse_python_micron_divider() {
    let doc_text = load_text_fixture("micron_full.mu");
    let doc = MicronParser::parse(&doc_text);

    let has_divider = doc
        .blocks
        .iter()
        .any(|b| matches!(b, MicronBlock::Divider { .. }));
    assert!(has_divider, "should have a divider");
}

#[test]
fn test_parse_python_micron_literal_mode() {
    let doc_text = load_text_fixture("micron_full.mu");
    let doc = MicronParser::parse(&doc_text);

    let has_literal = doc
        .blocks
        .iter()
        .any(|b| matches!(b, MicronBlock::Literal { .. }));
    assert!(has_literal, "should have a literal block");

    let literal_texts: Vec<&str> = doc
        .blocks
        .iter()
        .filter_map(|b| {
            if let MicronBlock::Literal { content } = b {
                Some(content.as_str())
            } else {
                None
            }
        })
        .collect();

    assert!(
        literal_texts.iter().any(|t| t.contains("literal mode")),
        "literal text content"
    );
}

#[test]
fn test_parse_python_micron_comments_ignored() {
    let doc_text = load_text_fixture("micron_full.mu");
    let doc = MicronParser::parse(&doc_text);

    let has_comment_text = doc.blocks.iter().any(|b| {
        if let MicronBlock::Text { segments, .. } = b {
            segments.iter().any(|s| {
                if let InlineSegment::Text { content, .. } = s {
                    content.contains("This is a comment")
                } else {
                    false
                }
            })
        } else {
            false
        }
    });
    assert!(
        !has_comment_text,
        "comments should not appear in text output"
    );

    let is_comment_block = doc.blocks.iter().any(|b| {
        if let MicronBlock::Comment(c) = b {
            c.contains("This is a comment")
        } else {
            false
        }
    });
    assert!(is_comment_block, "comment should exist as Comment block");
}

#[test]
fn test_parse_python_micron_partial() {
    let doc_text = load_text_fixture("micron_full.mu");
    let doc = MicronParser::parse(&doc_text);

    let has_partial = doc
        .blocks
        .iter()
        .any(|b| matches!(b, MicronBlock::Partial { .. }));
    assert!(has_partial, "should have a partial block");
}

#[test]
fn test_parse_python_micron_plain_text_render() {
    let doc_text = load_text_fixture("micron_full.mu");
    let doc = MicronParser::parse(&doc_text);

    let plain = doc.to_plain_text();

    assert!(plain.contains("Heading 1"), "heading 1 in plain text");
    assert!(plain.contains("Heading 2"), "heading 2 in plain text");
    assert!(plain.contains("plain text"), "plain text preserved");
    assert!(plain.contains("literal mode"), "literal content preserved");
    assert!(plain.contains("cell1"), "table content in plain text");
}

#[test]
fn test_parse_python_micron_anchors() {
    let doc_text = load_text_fixture("micron_anchors.mu");
    let expected: serde_json::Value =
        serde_json::from_str(&load_text_fixture("micron_anchors_expected.json"))
            .expect("valid anchor fixture");
    let doc = MicronParser::parse(&doc_text);

    let anchors = expected["anchors"]
        .as_object()
        .expect("anchor map")
        .iter()
        .map(|(name, block)| {
            (
                name.clone(),
                block.as_u64().expect("anchor block index") as usize,
            )
        })
        .collect();
    let header_blocks = expected["header_rows"]
        .as_array()
        .expect("header rows")
        .iter()
        .map(|block| block.as_u64().expect("header block index") as usize)
        .collect::<Vec<_>>();

    assert_eq!(doc.anchors, anchors);
    assert_eq!(doc.header_blocks, header_blocks);
}

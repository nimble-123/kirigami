use abap_syntax::abap::{self, TokenKind::*};
use abap_syntax::{LexErrorKind, Placement, SourceText, TokenKind as _};

fn lex(src: &str) -> abap::Lexed {
    abap::lex(&SourceText::from_normalized(src))
}

/// Texts of the significant tokens, with `~` marking a token glued to the
/// previous one.
fn shape(src: &str) -> Vec<String> {
    let lx = lex(src);
    lx.significant()
        .map(|i| {
            let glue = if lx.is_glued(i) { "~" } else { "" };
            format!("{glue}{}", lx.tokens[i].text(src))
        })
        .collect()
}

fn kinds(src: &str) -> Vec<abap::TokenKind> {
    let lx = lex(src);
    lx.significant().map(|i| lx.tokens[i].kind).collect()
}

fn errors(src: &str) -> Vec<LexErrorKind> {
    lex(src).errors.iter().map(|e| e.kind).collect()
}

#[test]
fn glued_tokens() {
    assert_eq!(shape("a-b."), ["a-b", "~."]);
    assert_eq!(shape("a - b."), ["a", "-", "b", "~."]);
    assert_eq!(
        shape("x = lv+off(len)."),
        ["x", "=", "lv+off", "~(", "~len", "~)", "~."]
    );
    assert_eq!(shape("meth( a )."), ["meth", "~(", "a", ")", "~."]);
    assert_eq!(
        shape("DATA(x) = 1."),
        ["DATA", "~(", "~x", "~)", "=", "1", "~."]
    );
    assert_eq!(
        shape("SELECT * FROM t INTO @lv."),
        ["SELECT", "*", "FROM", "t", "INTO", "@", "~lv", "~."]
    );
    assert_eq!(
        shape("x = itab[ 1 ]."),
        ["x", "=", "itab", "~[", "1", "]", "~."]
    );
    assert_eq!(
        shape("WRITE 'text'(001)."),
        ["WRITE", "'text'", "~(", "~001", "~)", "~."]
    );
}

#[test]
fn word_forms() {
    assert_eq!(
        shape("NEW /dmo/cl_flight( )."),
        ["NEW", "/dmo/cl_flight", "~(", ")", "~."]
    );
    assert_eq!(shape("x = ls-%cid."), ["x", "=", "ls-%cid", "~."]);
    assert_eq!(
        shape("ASSIGN x TO <fs>."),
        ["ASSIGN", "x", "TO", "<fs>", "~."]
    );
    assert_eq!(
        shape("METHODS m IMPORTING !iv TYPE i."),
        ["METHODS", "m", "IMPORTING", "!iv", "TYPE", "i", "~."]
    );
    assert_eq!(shape("obj->m( )."), ["obj", "~->", "~m", "~(", ")", "~."]);
    assert_eq!(shape("cl=>m( )."), ["cl", "~=>", "~m", "~(", ")", "~."]);
    assert_eq!(shape("intf~m( )."), ["intf", "~~", "~m", "~(", ")", "~."]);
    assert_eq!(
        shape("x = get( )->y."),
        ["x", "=", "get", "~(", ")", "~->", "~y", "~."]
    );
    assert_eq!(
        shape("x = VALUE #( )."),
        ["x", "=", "VALUE", "#", "~(", ")", "~."]
    );
    assert_eq!(shape("x = 'ä' && ü."), ["x", "=", "'ä'", "&&", "ü", "~."]);
}

#[test]
fn chained_statements() {
    assert_eq!(
        shape("DATA: a TYPE i, b TYPE c."),
        ["DATA", "~:", "a", "TYPE", "i", "~,", "b", "TYPE", "c", "~."]
    );
}

#[test]
fn comments_and_placement() {
    let src = "* full line\nDATA x. \" end of line\n\"! doc\nDATA y. \"#EC NEEDED\n";
    let lx = lex(src);
    let comments: Vec<_> = lx
        .tokens
        .iter()
        .enumerate()
        .filter_map(|(i, t)| t.kind.comment().map(|_| (t.kind, lx.placement(i))))
        .collect();
    assert_eq!(
        comments,
        [
            (StarComment, Placement::OwnLine),
            (QuoteComment, Placement::EndOfLine),
            (DocComment, Placement::OwnLine),
            (PseudoComment, Placement::EndOfLine),
        ]
    );
}

#[test]
fn trailing_blanks_of_a_comment_are_whitespace() {
    let lx = lex("x. \" c  \n");
    let texts: Vec<_> = lx
        .tokens
        .iter()
        .map(|t| (t.kind, t.text("x. \" c  \n")))
        .collect();
    assert_eq!(
        texts,
        [
            (Word, "x"),
            (Period, "."),
            (Whitespace, " "),
            (QuoteComment, "\" c"),
            (Whitespace, "  "),
            (Newline, "\n"),
        ]
    );
}

#[test]
fn star_not_in_column_one_is_a_word() {
    assert_eq!(shape("x = a * b."), ["x", "=", "a", "*", "b", "~."]);
}

#[test]
fn pragmas() {
    assert_eq!(shape("DATA x ##NEEDED."), ["DATA", "x", "##NEEDED", "~."]);
    assert_eq!(
        shape("DATA x ##SHADOW[TEXT]."),
        ["DATA", "x", "##SHADOW[TEXT]", "~."]
    );
    assert_eq!(kinds("DATA x ##NEEDED."), [Word, Word, Pragma, Period]);
}

#[test]
fn templates() {
    assert_eq!(
        kinds("x = |a{ b }c{ |d{ e }| }f|."),
        [
            Word,
            Word,
            TemplateHead,
            Word,
            TemplateMiddle,
            TemplateHead,
            Word,
            TemplateTail,
            TemplateTail,
            Period
        ]
    );
    assert_eq!(shape("x = |a\\|b\\{c|."), ["x", "=", "|a\\|b\\{c|", "~."]);
}

#[test]
fn literals_with_escapes() {
    assert_eq!(shape("x = 'it''s'."), ["x", "=", "'it''s'", "~."]);
    assert_eq!(shape("x = `a``b`."), ["x", "=", "`a``b`", "~."]);
}

#[test]
fn macro_body_skips_templates_and_backquote_literals() {
    let bodies = [
        "lv = |it's &1|.",
        "lv = `it's &1`.",
        "lv = |a { 'x|' } b|.",
        "lv = |a { `x|` && |y'| } b|.",
        "lv = |a \\| it's|.",
        "lv = |a \\{ it's|.",
    ];
    for body in bodies {
        let src = format!("DEFINE m.\n  {body}\nEND-OF-DEFINITION.\nm x.\n");
        let lx = lex(&src);
        let opaque: Vec<_> = lx.tokens.iter().filter(|t| t.kind == Opaque).collect();
        assert_eq!(opaque.len(), 1, "{body}");
        assert!(opaque[0].text(&src).contains(body), "{body}");
        assert!(
            !opaque[0].text(&src).contains("END-OF-DEFINITION"),
            "{body}"
        );
        assert!(lx.errors.is_empty(), "{body}");
    }
}

#[test]
fn macro_body_with_deeply_nested_templates_does_not_overflow() {
    let n = 200_000;
    let body = format!("lv = {}|it's|{}.", "|{ ".repeat(n), " }|".repeat(n));
    let src = format!("DEFINE m.\n  {body}\nEND-OF-DEFINITION.\nm x.\n");
    let lx = lex(&src);
    let opaque: Vec<_> = lx.tokens.iter().filter(|t| t.kind == Opaque).collect();
    assert_eq!(opaque.len(), 1);
    assert!(!opaque[0].text(&src).contains("END-OF-DEFINITION"));
}

#[test]
fn verbatim_regions() {
    let src = "METHOD m BY DATABASE PROCEDURE FOR HDB LANGUAGE SQLSCRIPT.\n  -- endmethod. in comment\n  x = \"ENDMETHOD\";\n  ENDMETHOD.\n";
    let lx = lex(src);
    let opaque: Vec<_> = lx.tokens.iter().filter(|t| t.kind == Opaque).collect();
    assert_eq!(opaque.len(), 1);
    assert!(opaque[0].text(src).contains("x = \"ENDMETHOD\";"));
    assert!(!opaque[0].text(src).contains("ENDMETHOD."));

    let src = "define m.\n  WRITE &1. \" END-OF-DEFINITION.\nend-of-definition.\n";
    assert_eq!(kinds(src), [Word, Word, Period, Opaque, Word, Period]);

    let src = "EXEC SQL.\n  SELECT 1 FROM dummy\nENDEXEC.\n";
    assert_eq!(kinds(src), [Word, Word, Period, Opaque, Word, Period]);
}

#[test]
fn commented_out_opener_does_not_match() {
    assert!(
        kinds("* METHOD m BY DATABASE PROCEDURE.\nDATA x.\n")
            .iter()
            .all(|k| *k != Opaque)
    );
}

#[test]
fn unterminated_literals_end_at_the_line_end() {
    let src = "x = 'abc  \ny = 1.";
    assert_eq!(shape(src), ["x", "=", "'abc", "y", "=", "1", "~."]);
    assert_eq!(errors(src), [LexErrorKind::UnterminatedLiteral]);
    assert_eq!(errors("x = `abc"), [LexErrorKind::UnterminatedLiteral]);
    assert_eq!(errors("x = '"), [LexErrorKind::UnterminatedLiteral]);
}

#[test]
fn unterminated_templates_are_reported_once() {
    for src in [
        "x = |abc",
        "x = |a{ b .",
        "x = |a{ |b{ c",
        "x = |abc\ny = 1.",
    ] {
        assert_eq!(errors(src), [LexErrorKind::UnterminatedTemplate], "{src}");
    }
    // Recovery: lexing goes on behind the line of the open template.
    assert_eq!(
        shape("x = |abc\ny = 1."),
        ["x", "=", "|abc", "y", "=", "1", "~."]
    );
}

#[test]
fn missing_block_end_lexes_the_body_as_abap() {
    let src = "METHOD m BY DATABASE PROCEDURE.\n x;\n";
    let lx = lex(src);
    assert_eq!(
        lx.errors.iter().map(|e| e.kind).collect::<Vec<_>>(),
        [LexErrorKind::MissingBlockEnd {
            closer: "ENDMETHOD"
        }]
    );
    assert_eq!(lx.errors[0].span.start, 0);
    assert!(lx.tokens.iter().all(|t| t.kind != Opaque));
}

#[test]
fn the_tokens_cover_the_source() {
    let src = "REPORT z.\n* c\nDATA(x) = |a{ 1 }b|. \"#EC NEEDED\n\tWRITE: / 'x', `y` ##NO_TEXT.\n";
    let lx = lex(src);
    let joined: String = lx.tokens.iter().map(|t| t.text(src)).collect();
    assert_eq!(joined, src);
    assert!(lx.errors.is_empty());
}

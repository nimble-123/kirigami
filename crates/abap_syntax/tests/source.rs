use abap_syntax::{DecodeError, LineEnding, LineIndex, SourceText};

#[test]
fn decode_normalizes_line_breaks_and_strips_the_bom() {
    let s = SourceText::decode(b"\xEF\xBB\xBFa\r\nb\r\r\nc").expect("decodes");
    assert_eq!(s.text(), "a\nb\nc");
    assert!(s.has_bom());
    assert_eq!(s.line_ending(), LineEnding::CrLf);
    assert!(!s.has_final_newline());
}

#[test]
fn encode_restores_the_conventions_of_the_input() {
    let raw = b"\xEF\xBB\xBFa\r\nb\r\n";
    let s = SourceText::decode(raw).expect("decodes");
    assert_eq!(s.encode(s.text()), raw);
    let again = SourceText::decode(&s.encode(s.text())).expect("decodes");
    assert_eq!(again.text(), s.text());
}

#[test]
fn invalid_utf8_reports_the_offset() {
    assert_eq!(
        SourceText::decode(b"ab\xFFc"),
        Err(DecodeError::InvalidUtf8 { offset: 2 })
    );
    assert_eq!(
        SourceText::decode(b"\xEF\xBB\xBFab\xFF"),
        Err(DecodeError::InvalidUtf8 { offset: 5 })
    );
}

#[test]
fn positions_count_utf16_columns() {
    let text = "ab\n€𝄞x\n";
    let ix = LineIndex::new(text);
    assert_eq!(ix.line_count(), 3);
    let p = ix.position(0);
    assert_eq!((p.line, p.column), (1, 1));
    // `x` follows € (1 UTF-16 unit) and 𝄞 (2 units).
    let x = text.find('x').expect("x") as u32;
    let p = ix.position(x);
    assert_eq!((p.line, p.column, p.offset), (2, 4, x));
    // Inside a multi-byte character: that character's column.
    let p = ix.position(4);
    assert_eq!((p.line, p.column), (2, 1));
    assert_eq!(ix.line_text(1), "€𝄞x");
    assert_eq!(ix.position(1000).offset, text.len() as u32);
}

# abap-syntax

Syntax foundation for ABAP and the CDS family (DDLS, DDLX, DCL, BDEF, SRVD), shared by the linter [kirigami](https://github.com/nimble-123/kirigami) and the formatter [origami](https://github.com/nimble-123/origami).

- `SourceText` and `LineIndex`: decoding (UTF-8, byte-order mark, line endings) and positions with UTF-16 columns
- `abap::lex` and `cds::lex`: lossless, error-tolerant lexers. Whitespace and comments are tokens too, so the tokens joined give back the source. Lexing never fails; problems are reported next to the tokens.
- `pragma`: pragmas `##NAME[…]` and pseudo-comments `"#EC …`
- `Diagnostic`, `Severity`, `Span`

The crate has no dependencies and knows no keywords: ABAP has no reserved words, so a parser decides in context.

```rust
use abap_syntax::{SourceText, abap};

let src = SourceText::from_normalized("DATA x TYPE i. \"#EC NEEDED\n");
let lexed = abap::lex(&src);
assert!(lexed.errors.is_empty());
let joined: String = lexed.tokens.iter().map(|t| t.text(src.text())).collect();
assert_eq!(joined, src.text());
```

## Versions

abap-syntax has its own version line, separate from kirigami, and gets a new version only when the crate itself changes. It follows SemVer for 0.x versions: a patch release keeps the public API, a minor release may break it. CI checks this with `cargo-semver-checks`. Different token boundaries for the same input count as a breaking change, and the values of the token kinds stay the same within a minor version.

Details: [DESIGN.md, section 2](https://github.com/nimble-123/kirigami/blob/main/DESIGN.md#2-syntax-basis-abap-syntax) (German). License: MIT.

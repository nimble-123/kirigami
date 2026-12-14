# abap-syntax

Syntax-Basis für ABAP und die CDS-Familie (DDLS, DDLX, DCL, BDEF, SRVD), gemeinsam genutzt von [kirigami](https://github.com/nimble-123/kirigami) und [origami](https://github.com/nimble-123/origami).

- `SourceText` und `LineIndex`: Dekodierung (UTF-8, BOM, Zeilenenden) und Positionen mit UTF-16-Spalten
- `abap::lex` und `cds::lex`: verlustfreie, fehlertolerante Lexer; Leerraum und Kommentare sind Tokens, die Verkettung aller Tokens ergibt die Quelle
- `pragma`: Pragmas `##NAME[…]` und Pseudo-Kommentare `"#EC …`
- `Diagnostic`, `Severity`, `Span`

```rust
use abap_syntax::{SourceText, abap};

let src = SourceText::from_normalized("DATA x TYPE i. \"#EC NEEDED\n");
let lexed = abap::lex(&src);
assert!(lexed.errors.is_empty());
let joined: String = lexed.tokens.iter().map(|t| t.text(src.text())).collect();
assert_eq!(joined, src.text());
```

Details: [DESIGN.md, Kap. 2](https://github.com/nimble-123/kirigami/blob/main/DESIGN.md#2-syntax-basis-abap-syntax). Lizenz: MIT.

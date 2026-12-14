# kirigami-parser

Fehlertoleranter Parser mit verlustfreiem Syntaxbaum ([rowan](https://crates.io/crates/rowan)) für ABAP, Teil von [kirigami](https://github.com/nimble-123/kirigami). Baut auf den Lexern aus [abap-syntax](https://crates.io/crates/abap-syntax) auf.

- `abap::parse` und `abap::parse_with` (Programm oder Dynpro-Ablauflogik) scheitern nie: Der Baum enthält jedes Zeichen der Quelle genau einmal, samt Leerraum, Kommentaren und Pragmas; Fehler stehen neben dem Baum.
- Jede Anweisung hat eine eigene Knotenart (`DataStmt`, `SelectStmt`, `AssignmentStmt`, …) mit Namen, Typen, Ausdrücken, Bedingungen und Open SQL als Unterknoten.
- Kettensätze (`DATA: a TYPE i, b TYPE i.`) sind ein `ChainStmt` mit gemeinsamem Kopf und je einem Anweisungsknoten pro Teil.
- Blöcke (`IF`…`ENDIF`, `METHOD`…`ENDMETHOD`, …) sind verschachtelte Block-, Rumpf- und Klauselknoten.

```rust
use abap_syntax::SourceText;
use kirigami_parser::abap::{self, SyntaxKind};

let src = SourceText::from_normalized("IF a = 1.\n  x = 2. \" Kommentar\nENDIF.\n");
let parse = abap::parse(&src);
assert!(parse.errors().is_empty());
assert_eq!(parse.syntax().to_string(), src.text());
assert_eq!(parse.syntax().first_child().unwrap().kind(), SyntaxKind::IfBlock);
```

Details: [DESIGN.md, Kap. 3](https://github.com/nimble-123/kirigami/blob/main/DESIGN.md#3-parser-und-syntaxbaum-kirigami_parser). Lizenz: MIT.

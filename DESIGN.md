# Technisches Design: kirigami

Ergänzt [ARCHITECTURE.md](ARCHITECTURE.md) um Details auf Code-Ebene. Beschreibt den Ist-Zustand; solange kirigami aufgebaut wird, den Soll-Zustand, gegen den entwickelt wird.

## 1. Projektstruktur

```text
kirigami/
├── Cargo.toml                 # Workspace
├── crates/
│   ├── abap_syntax/           # Crate abap-syntax, geteilt mit origami (ADR-0001)
│   ├── kirigami_parser/
│   ├── kirigami_semantic/
│   ├── kirigami_rules/
│   │   └── src/rules/<regel_id>.rs
│   ├── kirigami_engine/
│   ├── kirigami_cli/          # Binary kirigami, veröffentlicht als Crate abap-kirigami
│   ├── kirigami_lsp/
│   └── kirigami_mcp/
├── editors/vscode/            # VS Code Extension
├── tests/fixtures/<regel_id>/ # Fixtures je Regel
├── corpus/manifest.toml       # Öffentlicher Korpus, Quellen nie eingecheckt
├── fuzz/
├── xtask/                     # corpus fetch|lex|parse, parity, bench
└── action.yml                 # GitHub Action
```

Zentrale Bibliotheken: `rowan` (Syntaxbaum), `rayon` (Parallelität), `serde` und `toml` (Konfiguration), `ignore` (Dateiauswahl mit gitignore-Mustern), `annotate-snippets` (Terminal-Ausgabe), `serde-sarif` (SARIF), `lsp-server` und `lsp-types` (Language Server), `rmcp` (MCP), `insta` (Snapshot-Tests), `cargo-fuzz`.

## 2. Syntax-Basis (`abap-syntax`)

Das Crate hat keine Abhängigkeiten und kennt keine Schlüsselwörter: ABAP hat keine reservierten Wörter, darüber entscheidet der Parser im Kontext.

| Modul | Inhalt |
|---|---|
| `source` | `SourceText::decode` prüft UTF-8, entfernt ein BOM und normalisiert Zeilenenden auf LF; `encode` stellt BOM, Zeilenende und Schlussnewline der Eingabe wieder her. `LineIndex` bildet Byte-Offsets auf Zeile und Spalte ab (Spalten in UTF-16-Einheiten, wie LSP und SARIF sie erwarten). Eingaben über 4 GiB werden abgelehnt, damit alle Offsets in `u32` passen. |
| `span` | `Span { start, end }`: Byte-Bereich im normalisierten Text |
| `token` | `Token<K> { kind, span }`, `Lexed<K> { tokens, errors }`, Trait `TokenKind` (Trivia, Kommentarform, Zeilenumbruch), `LexError`, `CommentSyntax`, `Placement` |
| `abap` | `TokenKind` und `lex` für ABAP |
| `cds` | `TokenKind`, `Dialect` (DDLS, DDLX, DCL, BDEF, SRVD) und `lex` für die CDS-Familie |
| `pragma` | Pragmas `##NAME[…]` in Name und Parameter zerlegen, Codes aus Pseudo-Kommentaren `"#EC …` lesen |
| `diagnostic` | `Severity` und `Diagnostic { code, severity, message, span }`; die Codes selbst gehören den Werkzeugen |

### 2.1 Lexer

- **Verlustfrei:** Leerraum, Zeilenumbrüche und Kommentare sind ebenfalls Tokens (Trivia). Die Tokens überdecken die Quelle lückenlos und ohne Überlappung; ihre Verkettung ergibt die Quelle. Ob zwei Tokens aneinanderkleben, folgt daraus, ob zwischen ihnen Trivia steht (`Lexed::is_glued`); ob ein Kommentar hinter Code steht, liefert `Lexed::placement`.
- **Fehlertolerant:** `lex` scheitert nie. Probleme landen in `Lexed::errors`, und der Lexer setzt sinnvoll fort:
  - Literal `'…'` oder `` `…` `` ohne Abschluss: das Token endet am Zeilenende.
  - String-Template ohne `|` bzw. eingebetteter Ausdruck ohne `}`: das Template endet am Zeilenende und gilt als geschlossen; gemeldet wird es einmal.
  - CDS-Blockkommentar ohne `*/`: der Kommentar reicht bis zum Ende.
  - AMDP-Methode, `EXEC SQL` oder Makro ohne Abschluss: der Rumpf wird als normales ABAP gelesen.
- **ABAP:** Kommentarzeile mit `*` in Spalte 1, Zeilenendkommentar `"`, ABAP Doc `"!`, Pseudo-Kommentar `"#EC`, Pragma `##`, String-Templates `|…{ }…|` mit eingebetteten Ausdrücken (Kopf, Mitte, Ende), Literale mit `'` und `` ` ``, Satzzeichen von Kettensätzen `:` und `,`. Getrennt wird nur an Leerraum, Satzzeichen und den Selektoren `->`, `=>`, `~` zwischen zwei Zeichen; alles andere ist ein Wort (`/NS/NAME`, `%cid`, `<fs>`, `ls_struc-comp`, `END-OF-DEFINITION`). Den Komponentenselektor `-` trennt der Parser. Die Rümpfe von AMDP-Methoden, `EXEC SQL` und Makrodefinitionen sind je ein opakes Token.
- **CDS-Familie:** ein Lexer für alle fünf Sprachen; `--` ist nur in DDLS, DDLX und DCL ein Kommentar. Bezeichner mit Namensraum (`/DMO/I_Travel`), `$projection`, `#ENUM` und `@<` sind je ein Token.
- **Tests:** Beispieltests je Sprache und Eigenschaftstests (`proptest`) über beliebige und ABAP-ähnliche Eingaben: kein Absturz, lückenlose Überdeckung, Tokens auf Zeichengrenzen, deterministisch.

## 3. Parser und Syntaxbaum (`kirigami_parser`)

Zwei Parser, `abap` und `cds`, bauen aus den Tokens von `abap-syntax` je einen `rowan`-Baum (Green/Red Tree): verlustfrei, unveränderlich, mit günstigen Teilbäumen für inkrementelles Neuparsen im Editor. Beide scheitern nie; Fehler stehen als `SyntaxError { message, span }` neben dem Baum.

| Modul | Inhalt |
|---|---|
| `event` | Ereignisse `Start(kind)`, `Finish`, `Token` und der Builder, der daraus mit den Trivia der Lexer den Green Tree baut |
| `abap::kind` | `SyntaxKind`: Tokenarten, Struktur (`SourceFile`, `ChainStmt`, `ChainHead`, `Body`, `Error`), Blöcke (`IfBlock`, `MethodBlock`, …), Klauseln (`ElseClause`, `WhenClause`, `CatchClause`, …), Ausdrucksknoten und je Anweisungsart ein Knoten (`DataStmt`, `SelectStmt`, …) |
| `abap::grammar` | Grammatiktabelle der Anweisungen in PEG-Notation, Übersetzer und Interpreter ([ADR-0003](docs/adr/0003-anweisungsgrammatik-als-tabelle.md)) |
| `abap::expr`, `abap::sql` | Handgeschriebene Parser für Operanden, Ausdrücke, Konstruktoren, Templates, Bedingungen und Open SQL |
| `abap::blocks` | Verschachtelung der Anweisungen zu Blöcken |
| `cds` | `SyntaxKind` und rekursiver Abstieg für DDLS, DDLX, DCL, BDEF und SRVD |

### 3.1 ABAP: Ablauf

1. **Anweisungen:** Die signifikanten Tokens (ohne Trivia, Pragmas und opake Rümpfe) werden an Punkten getrennt. Ein Doppelpunkt macht einen Kettensatz: Jeder Teil zwischen Kommas wird zusammen mit dem Kopf geparst, als wäre er ausgeschrieben. Im Baum ist das ein `ChainStmt` mit `ChainHead`, `Colon`, je einem Anweisungsknoten pro Teil, `Comma` und `Period`; Knoten, die den Doppelpunkt überspannen, werden in Kopf und Teil getrennt. Namen aus `DEFINE` machen ihre Aufrufe zu `MacroCallStmt`.
2. **Grammatik:** Eine Anweisung wird gegen die Grammatiken geprüft, die mit ihrem ersten Wort beginnen können, danach gegen die allgemeinen (Zuweisung, Methodenaufruf). Der erste vollständige Treffer entscheidet Art und Struktur. Passt keine, behält die Anweisung die Art des Kandidaten, der am weitesten kam, und ein `Error`-Knoten nimmt den Rest auf (`DATA statement: unexpected …`).
3. **Blöcke:** Öffnende, mittlere und schließende Anweisungen (`IF`/`ELSEIF`/`ENDIF`, `METHOD`/`ENDMETHOD`, `TRY`/`CATCH`/`ENDTRY`, `CASE`/`WHEN`, `CLASS … DEFINITION`/Sektionen/`ENDCLASS`, …) werden zu `…Block`-Knoten mit `Body` und Klauseln verschachtelt. `SELECT` öffnet nur als Schleife einen Block. Fehlt ein Ende, wird der Block am Dateiende oder am äußeren Ende geschlossen (`missing ENDIF`); ein Ende ohne Anfang bleibt eine Anweisung mit Fehler.

### 3.2 ABAP: Grammatik-Notation

| Notation | Bedeutung |
|---|---|
| `DATA`, `END-OF-DEFINITION` | Schlüsselwort (Großbuchstaben, ohne Rücksicht auf Groß-/Kleinschreibung im Code) |
| `'('`, `'='` | Satzzeichen oder Operator nach Text |
| `<name>` | benannte Regel aus der Tabelle oder eingebaute Regel (`<id>`, `<expr>`, `<cond>`, `<target>`, `<type>`, `<sql_cond>`, …) |
| `a b`, `a \| b`, `[a]`, `(a)`, `a*`, `a+` | Folge, Alternative, Option, Gruppe, Wiederholung |
| `!a`, `&a` | negative und positive Vorausschau |
| `^a` | `a` klebt am vorigen Token (kein Leerraum dazwischen) |

Benannte Regeln können ihre Treffer in einen Knoten fassen (`Declaration`, `TypeSpec`, `Parameter`, `SqlInto`, …). Weil ABAP keine reservierten Wörter hat, ist jedes Schlüsselwort auch als Name zulässig, wo die Grammatik einen Namen erwartet; die Vorausschau trennt beides, wo nötig.

### 3.3 Trivia und Verlustfreiheit

- Jedes Zeichen der Quelle steht genau einmal im Baum: `tree.to_string()` ergibt den normalisierten Text.
- Leerraum und Kommentare vor einer Anweisung gehören zu ihrem Elternknoten, vor ihr. Ein Kommentar am Ende der Zeile, auf der ein Knoten endet, gehört in diesen Knoten; so trägt eine Anweisung ihren Zeilenendkommentar.
- Pragmas und Pseudo-Kommentare stehen als Tokens an ihrer Stelle; opake Rümpfe (AMDP, `EXEC SQL`, Makrodefinitionen) als ein `Opaque`-Token.
- Wörter, die der Lexer zusammenhält (`ls_struc-comp`, `a+5(2)`), trennt der Parser in Tokens mit `Dash` bzw. `Operator`.

### 3.4 ABAP: Modi

`parse_with(src, Mode)` kennt zwei Modi: `Program` für Programme, Klassen, Interfaces, Funktionsgruppen und Includes, `FlowLogic` für die Ablauflogik von Dynpros (`*.screen_NNNN.abap`) mit eigener Grammatik (`PROCESS`, `MODULE`, `FIELD`, `CHAIN`, `LOOP`, `CALL SUBSCREEN`).

### 3.5 CDS-Familie

`cds::parse(src, Dialect)` ist ein handgeschriebener rekursiver Abstieg für alle fünf Sprachen:

- **Annotationen** `@Name.pfad: wert` und `@<…` hinter einem Element, überall erlaubt; Werte sind Literale, Enum-Werte, `#(Element)`, Pfade, Arrays und Objekte (`Annotation`, `AnnotationName`, `AnnotationArray`, `AnnotationObject`, `AnnotationProperty`).
- **Definitionen** `define …`, `extend …`, `annotate …`: Die Wörter vor dem Namen bestimmen die Art (`ViewEntityDef`, `ViewDef`, `CustomEntityDef`, `AbstractEntityDef`, `TableFunctionDef`, `HierarchyDef`, `ExtendDef`, `AnnotateDef`, `RoleDef`, `BehaviorDef`, `ServiceDef`, `OtherDef`), dann folgen `Name`, Kopf, `Block` und bei Views die Klauseln nach dem Block (`WhereClause`, `GroupByClause`, `HavingClause`, `UnionClause`).
- **Kopf einer DDLS:** `ParamList`, `SelectSource` (`as select [distinct] from`), `ProjectionSource` (`as projection on`), `DataSource` mit Parameterbindung und `Alias`, `JoinClause`, `AssociationDef` mit `Cardinality`, `OnClause` und `DefaultFilter`.
- **Elemente** im Block von DDLS und DDLX (`Element`): Annotationen, `key`/`virtual`, ein Ausdruck mit `Alias`, dahinter `TypeRef`, `RedirectedTo`, `localized` oder eine Assoziation; getrennt durch `,` oder `;`.
- **Anweisungen** in BDEF, SRVD und DCL (`Stmt`): Wörter und Klammergruppen bis `;` oder bis einschließlich eines verschachtelten Blocks; `where`-Bedingungen werden als Ausdruck geparst, `as`/`alias` als `Alias`.
- **Ausdrücke und Bedingungen** mit Präzedenz (`or` < `and` < `not` < Vergleich < `+ -` < `* /` < unäres Minus): Pfade mit Filtern (`PathExpr`, `PathFilter`), `ParamRef`, `Literal` (auch typisiert wie `abap.char'X'`), `CallExpr` mit `NamedArg` (`p: wert`, `p => wert`), `CaseExpr`, `CastExpr`, `ComparisonExpr` (auch `is [not] null|initial`, `between`, `like`, `in`), `LogicalExpr`, `NotExpr`.
- Konstrukte ohne eigene Struktur bleiben Wörter und Klammergruppen (`Group`), damit gültige, seltene Syntax keine Fehler erzeugt. Gemeldet werden ungleiche Klammern, fehlerhafte Annotationen, kaputte Ausdrücke an bekannten Stellen und in DDLS, DDLX, DCL und SRVD Quelltext vor einer Definition.

### 3.6 Typisierte Sicht für Regeln

`abap::ast` und `cds::ast` legen typisierte Hüllen über den Baum (Trait `AstNode` mit `cast` und `syntax`); sie kopieren nichts und führen über `syntax()` zurück zum Knoten. `Parse::source_file()` liefert die Wurzel.

| ABAP | Zugriff |
|---|---|
| `SourceFile` | `statements()` in Quelltextreihenfolge, Teile von Kettensätzen einzeln; `blocks()`, `comments()` |
| `Statement` | `kind`, `chain`, `head` (gemeinsamer Kettenkopf), `tokens` und `keywords` wie ausgeschrieben, `name`, `comments`, `pragmas` (auch die des Kopfs), `pseudo_comments`, äußerste `conditions`, `period`, `block` (den es öffnet, fortsetzt oder schließt), `enclosing_block`, `has_error` |
| `Block`, `Clause` | `opener`, `closer`, `body`, `body_statements`, `clauses`, `name`, `parent_block` |
| `Condition` | `kind`, `operator` (`AND`, `=`, `IS INITIAL`), `operands` |
| `Declaration` | `name`, `is_begin`, `is_end` (`BEGIN OF`/`END OF`) |

| CDS | Zugriff |
|---|---|
| `SourceFile` | `definitions`, Kopf-`annotations`, `statements` außerhalb einer Definition |
| `Definition` | `kind`, `name`, `alias`, `is_root`, `source`, `elements`, `statements`, `associations` |
| `Element` | `annotations`, `is_key`, `expression`, `alias`, `name`, `type_ref` |
| `Annotation` | `name` (`EndUserText.label`), `value`, `is_post` |
| `Association` | `is_composition`, `target`, `name`, `cardinality`, `condition` |
| `Stmt` | `words`, `block`, `statements`, `alias` |

### 3.7 Grenzen

- Die Rekursion ist in beiden Parsern auf 200 Ebenen begrenzt; tiefere Klammerungen werden zu Fehlern statt zu einem Stapelüberlauf.
- Sprachversion: Der Parser kennt die Syntax von S/4HANA (bis SAP_BASIS 8.16); Konstrukte, die in der konfigurierten Version nicht erlaubt sind, meldet eine Regel, nicht der Parser.

## 4. Semantische Analyse (`kirigami_semantic`)

- **Registry:** alle Objekte aus Quellen und Abhängigkeiten mit Typ, Name und Schnittstelle (Klassen, Interfaces, Funktionsgruppen, Dictionary-Objekte, CDS-Entitäten, Behavior-Definitionen).
- **Symbole:** je Objekt Gültigkeitsbereiche (Klasse, Methode, Form, Funktionsbaustein) mit Variablen, Typen, Konstanten und Feldsymbolen.
- **Typen:** Auflösung eingebauter und Dictionary-Typen sowie von Referenzen auf Klassen und Interfaces, soweit die Registry sie kennt.
- **Unbekanntes:** ist ein Objekt weder in den Quellen noch in den Abhängigkeiten, gilt es als unbekannt; Regeln behandeln das ohne Abhängigkeiten tolerant (keine Meldung).
- Die Registry ist nach dem Aufbau unveränderlich und wird von allen Regel-Durchläufen parallel gelesen. Im Editor wird sie je geänderter Datei aktualisiert.

## 5. Regeln (`kirigami_rules`)

Eine Datei pro Regel (ADR-0002). Jede Regel besteht aus:

- **Metadaten:** ID (wie in abaplint, z. B. `line_length`), Titel, Kategorie, Standard-Schweregrad, Tags (`single_file`, `quickfix`, `styleguide`, …), zugehöriges Pragma bzw. Pseudo-Kommentar, Kurzbeschreibung mit gutem und schlechtem Beispiel.
- **Optionen:** eine `serde`-Struktur mit Standardwerten; daraus entstehen Konfigurationsschema und Doku.
- **Interessen:** die Knotentypen, für die die Regel aufgerufen werden will, oder `file` bzw. `project` für Regeln, die eine ganze Datei oder die Registry betrachten.
- **Prüfung:** erhält Knoten, Datei-Kontext und lesenden Zugriff auf die Registry und meldet Befunde über einen Sammler.
- **Fix (optional):** liefert Textänderungen zum Befund.

Ein Makro registriert die Regel in einer statischen Liste (`linkme` bzw. ein Build-Script, das `src/rules/` einliest). Eine neue Regel braucht nur ihre Datei und ihre Fixtures.

## 6. Engine (`kirigami_engine`)

- **Dateiauswahl:** `ignore` mit `.gitignore` und den globalen Ausschlussmustern; Zuordnung der Datei zum Objekttyp über die abapGit-Dateinamen (`zcl_foo.clas.abap`, `zi_bar.ddls.asddls`, …).
- **Ausführung:** Parsen parallel je Datei, dann Aufbau der Registry, dann je Datei parallel ein Baumdurchlauf, bei dem für jeden Knoten nur die angemeldeten Regeln laufen. Projektregeln laufen danach einmal.
- **Unterdrückung:** Befunde werden gegen Pragmas und Pseudo-Kommentare der betroffenen Anweisung und gegen Ausschlussmuster der Regel geprüft.
- **Fehler in Regeln:** eine Regel, die intern scheitert, erzeugt einen Befund `internal_error` für diese Datei; andere Regeln laufen weiter.
- **Determinismus:** Befunde werden nach Datei, Position und Regel-ID sortiert, unabhängig von der Reihenfolge der Threads.

## 7. Befunde und Fixes

```text
Diagnostic { rule, severity, file, range, message, fix: Option<Fix> }
Fix        { edits: Vec<TextEdit>, safe: bool }
TextEdit   { range, replacement }
```

- `range` sind Byte-Offsets; Zeile und Spalte (UTF-16 für LSP) berechnet der Reporter über den Zeilenindex.
- `kirigami fix` wendet nur sichere Fixes an, verwirft überlappende, parst das Ergebnis erneut und schreibt eine Datei nur, wenn sie danach ohne Parserfehler bleibt. Es wiederholt das, bis keine Fixes mehr anfallen (höchstens eine feste Anzahl Runden), sodass ein zweiter Lauf nichts mehr ändert.

## 8. Konfiguration

```toml
# kirigami.toml
extends = "clean"                  # recommended | clean | all
version = "v816"                   # Sprachversion
cloud = false                      # ABAP Cloud
exclude = ["src/generated/**"]

[dependencies]
sap = { git = "https://github.com/abaplint/deps", rev = "…" }
local = { path = "../deps" }

[rules.line_length]
severity = "warning"
length = 120
exclude = ["src/legacy/**"]

[rules.obsolete_statement]
enabled = false
```

- Auflösung: eingebautes Profil, dann Überschreibungen aus der Datei. Unbekannte Schlüssel sind ein Fehler mit Hinweis auf die nächstliegende Regel-ID.
- Ein JSON-Schema wird aus den Optionen der Regeln erzeugt und für Editor-Unterstützung veröffentlicht.
- `kirigami import abaplint.json` bildet `rules`, `syntax.version`, `global.exclude` und `dependencies` ab und kommentiert, was sich nicht übertragen lässt.

## 9. Ausgabe

Ein `Reporter`-Trait mit den Implementierungen:

| Reporter | Zweck |
|---|---|
| `pretty` (Standard im Terminal) | Codeausschnitt mit Markierung, Regel-ID, Meldung, Hinweis auf Fix |
| `compact` | Eine Zeile je Befund: `datei:zeile:spalte: schweregrad regel meldung` |
| `json` | Stabiles, versioniertes Schema |
| `sarif` | SARIF 2.1.0 für Code Scanning |
| `github` | Workflow-Kommandos für Annotationen in der Action |
| `agent` | Kompakt, mit nächstem Schritt, für MCP und Agenten |

## 10. CLI

| Befehl | Wirkung |
|---|---|
| `kirigami [check] [pfade…]` | Prüft; Standard ist das aktuelle Verzeichnis |
| `kirigami fix [pfade…]` | Wendet sichere Fixes an |
| `kirigami import <abaplint.json>` | Erzeugt `kirigami.toml` |
| `kirigami rules [regel]` | Listet Regeln bzw. zeigt Doku und Optionen |
| `kirigami --lsp` / `--mcp` | Startet Language Server bzw. MCP-Server über stdio |

Wichtige Optionen: `--format`, `--config`, `--stdin-filepath`, `--threads`. Exit-Codes: `0` keine Fehler, `1` Befunde mit Schweregrad Fehler, `2` Konfigurations- oder Aufruffehler.

## 11. Tests

Kundencode wird nie eingecheckt. Alles im Repo ist öffentlicher Code mit klarer Lizenz oder selbst geschrieben.

1. **Fixtures je Regel** unter `tests/fixtures/<regel_id>/`: Positiv- und Negativbeispiele, erwartete Befunde und Fixes als `insta`-Snapshots. abaplint steht unter MIT; seine Testfälle dürfen mit Quellenangabe übernommen werden.
2. **Parser-Tests:** erwartete Bäume (`debug_tree`) und Knotenarten für ABAP-Anweisungen, Kettensätze, Blöcke, CDS-Definitionen, Annotationen, Elemente und Fehler; Eigenschaftstests (`proptest`), dass der Baum beliebige und ABAP-ähnliche Eingaben verlustfrei wiedergibt; ein Test, dass jede Anweisungsart eine übersetzbare Grammatik hat.
3. **Öffentlicher Korpus:** `corpus/manifest.toml` mit gepinnten Commits und SPDX-Lizenz je Repo; `cargo xtask corpus fetch` lädt ihn nach `corpus/repos/`, das nie eingecheckt wird. `cargo xtask corpus lex` lext jede ABAP- und CDS-Datei, scheitert an jeder Lücke in der Token-Überdeckung und an jedem Lexer-Fehler und gibt Dateien, Zeilen und Zeit getrennt nach modernem und klassischem Code aus; `cargo xtask corpus parse` parst jede ABAP- und CDS-Datei (Ablauflogik im Modus `FlowLogic`) und scheitert an jedem Baum, der seine Quelle nicht wiedergibt, und an jedem Syntaxfehler; `--list` zeigt alle Fehler statt einer Zusammenfassung. Die CI ruft beide in jedem PR auf. Auswahl und Kandidaten: [docs/testing/corpus.md](docs/testing/corpus.md).
4. **Paritätstest:** `cargo xtask parity` lässt eine gepinnte abaplint-Version und kirigami mit äquivalentem Profil über den Korpus laufen und vergleicht die normalisierten Befunde. Repos mit eigener `abaplint.json` testen zugleich `kirigami import`. Bekannte, begründete Abweichungen stehen in `corpus/parity-exceptions.toml`.
5. **Privater Korpus:** `cargo xtask parity --path <ordner>` und `cargo xtask bench --path <ordner>` laufen lokal auf Kundencode; festgehalten werden nur anonyme Kennzahlen.
6. **Fuzzing** mit `cargo-fuzz` in einem eigenen Workspace `fuzz/`: das Ziel `lex` prüft die Lexer auf Abstürze und lückenlose Überdeckung, das Ziel `parse` den Parser auf Abstürze, Verlustfreiheit und Fehlerbereiche innerhalb der Quelle. Jeder PR fuzzt eine Minute, `fuzz.yml` jede Nacht eine Stunde mit dem Korpus als Saat und meldet Funde als Issue.
7. **Benchmarks** über den Korpus in CI, zunächst ohne Schwelle (NFR-01).

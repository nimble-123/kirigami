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
├── xtask/                     # corpus fetch, parity, bench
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

- Handgeschriebener rekursiver Abstieg je Anweisung; Ausdrücke mit Präzedenz-Parsing.
- Ergebnis ist ein `rowan`-Baum (Green/Red Tree): verlustfrei, unveränderlich, mit günstigen Teilbäumen für inkrementelles Neuparsen im Editor.
- Darüber typisierte Knoten (`MethodImplementation`, `SelectStatement`, …) mit Zugriffsmethoden, die Regeln statt roher Tokens nutzen.
- Fehlertoleranz: eine nicht erkannte Anweisung wird zum Knoten `ErrorStatement` bis zum nächsten Punkt; der Parser setzt danach normal fort. Ungleiche Blockpaare (`IF` ohne `ENDIF`) werden als Fehlerknoten markiert, ohne den restlichen Baum zu verwerfen.
- Kettensätze werden im Baum als ein Knoten mit Teilanweisungen abgebildet, damit Regeln jede Teilanweisung wie eine eigene sehen.
- Sprachversion: der Parser kennt die Syntax bis SAP_BASIS 8.16; Konstrukte, die in der konfigurierten Version nicht erlaubt sind, meldet eine Regel, nicht der Parser.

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
2. **Parser-Tests:** Snapshots der Bäume; Eigenschaftstest, dass der Baum die Quelle verlustfrei wiedergibt.
3. **Öffentlicher Korpus:** `corpus/manifest.toml` mit gepinnten Commits und SPDX-Lizenz je Repo; `cargo xtask corpus fetch` lädt ihn nach `corpus/repos/`, das nie eingecheckt wird. `cargo xtask corpus lex` lext jede ABAP- und CDS-Datei, scheitert an jeder Lücke in der Token-Überdeckung und an jedem Lexer-Fehler und gibt Dateien, Zeilen und Zeit getrennt nach modernem und klassischem Code aus; die CI ruft es in jedem PR auf. Auswahl und Kandidaten: [docs/testing/corpus.md](docs/testing/corpus.md).
4. **Paritätstest:** `cargo xtask parity` lässt eine gepinnte abaplint-Version und kirigami mit äquivalentem Profil über den Korpus laufen und vergleicht die normalisierten Befunde. Repos mit eigener `abaplint.json` testen zugleich `kirigami import`. Bekannte, begründete Abweichungen stehen in `corpus/parity-exceptions.toml`.
5. **Privater Korpus:** `cargo xtask parity --path <ordner>` und `cargo xtask bench --path <ordner>` laufen lokal auf Kundencode; festgehalten werden nur anonyme Kennzahlen.
6. **Fuzzing** mit `cargo-fuzz` in einem eigenen Workspace `fuzz/`: das Ziel `lex` prüft die Lexer auf Abstürze und lückenlose Überdeckung. Jeder PR fuzzt eine Minute, `fuzz.yml` jede Nacht eine Stunde mit dem Korpus als Saat und meldet Funde als Issue.
7. **Benchmarks** über den Korpus in CI, zunächst ohne Schwelle (NFR-01).

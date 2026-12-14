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
│   ├── kirigami_cli/          # Binary kirigami, veröffentlicht als Crate kirigami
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

## 2. Lexer (`abap-syntax`)

- Ein Lexer je Sprache (ABAP, CDS, BDEF) über einer gemeinsamen Token-Darstellung: Art, Bereich (Byte-Offsets) und Zugehörigkeit zu Leerraum oder Kommentar.
- ABAP-Besonderheiten: Kommentarzeile mit `*` in Spalte 1, Zeilenendkommentar mit `"`, Pseudo-Kommentare `"#EC`, Pragmas `##`, String-Templates `|…{ }…|` mit eingebetteten Ausdrücken, Literale mit `'` und `` ` ``, Kettensätze mit `:` und `,`.
- Schlüsselwörter werden nicht im Lexer erkannt, weil ABAP keine reservierten Wörter hat; darüber entscheidet der Parser im Kontext.
- Der Lexer verliert kein Zeichen: die Verkettung aller Tokens ergibt die Quelle.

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
3. **Öffentlicher Korpus:** `corpus/manifest.toml` mit gepinnten Commits und SPDX-Lizenz je Repo; `cargo xtask corpus fetch` lädt ihn nach `corpus/repos/`, das nie eingecheckt wird. Kandidaten: [docs/testing/corpus.md](docs/testing/corpus.md).
4. **Paritätstest:** `cargo xtask parity` lässt eine gepinnte abaplint-Version und kirigami mit äquivalentem Profil über den Korpus laufen und vergleicht die normalisierten Befunde. Repos mit eigener `abaplint.json` testen zugleich `kirigami import`. Bekannte, begründete Abweichungen stehen in `corpus/parity-exceptions.toml`.
5. **Privater Korpus:** `cargo xtask parity --path <ordner>` und `cargo xtask bench --path <ordner>` laufen lokal auf Kundencode; festgehalten werden nur anonyme Kennzahlen.
6. **Fuzzing** von Lexer und Parser mit `cargo-fuzz`.
7. **Benchmarks** über den Korpus in CI, zunächst ohne Schwelle (NFR-01).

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
│   │   └── profiles/          # eingebaute Profile recommended, clean
│   ├── kirigami_cli/          # Binary kirigami, veröffentlicht als Crate abap-kirigami
│   ├── kirigami_lsp/
│   ├── kirigami_mcp/
│   └── kirigami_wasm/         # Engine als WebAssembly für den Playground, nicht veröffentlicht
├── editors/vscode/            # VS Code Extension
├── site/                      # Website mit Playground (GitHub Pages)
├── tools/publish/             # gesperrte Werkzeuge zum Veröffentlichen der Extension
├── tests/fixtures/<regel_id>/ # Fixtures je Regel
├── tests/model/               # Demo-Projekt für kirigami model
├── docs/schema/               # JSON-Schemas der Ausgaben json und model
├── corpus/manifest.toml       # Öffentlicher Korpus, Quellen nie eingecheckt
├── corpus/parity/             # abaplint.json des Paritätstests
├── corpus/parity-exceptions.toml # begründete Abweichungen zu abaplint
├── tools/parity/              # gepinnte abaplint-Version (npm) für parity und bench
├── fuzz/
├── xtask/                     # corpus fetch|lex|parse, parity, bench
└── action.yml                 # GitHub Action
```

Zentrale Bibliotheken: `rowan` (Syntaxbaum), `rayon` (Parallelität), `serde` und `toml` (Konfiguration), `ignore` (Dateiauswahl mit gitignore-Mustern), `annotate-snippets` (Terminal-Ausgabe), `serde_json` (JSON und SARIF), `lsp-server` und `lsp-types` (Language Server), `serde_json` mit eigenem stdio-Transport (MCP), `insta` (Snapshot-Tests), `cargo-fuzz`.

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

### 2.2 Version und Stabilität

origami bindet `abap-syntax` von crates.io ein (ADR-0001). Deshalb hat das Crate eine eigene Versionslinie: release-please führt es als Komponente `abap-syntax` mit dem Tag `abap-syntax-vX.Y.Z` und hebt seine Version nur, wenn sich `crates/abap_syntax` ändert. Die übrigen Crates hängen über die Workspace-Abhängigkeit von genau dieser Version ab.

- **SemVer in 0.x:** Eine Patch-Version (`fix`, `perf` …) ändert die öffentliche API nicht. Eine Minor-Version (`feat` oder `!`) darf sie brechen. Der CI-Job `semver` prüft das mit `cargo-semver-checks` gegen die letzte Version auf crates.io.
- **Tokenarten:** Die Werte von `abap::TokenKind` und `cds::TokenKind` sind innerhalb einer Minor-Version fest; eine neue Tokenart ist eine Minor-Version.
- **Verhalten der Lexer:** Andere Tokengrenzen für dieselbe Eingabe gelten wie eine API-Änderung, weil origami seine Selbstprüfung auf den Tokens aufbaut.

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

4. **Makro-Expansion (`abap::macros`):** `macros::expand` baut wie abaplint zu jedem Aufruf eines in derselben Quelle definierten Makros die Anweisungen seines Rumpfs: aus dessen Tokens (ohne Kommentare und Pragmas), ein Kettensatz als eine Anweisung je Teil, Tokens mit einem Leerzeichen getrennt, außer sie berühren sich; `&1` … `&9` werden durch die Argumente ersetzt (sich berührende Tokens des Aufrufs bilden ein Argument). Aufrufe in einer Expansion werden mit expandiert, außer das Makro wird gerade expandiert. Das Ergebnis ist eine Kopie der Quelle, in der die Expansion jedes Aufrufs, eine Anweisung je Zeile, hinter dem Aufruf steht (bei einem Kettensatz hinter der Kette), am Anfang der nächsten Zeile, wenn auf der Zeile des Aufrufs nur noch Leerraum oder ein Kommentar folgt. `Expansion` bildet Positionen der Kopie auf die Quelle ab: Außerhalb der Expansionen ist der Text die Quelle, verschoben; alles in einer Expansion gehört zu ihrem Aufruf. Die erste Definition eines Namens gilt. `parse_with_macros` und `expand_with` nehmen zusätzlich Makros an, die anderswo definiert sind (Kap. 6).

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
- Pragmas und Pseudo-Kommentare stehen als Tokens an ihrer Stelle; opake Rümpfe (AMDP, `EXEC SQL`, Makrodefinitionen) als ein `Opaque`-Token. Ein Kommentar am Zeilenende gehört zum Knoten davor (der Anweisung); ein Pragma, hinter dem die Anweisung weitergeht, steht außerhalb des Knotens davor (`METHOD run ##NEEDED.`: nicht im `Name`). `Statement::pragmas` liefert die Pragmas der Anweisung, bei Kettensätzen auch die des Kopfs und die hinter dem Teil.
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
- Eine Klammer in einer Bedingung kann eine geklammerte Bedingung oder einen Operanden öffnen. Der ABAP-Parser merkt sich je Anweisung, an welcher Position und Tiefe der Versuch als Bedingung gescheitert ist, samt dem weitesten erreichten Token, und versucht ihn dort nicht erneut; sonst wüchse die Laufzeit bei verschachtelten Klammern exponentiell.
- Sprachversion: Der Parser kennt die Syntax von S/4HANA (bis SAP_BASIS 8.16); Konstrukte, die in der konfigurierten Version nicht erlaubt sind, meldet eine Regel, nicht der Parser.

## 4. Semantische Analyse (`kirigami_semantic`)

- **abapGit-Dateinamen:** `abapgit::classify` liest aus `<name>.<typ>[.<teil>].<endung>` Objekttyp (`CLAS`), Objektname (Großbuchstaben, `#` wird `/`), Teil (`locals_imp`, `testclasses`, `screen_0100`, Include einer Funktionsgruppe) und Sprache (ABAP, Ablauflogik, CDS-Dialekt, XML, JSON für Metadaten im ABAP File Format). Eine Datei ohne Typ (`report.abap`, `zi_a.asddls`) gilt als Programm bzw. als das CDS-Objekt ihrer Endung, damit sich auch Einzeldateien prüfen lassen.
- **Registry:** alle Objekte aus Quellen und Abhängigkeiten mit Typ, Name und ihren Dateien (Hauptdatei zuerst). Ein Objekt des Projekts verdeckt ein gleichnamiges Objekt einer Abhängigkeit.
- **Dateiinfo (`FileInfo`):** je ABAP-Datei die Klassen- und Interface-Definitionen (Methoden mit Sichtbarkeit, `ABSTRACT`, `REDEFINITION`, `DEFAULT IGNORE/FAIL`, `FOR TESTING`, implementierte Interfaces mit `ABSTRACT METHODS`, `ALL METHODS ABSTRACT` und `PARTIALLY IMPLEMENTED`, Aliase, Attribute mit Sichtbarkeit, `READ-ONLY` und Art (Instanz, statisch, Konstante), die Konstanten von Klassen mit Typname und Wert, Oberklasse, `FOR TESTING`, `DURATION`/`RISK LEVEL`) und die Klassen-Implementierungen mit ihren Methoden sowie die `INCLUDE`-Anweisungen; aus den XML-Metadaten, ob ein Programm ein Include ist, die Klassenkategorie (`CATEGORY`), die Proxy-Markierung (`CLSPROXY`) der Bereich eines Pflegeobjekts (`TOBJ`, `AREA`), ob ein Programm ein Modulpool ist, die Beschreibung einer Klasse oder eines Interfaces (`DESCRIPT`) die Nachrichten einer Nachrichtenklasse (`T100`, Modul `xml`), die Festwerte einer Domäne (`DD07V`), ob eine Klasse `WITH_UNIT_TESTS` setzt, die Includes einer Funktionsgruppe (`INCLUDES`), die Dynpro-Nummern eines Programms oder einer Funktionsgruppe für Tabellen `CLIDEP` und die Schlüsselfelder bis zum ersten Nicht-Include (Mandantenabhängigkeit), aus Datendefinitionen den Entitätsnamen und `@AbapCatalog.sqlViewName` (nicht für `extend`); aus den Quellen außerdem die Namen der Forms, ob eine Klasse global (`PUBLIC`) oder `FINAL` ist, die erste Anweisung einer ABAP-Datei (Kommentare zählen mit, wie bei abaplint) und von der Engine, ob die Datei Syntaxfehler hat. `Registry::info(datei)` und `Registry::files_of(objekt)`, `Registry::find(typ, name)` und `Registry::first_file(objekt)` (die Datei, auf der Befunde zum ganzen Objekt stehen: Hauptdatei, sonst Metadaten) geben Regeln objektübergreifenden Zugriff; die Infos werden parallel vor den Regeln berechnet. `Registry::include_graph()` baut beim ersten Aufruf den Include-Graphen des Laufs (Modul `includes`, wie abaplints `IncludeGraph`: Programme, Includes von Funktionsgruppen, Klassen- und Typgruppen-Dateien als Knoten, `INCLUDE` als Kante) mit den Befunden an `INCLUDE`-Anweisungen (nicht gefunden, Hauptprogramm, Zyklus) und der Frage, ob ein Include von keinem Hauptprogramm erreicht wird; `set_info` verwirft ihn.
- **Symbole (`symbols`):** `FileInfo.symbols` hält je ABAP-Datei die Deklarationen (`DATA`, `CLASS-DATA`, `CONSTANTS`, `STATICS`, `FIELD-SYMBOLS`, `TYPES`, Inline-Deklarationen, `TABLES`, `PARAMETERS`, `SELECT-OPTIONS`, `RANGES`, Parameter von Methoden und Forms, Werte von `BEGIN OF ENUM`, Variablen von `FOR`, `LET` und `INIT`) mit ihrem Besitzer: lokal (Methode, Form, Funktionsbaustein, Konstruktorausdruck), global (Programm, Funktionsgruppe, Typgruppe) oder Element einer Klasse oder eines Interfaces (Attribut, Typ, Methodenparameter). Die Analyse geht über Namen, nicht über Typen: Ein Name in einer Prozedur löst sich auf die innerste lokale Deklaration auf; sonst bleibt er *frei* und wird mit seinem Ort (Programm, Klasse oder Interface, Prozedur) festgehalten. Typen und Daten haben getrennte Namen (Typnamen stehen in `TypeName`, außer nach `LIKE`). Namen nach `->`, `=>` und `~` sind Komponenten, mit der Klasse davor, wenn sie als Name dasteht. Formale Parameter (`meth( name = … )`, außer in `boolc`, `boolx`, `xsdbool`), Strukturkomponenten nach `-`, der Name, den eine Anweisung definiert (`CLASS a DEFINITION`), Schlüsselwortwerte in Zeichenketten-Templates (`TIME = ISO`) und der `SELECT` von `OPEN CURSOR` (abaplint liest ihn nicht) zählen nicht; `RETURN wert` schreibt den `RETURNING`-Parameter, Wörter in Makrorümpfen können jeden Namen meinen. `symbols::closure` liefert die Dateien, die globale Daten und lokale Klassen teilen (Objekt, bei Programmen mit Includes und Rahmenprogrammen); `Registry::files_mentioning(name)` die Projektdateien, die einen Namen frei oder als Komponente nennen (inkrementell im Editor gepflegt). Regeln (`kirigami_rules::unused`) lösen freie Namen auf: globale Daten im Closure, Attribute und Parameter in der Klasse und ihren Unterklassen, bei globalen Klassen projektweit.
- **Typen:** `types::Type` bildet abaplints Typen nach: eingebaute elementare Typen mit Länge und Dezimalen, generische Typen, Strukturen, interne Tabellen mit Art, Schlüsseln, Kopfzeile und `RANGE`, Daten- und Objektreferenzen, Aufzählungen sowie *void* (außerhalb des Fehler-Namensraums nicht gefunden, etwa SAP-Objekte ohne Abhängigkeit) und *unbekannt* (im Fehler-Namensraum nicht gefunden). `typeref` liest Typisierungen wie geschrieben (`TYPE`, `LIKE`, `TYPE TABLE OF`, `OCCURS` als Standardtabelle mit Standardschlüssel), `typing::Typer` löst sie auf: eingebaute Typen, lokale und globale Typen von Programmen, Klassen und Interfaces (mit Vererbung und Aliasen), Typgruppen, `SYST` und das Dictionary (`ddic::Ddic`: Domänen, Datenelemente, Tabellen, Tabellentypen und Views aus den abapGit-Metadaten). `exprtype::FileTyper` gibt je Datei den Typ von Ausdrücken und Datenobjekten an einer Stelle: Namen lösen sich auf die dort sichtbare Deklaration auf, Inline-Deklarationen übernehmen den Typ ihrer Quelle (auch `ASSIGN … TO FIELD-SYMBOL(<fs>)`), Methodenaufrufe den `RETURNING`-Parameter, Konstruktorausdrücke ihren Typ. Integer-Literale sind Knoten `Literal` mit Token `Number`.
- **Funktionsbausteine:** `FunctionModule.typed` hält die Parameter (`IMPORT`, `EXPORT`, `CHANGING`) mit Richtung, Referenzübergabe und Typ (`TYP`, sonst `DBFIELD`) aus den Metadaten der Funktionsgruppe.
- **Datendefinitionen:** `FileInfo.cds` (`CdsInfo`) hält für eine Datendefinition ohne Parserfehler die Art (View-Entität, DDIC-basierter View, Projektion, Sonstiges), `ROOT`, `WRITABLE`, die Felder des Ergebnisses ohne Assoziationen, die ausgegebenen Assoziationen, die Parameter und die Ziele von Kompositionen und Assoziationen `to parent`, damit Regeln andere Datendefinitionen prüfen können, ohne sie zu parsen.
- **Unbekanntes:** ist ein Objekt weder in den Quellen noch in den Abhängigkeiten, gilt es als unbekannt; Regeln behandeln das ohne Abhängigkeiten tolerant (keine Meldung).
- Die Registry ist nach dem Aufbau unveränderlich und wird von allen Regel-Durchläufen parallel gelesen. Im Editor wird sie je geänderter Datei aktualisiert.

## 5. Regeln (`kirigami_rules`)

Eine Datei pro Regel unter `src/rules/<regel_id>.rs` (ADR-0002). Ein Build-Script liest das Verzeichnis und erzeugt je Datei ein Modul und einen Eintrag in der Regelliste; `kirigami_rules::all()` liefert alle Regeln sortiert nach ID. Eine Regel ist eine Struktur, die ihre Optionen hält:

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LineLength { pub length: usize, pub max_issues_per_file: usize }

impl Rule for LineLength {
    fn meta(&self) -> &'static Meta { &META }
    fn interests(&self) -> Interests { Interests { abap: true, ..Interests::NONE } }
    fn check_abap(&self, file: &ast::SourceFile, cx: &mut Context<'_>) { … }
}

declare_rule!(LineLength);
```

- **Metadaten (`Meta`):** ID wie in abaplint, Titel, Gruppe (`Group`, wie im [Regelkatalog](docs/rules/abaplint-catalog.md): Syntax, Styleguide, Naming, Whitespace, …), Tags (`single_file`, `quickfix`, `styleguide`, `whitespace`, `layout` für Regeln, die die Schreibweise der Quelle prüfen), Standard-Schweregrad, Beschreibung, schlechtes und gutes Beispiel, Pragma und Pseudo-Kommentar zur Unterdrückung, Beschreibung der Optionen.
- **Optionen:** die Felder der Struktur, `serde` mit Standardwerten; Schlüssel in `snake_case`. Unbekannte Optionen sind ein Fehler. `RuleEntry::defaults` liefert die Standardwerte für Doku und `kirigami rules`.
- **Interessen (`Interests`):** ABAP-Knotenarten (`check_node`), jede ABAP-Anweisung mit Kettenteilen einzeln (`check_statement`), jede ABAP-Datei einmal (`check_abap`), jede CDS-Quelle (`check_cds`) oder jede Datei, auch unlesbare und Metadaten (`check_file`).
- **Kontext (`Context`):** die Datei (Pfad, abapGit-Name, normalisierter Text, Zeilenindex, geparster Baum oder Lesefehler, ob die Bytes mit einem UTF-8-BOM begannen), die Registry, die Einstellungen des Laufs (Sprachversion, ABAP Cloud, Fehler-Namensraum). Befunde meldet die Regel über `cx.report(span, meldung)` bzw. `cx.report_with_fix`; `cx.report_in(datei, …)` meldet in einer anderen Datei desselben Laufs (etwa eine fehlende Methode in `locals_imp`). Regeln, deren Optionen den Schweregrad einzelner Befunde wählen, setzen ihn mit `cx.set_last_severity` (etwa `xml_consistency` für Textlängen); sonst gilt der konfigurierte Schweregrad der Regel. Metadaten liest `kirigami_semantic::xml::parse` als Elementbaum (ohne Attribute, Entitäten aufgelöst) und meldet, was nicht wohlgeformt ist. Den Text eines Makrorumpfs (Token `Opaque`) zerlegt `util::opaque_tokens` wie abaplints Lexer, für Regeln, die abaplint auch dort anwendet.
- **Fix (optional):** Titel für Quickfix-Menüs, Textänderungen und ob er ohne Prüfung angewendet werden darf (`safe`).
- **Hilfen (`util`):** Bereiche von Knoten, Tokens und Anweisungen wie abaplint sie meldet (Anweisung eines Kettensatzes ab dem Kettenkopf), Schlüsselwörter suchen.
- **Datenfluss (`flow`):** `flow::Procedure` folgt abaplints `_procedure_analysis`: die Anweisungen einer Methode, Form oder eines Funktionsbausteins mit ihren Blöcken und Schleifen und die lokalen Variablen mit jedem Vorkommen als Lesen, Schreiben oder *Escape* (Adresse genommen, Feldsymbol gebunden, Typbezug, dynamisch oder eine Anweisung, die nicht nur liest). `statement_targets` nennt die Ziele einer Anweisung, auch `CONVERT … INTO DATE/TIME/STAMP` und `RESULT`, `FAILED`, `REPORTED`, `MAPPED`, `LINK` von EML-Anweisungen. Prozeduren mit Includes, nativem SQL, Testnähten, Erweiterungen oder dynamischen Teilen gelten als nicht analysierbar; Objekte mit Syntaxfehlern oder Makros prüfen die Datenflussregeln nicht (`object_supported`).
- **Zuweisbarkeit (`assign`):** `assignable_strict(quelle, ziel)` bildet abaplints `isAssignableStrict` für Variablen nach, etwa für Aktualparameter von Funktionsbausteinen.
- **Aufrufe (`calls`):** `called_method` bestimmt Klasse und Methode eines Aufrufs (`m(`, `me->m(`, `ref->m(`, `klasse=>m(`), `signature` die Parameter mit Richtung, Wertübergabe, `OPTIONAL` und `PREFERRED PARAMETER`, `arguments` die Aktualparameter mit Formalname und Gruppe (`EXPORTING`, `IMPORTING`, …).

Eine neue Regel braucht nur ihre Datei, ihren Eintrag in den Profilen, ihre Fixtures und eine Zeile in [docs/rules/README.md](docs/rules/README.md), wo auch bewusste Abweichungen von abaplint stehen.

## 6. Engine (`kirigami_engine`)

- **Dateiauswahl (`discover`):** `ignore` mit `.gitignore` (auch außerhalb eines Git-Repos) und den globalen Ausschlussmustern, versteckte Dateien werden übersprungen; behalten werden Dateien mit abapGit-Namen für ABAP, CDS und Metadaten. Eine auf der Kommandozeile genannte Datei wird immer geprüft. Ordner aus `[dependencies]` werden mitgelesen und als Abhängigkeit markiert. Pfade werden mit `/` und ohne führendes `./` gemeldet; Ausschlussmuster gelten relativ zur Wurzel der Konfiguration.
- **Eingabe ohne Dateisystem:** `check(&config, Vec<Input>)` nimmt Pfad und Bytes; so prüfen stdin, LSP und MCP einzelne Dateien.
- **Arbeitsbereich (`Workspace`):** hält geparste Dateien und ihre Dateiinfos zwischen Läufen. `update` parst nur die geänderte Datei, `remove` vergisst eine. Die Registry aller Dateien bleibt im Arbeitsbereich: Ersetzt `update` eine vorhandene Datei, ändert sich nur deren Dateiinfo, bei neuen und entfernten Dateien wird sie neu aufgebaut. `check(&config, only)` prüft alle oder nur die genannten Dateien gegen diese Registry; `object_files` nennt die Dateien desselben abapGit-Objekts. `check` ist `Workspace::new(inputs).check(config, None)`. `discover::input_for` macht aus einem Editorpuffer eine Eingabe mit Pfad relativ zur Wurzel, `discover::excluded` prüft die globalen Ausschlüsse für eine einzelne Datei.
- **Ausführung:** Lesen und Parsen parallel je Datei (`rayon`), dann Aufbau der Registry, dann je Datei parallel: Regeln für die ganze Datei, danach ein Baumdurchlauf, bei dem für jeden Knoten nur die angemeldeten Regeln laufen (Tabelle Knotenart → Regeln). ABAP-Regeln laufen wie bei abaplint nur für Quellen von Klassen, Interfaces, Programmen, Funktionsgruppen und Typgruppen (und Dateien ohne abapGit-Namen), nicht etwa für ABAP-Quellen von Web-Dynpro-Komponenten. Dateien von Abhängigkeiten werden nicht geprüft, ebenso wenig generierte Objekte (Modul `generated`, siehe `[skip_generated]` in Kap. 8); beide bleiben in der Registry. Befunde für eine andere Datei (`report_in`) bekommen deren Zeilen und Spalten und werden dort unterdrückt und einsortiert.
- **Makros:** Hat eine ABAP-Datei Makroaufrufe mit Expansion (Kap. 3.1, Schritt 4), parst die Engine zusätzlich die expandierte Kopie; aus ihr entstehen `FileInfo` und damit die Registry, und die Regeln prüfen sie, sodass expandierte Anweisungen in ihren Blöcken stehen (`method_length` zählt sie, Datenfluss und Typen sehen sie). Makros aus anderen Dateien des Programms (Includes, die Includes einer Funktionsgruppe wie das `TOP`-Include) löst `Workspace` nach dem ersten Parsen auf: Eine Datei mit Syntaxfehlern wird mit den Makros der übrigen Dateien ihrer Programme (Include-Graph, dazu alle Dateien einer Funktionsgruppe und direkt genannte Includes) neu geparst und expandiert; das Ergebnis gilt, wenn es weniger Fehler hat. Regeln des Layouts (`Meta::checks_layout`: Gruppe oder Tag `whitespace`, Tag `layout`, etwa `line_length`, `keyword_case`, `indentation`) prüfen dagegen die Quelle, wie sie dasteht. Befunde werden auf die Quelle abgebildet: Ein Befund in einer Expansion steht am Aufruf (vom Makronamen bis zum letzten Argument) und hat keinen Fix, wie bei abaplint; ein Fix, der eine Expansion berührt, entfällt; andere Fixes werden verschoben.
- **Unterdrückung (`suppress`):** Ein Befund entfällt, wenn die Anweisung, in der er beginnt, das Pragma (`##NAME`) oder den Pseudo-Kommentar (`"#EC CODE`) aus den Metadaten der Regel trägt; bei Kettensätzen zählen auch die Pragmas des Kopfs. Ausschlussmuster einer Regel schalten sie für passende Dateien ab.
- **Fehler in Regeln:** jeder Aufruf läuft unter `catch_unwind`. Scheitert eine Regel, verwirft die Engine ihre Befunde für diese Datei, ruft sie dort nicht mehr auf und meldet `internal_error` mit der Ursache; andere Regeln und Dateien laufen weiter.
- **Determinismus:** Eingaben werden nach Pfad sortiert und entdoppelt, Befunde nach Datei, Position, Regel-ID und Meldung, unabhängig von der Reihenfolge der Threads.

## 7. Befunde und Fixes

```text
Finding    { rule, span, message, fix: Option<Fix>, severity: Option<Severity> }                    # Regel → Engine
Diagnostic { rule, severity, file, span, start, end, message, fix }    # Engine → Reporter
Fix        { title, edits: Vec<TextEdit>, safe: bool }
TextEdit   { span, replacement }
```

- `span` sind Byte-Offsets im normalisierten Text; `start` und `end` sind Zeile und Spalte (1-basiert, Spalten in UTF-16-Einheiten für LSP und SARIF), berechnet über den Zeilenindex der Datei.
- Den Schweregrad setzt die Engine aus der Konfiguration, nicht die Regel.
- **`fix` (Modul `fix`):** `fix(&config, inputs)` prüft alle Dateien und nimmt je Datei die sicheren Fixes in der Reihenfolge der Befunde; ein Fix, dessen Änderungen eine schon genommene Änderung überlappen (auch zwei Einfügungen an derselben Stelle), wird verworfen. Das Ergebnis wird neu geparst: Hat eine Datei danach mehr Syntaxfehler als vorher, behält sie ihren Text und bekommt keine weiteren Fixes. Das wiederholt sich, bis kein Fix den Text mehr ändert, höchstens `MAX_ROUNDS` (10) Runden; ein zweiter Lauf ändert nichts (QS-7). Geschrieben wird in der Kodierung der Eingabe (BOM, Zeilenende, Schlussnewline). `FixOutcome` enthält die geänderten Dateien (vorher, nachher, Zahl der Fixes) und die verbleibenden Befunde; Dateien von Abhängigkeiten werden nie geändert. `apply_edits` wendet nicht überlappende Änderungen auf einen Text an, für LSP und MCP.

## 8. Konfiguration

```toml
# kirigami.toml
extends = "clean"                  # recommended | clean | all
version = "v816"                   # v750 … v758, v816 (Standard)
cloud = false                      # ABAP Cloud
error_namespace = "^(Z|Y|LCL_|TY_|LIF_)"  # eigene Objekte (Standard wie abaplint)
paths = ["src"]                    # was ohne Pfade auf der Kommandozeile geprüft wird
exclude = ["src/generated/**"]
no_issues = ["src/zlegacy.fugr.*"] # gelesen und bekannt, aber ohne Befunde

[dependencies]
local = { path = "../deps" }
sap = { git = "https://github.com/abaplint/deps", rev = "…" }

[rules.line_length]
severity = "warning"               # error | warning | info
length = 120
exclude = ["src/legacy/**"]

[rules.obsolete_statement]
enabled = false

[skip_generated]                   # generierte Objekte nicht prüfen (alle true)
gateway_classes = true             # *_MPC/*_DPC des Push-Modells, SADL-Exposure
persistent_classes = true          # Kategorie 10/11 und Klassen unter einem Agenten
function_groups = true             # Funktionsgruppen von Pflegedialogen (TOBJ)
proxy_classes = true               # CLSPROXY in der Klassen-XML
proxy_interfaces = true            # CLSPROXY in der Interface-XML
bopf_interfaces = true             # Interfaces mit /BOBF/IF_LIB_CONSTANTS

[catalog]                          # nur für kirigami model (Kap. 17)
path = "released-objects.json"     # lokaler Freigabekatalog, relativ zur Wurzel
```

- **Suche:** `--config`, sonst `kirigami.toml` im ersten geprüften Ordner und seinen Eltern; ihr Ordner ist die Wurzel. Gibt es keine, aber eine `abaplint.json` in diesen Ordnern, importiert `Config::resolve` sie (wie `kirigami import`), schreibt die `kirigami.toml` daneben und nutzt sie; Warnungen und ein Hinweis gehen auf stderr, im Language Server als Meldung. Lässt sich die Datei nicht schreiben, gilt der Import aus dem Speicher. `--no-abaplint-config` schaltet das ab. Mit `--strict-import` (auch bei `kirigami import`) sind nicht übernommene Einstellungen ein Fehler (Exit-Code `2`) statt einer Warnung, und es wird nichts geschrieben. Eine `.json`-Datei bei `--config` wird als abaplint-Konfiguration gelesen, ohne zu schreiben. Ohne Datei gilt `recommended` mit dem Arbeitsverzeichnis als Wurzel.
- **Pfade und `no_issues`:** `paths` (relativ zur Wurzel) wird geprüft, wenn die Kommandozeile keine Pfade nennt. Dateien, die `no_issues` (gitignore-Muster) trifft, werden gelesen und stehen in der Registry, aber keine Regel meldet in ihnen etwas, in keiner Ausgabe und auch nicht im Language Server (abaplints `global.noIssues`).
- **Profile** liegen als TOML in `crates/kirigami_engine/profiles/` (`recommended.toml`, `clean.toml`) im selben Format wie `[rules.…]`; `all` ist jede Regel mit Standardoptionen. Nicht aufgeführte Regeln sind aus (wie `applyUnspecifiedRules: false` bei abaplint). `recommended` enthält Regeln, die Fehler und klare Probleme finden; `clean` die Regeln und Optionen des Profils [abaplint-clean-code „clean“](https://github.com/mbtools/abaplint-clean-code/blob/master/configs/clean/abaplint.json), soweit kirigami sie kennt.
- **Auflösung:** Abschnitt des Profils, darüber die Schlüssel aus der Datei. Ein Abschnitt in der Datei schaltet die Regel ein, `enabled = false` aus. `severity` überschreibt den Standard der Regel, `exclude` (gitignore-Muster) schließt Dateien für diese Regel aus; die übrigen Schlüssel sind Optionen der Regel.
- **Generierte Objekte:** Die Erkennung folgt abaplints `global.skipGenerated…`. Anders als abaplint überspringt kirigami sie standardmäßig, weil Befunde in generiertem Code nicht behebbar sind; `kirigami import` übernimmt die Schalter der `abaplint.json` (fehlend heißt dort `false`).
- **Fehler:** unbekannte Schlüssel, Profile, Versionen, Schweregrade und Optionen sind Fehler mit Ort (`rules.line_length: unknown field …`); bei unbekannten Regel-IDs mit Hinweis auf die nächstliegende ID.
- **Abhängigkeiten (Modul `deps`):** Ordner werden gelesen. Ein Git-Repository holt `deps::resolve` mit dem Befehl `git` (`fetch --depth 1` der Revision bzw. des Standard-Branches) in den Cache `<cache>/<name>-<hash>`, danach wird es wie ein Ordner gelesen. Cache: `KIRIGAMI_CACHE_DIR`, sonst der Cache-Ordner der Plattform mit `kirigami/deps`. Ein voller Commit-Hash als `rev` wird nie neu geholt, Branches, Tags und der Standard-Branch nach 24 Stunden. Ohne Netz gilt der Cache (Warnung); ohne Cache wird die Abhängigkeit mit Warnung übergangen, der Lauf geht weiter.
- **Import (Modul `import`):** `import(json)` übersetzt eine `abaplint.json` (Kommentare und Kommas vor `}`/`]` erlaubt, wie bei abaplint). Weil abaplint nur die genannten Regeln ausführt, erweitert das Ergebnis `recommended` und schaltet dessen Regeln aus, die die Datei nicht einschaltet; mit `global.applyUnspecifiedRules` erweitert es `all`. Je Regel: Schweregrad (Standard `error` wie bei abaplint), Optionen, sofern die kirigami-Regel sie kennt (Standardwerte und dokumentierte wie die Typ-Muster von `object_naming`) und der Wert passt; Standardwerte werden nicht geschrieben. Optionsnamen werden ohne Groß- und Kleinschreibung und ohne Unterstriche verglichen (`exitFromSQL` → `exit_from_sql`). abaplint ersetzt die Standardoptionen einer Regel durch das Objekt der Datei, eine fehlende Option ist dort `undefined`: eine boolesche, die das Objekt nicht nennt, wird als `false` geschrieben (`"regel": true` behält die Standardwerte); fehlt eine andere, schaltet der Import die Regel aus, wenn abaplint dann nachweislich nichts meldet (Tabelle `UNSET_INERT`, gemessen mit abaplint 2.120.146 auf dem Korpus), übergeht sie still, wenn sich nichts ändert (`UNSET_SAME`), und warnt sonst, dass kirigami seinen Standardwert nimmt. `object_naming` ohne Typ-Muster ist aus, wie bei abaplint. Weiter: `exclude` und `global.exclude` aus abaplints regulären Ausdrücken in gitignore-Muster, soweit es einfache Pfade sind (`/src/legacy/` → `**/src/legacy/**`, `zcl_a\.clas` → `*zcl_a.clas*`, `^/src/z.*` → `/src/z*`; nur `^` verankert, weil abaplint im ganzen Pfad sucht), `global.noIssues` (→ `no_issues`), `global.files` (der Ordner vor dem ersten Platzhalter → `paths`), `syntax.version` als Text oder Objekt `{release, language}` (`Cloud` → `cloud = true`, Versionen vor v750 → `v750`, neuere als v816 und `Newest` → `v816` mit Warnung), `syntax.errorNamespace` (→ `error_namespace`, sofern nicht der Standard), `global.skipGenerated…` (→ `[skip_generated]`) und `dependencies` (`url` → `git`, sonst `folder` → `path`). Alles andere steht als Kommentar `# not imported: …` in der Datei und kommt als Warnung zurück; Regeln, die kirigami noch nicht hat, stehen gesammelt am Ende, `check_syntax` mit eigener Warnung (ADR-0004). Das Ergebnis wird vor der Rückgabe geladen.

## 9. Ausgabe

`report::render(format, report, config, color)`:

| Format | Zweck |
|---|---|
| `pretty` (Standard) | Codeausschnitt mit Markierung über `annotate-snippets` wie bei rustc, Regel-ID, Meldung, Hinweis auf einen Fix; am Ende eine Zusammenfassung (`2 errors, 1 warning in 14 files`). Farbe bei Terminal ohne `NO_COLOR` oder mit `--color always`. |
| `compact` | Eine Zeile je Befund: `datei:zeile:spalte: schweregrad regel meldung` |
| `json` | Stabiles Schema mit Version (`version: 1`, [docs/schema/check.schema.json](docs/schema/check.schema.json)): `tool`, `summary` (Dateien, Fehler, Warnungen, Hinweise), `diagnostics` mit `rule`, `severity`, `path`, `message`, `range` (Zeile, Spalte, Offset), `fingerprint` und `fix` |
| `sarif` | SARIF 2.1.0 mit `serde_json` geschrieben: Regeln der Konfiguration mit Titel, Beschreibung, Standard-Level und `properties` (`group`, `tags` aus Gruppe und Tags der Regel; Regeln der Gruppe `security` zusätzlich mit `security-severity` auf der Skala von GitHub: `dangerous_statement` 8.0, `forbidden_kernel_write` 6.0, `no_dynamic_stuff` 5.0), Ergebnisse mit Pfad relativ zur Wurzel (`%SRCROOT%`), `partialFingerprints` (`kirigami/v1`) und Fixes; Spalten in UTF-16-Einheiten. Die CI prüft die Ausgabe gegen das Schema 2.1.0 |
| `abaplint` | abaplints JSON (`abaplint --format json`): `[{description, key, file, start: {row, col}, end, severity}]`, damit Werkzeuge auf abaplint-Basis ohne Adapter umsteigen können; `file` ist der Pfad wie in den anderen Formaten |
| `github` | Workflow-Kommandos für Annotationen in der Action: `::error file=…,line=…,col=…,endLine=…,endColumn=…,title=kirigami <regel>::<meldung>`; Hinweise werden `notice`, ein verfügbarer Fix steht hinter der Meldung |
| `agent` | Für MCP und Agenten: je Befund `datei:zeile:spalte: schweregrad regel: meldung`, die Codezeile und der nächste Schritt (sicherer Fix mit `kirigami fix`, Fix zur Prüfung oder Code ändern, mit Pragma bzw. Pseudo-Kommentar zum Unterdrücken); am Ende die Zusammenfassung |

## 10. CLI

| Befehl | Wirkung |
|---|---|
| `kirigami [check] [pfade…]` | Prüft; Standard ist das aktuelle Verzeichnis |
| `kirigami fix [pfade…]` | Wendet sichere Fixes an, schreibt die Dateien und gibt die verbleibenden Befunde aus; auf stderr `fixed N findings in M files`. `--diff` schreibt nichts und gibt einen Unified Diff aus (Exit-Code 1, wenn sich etwas ändern würde); mit `--stdin-filepath` geht der korrigierte Quelltext nach stdout |
| `kirigami import [abaplint.json]` | Erzeugt `kirigami.toml` neben der Eingabe (`--output <datei>`, `-` für stdout); eine vorhandene Datei wird nur mit `--force` überschrieben; Warnungen auf stderr, mit `--strict-import` ein Fehler ohne Schreiben |
| `kirigami model [pfade…]` | Schreibt das Projektmodell als JSON nach stdout (Kap. 17); Optionen `--statements`, `--cache-dir <ordner>`, `--changed-since <rev>`, `--root-package <name>`, dazu `--config`, `--no-abaplint-config`, `--threads`. Exit-Code `0`, auch bei Syntaxfehlern im Code; `2` bei Konfigurations- oder Aufruffehlern |
| `kirigami rules [regel]` | Listet Regeln mit Gruppe, Schweregrad und Profilen bzw. zeigt Doku, Beispiele, Optionen und Standardkonfiguration einer Regel |
| `kirigami --lsp` / `--mcp` | Startet Language Server (Kap. 12) bzw. MCP-Server (Kap. 14) über stdio |

Der **Fingerprint** (`report::fingerprints`) ist ein FNV-1a-Hash (64 Bit, hex) aus Regel, Pfad relativ zur Wurzel, dem Text der Zeile des Befunds mit zusammengefassten Leerzeichen und der Zahl gleicher Befunde davor. Zeilennummern gehören nicht dazu: Zeilen darüber einfügen ändert ihn nicht, die Zeile selbst ändern schon. Er bleibt über Patch-Releases stabil, solange sich die Regel nicht ändert.

Optionen von `check` und `fix`: `--format pretty|compact|json|sarif|github|agent|abaplint`, `--config <datei>`, `--no-abaplint-config`, `--strict-import`, `--stdin-filepath <pfad>` (Quelle von stdin, gemeldet unter diesem Pfad), `--threads <n>`, `--color auto|always|never`. Exit-Codes: `0` keine Fehler, `1` Befunde mit Schweregrad Fehler, `2` Konfigurations- oder Aufruffehler.

## 11. Tests

Kundencode wird nie eingecheckt. Alles im Repo ist öffentlicher Code mit klarer Lizenz oder selbst geschrieben.

1. **Fixtures je Regel** unter `tests/fixtures/<regel_id>/`: Positiv- und Negativbeispiele als Dateien mit abapGit-Namen, optional eine `kirigami.toml` mit Optionen (oder `<fixture>.toml` für eine einzelne Datei). Ein Unterordner ist ein Projekt: seine Dateien werden gemeinsam geprüft, für Regeln über Objektgrenzen hinweg. Der Test `fixtures` in `kirigami_engine` prüft jede Datei bzw. jedes Projekt nur mit dieser Regel und vergleicht Befunde (Bereich, Regel, Meldung) und Fixes (als Zeilen-Diff) mit dem `insta`-Snapshot in `snapshots/`; ein zweiter Test verlangt Fixtures für jede Regel. abaplint steht unter MIT; seine Testfälle dürfen mit Quellenangabe übernommen werden.
2. **Engine- und CLI-Tests:** Profile und Konfigurationsfehler, Schweregrade, Ausschlüsse, Determinismus, `internal_error` bei scheiternden Regeln, Unterdrückung; Exit-Codes, Formate, Konfigurationssuche, stdin.
3. **Parser-Tests:** erwartete Bäume (`debug_tree`) und Knotenarten für ABAP-Anweisungen, Kettensätze, Blöcke, CDS-Definitionen, Annotationen, Elemente und Fehler; Eigenschaftstests (`proptest`), dass der Baum beliebige und ABAP-ähnliche Eingaben verlustfrei wiedergibt; ein Test, dass jede Anweisungsart eine übersetzbare Grammatik hat.
4. **Öffentlicher Korpus:** `corpus/manifest.toml` mit gepinnten Commits und SPDX-Lizenz je Repo; `cargo xtask corpus fetch` lädt ihn nach `corpus/repos/`, das nie eingecheckt wird. `cargo xtask corpus lex` lext jede ABAP- und CDS-Datei, scheitert an jeder Lücke in der Token-Überdeckung und an jedem Lexer-Fehler und gibt Dateien, Zeilen und Zeit getrennt nach modernem und klassischem Code aus; `cargo xtask corpus parse` parst jede ABAP- und CDS-Datei (Ablauflogik im Modus `FlowLogic`) und scheitert an jedem Baum, der seine Quelle nicht wiedergibt, und an jedem Syntaxfehler; `--list` zeigt alle Fehler statt einer Zusammenfassung. `cargo xtask corpus lint` prüft jedes Repo als eigenes Projekt mit Profil `all`, scheitert an jedem `internal_error` und gibt Dateien, Zeilen, Gesamtzeit, die Zeit ohne Regeln und je Regel Befunde und Zeit aus (Zeit der Regel allein abzüglich der Zeit ohne Regeln, jeweils die beste von drei Läufen). `cargo xtask corpus fix` wendet die sicheren Fixes von `all` je Repo im Speicher an und scheitert, wenn ein zweiter `fix` noch etwas ändert (QS-7). Die CI ruft alle vier in jedem PR auf; eine Zeitschwelle gibt es noch nicht. Auswahl und Kandidaten: [docs/testing/corpus.md](docs/testing/corpus.md).
5. **Paritätstest:** `cargo xtask parity` lässt die in `tools/parity` gepinnte abaplint-Version (`@abaplint/cli`, Lockfile; installiert mit `npm ci`) und kirigami über jedes Repo des Korpus laufen. Er hat zwei Läufe mit derselben Konfiguration für beide Werkzeuge: `clean`, die `corpus/parity/abaplint.json` (das Profil „clean“ von abaplint-clean-code) mit Sprachversion `v816` und nur den Regeln, die kirigami kennt, und `all`, dieselbe Datei mit jeder Regel von kirigami in abaplints Standardoptionen (`"regel": true`); `--profile` wählt einen davon. abaplint liest die Konfiguration direkt, kirigami über `kirigami import`, das damit mitgetestet wird. Verglichen werden Regel, Datei und Zeile. Jeder Befund, den nur ein Werkzeug meldet, muss zu einem Eintrag in `corpus/parity-exceptions.toml` passen (Werkzeug, Lauf, Regel, Teil der Meldung, Repo, Pfad, Zeile, Makroaufruf, Parser-Fehler von abaplint in der Datei, Fehler von abaplints Syntaxprüfung im Objekt; mit Begründung). Für Letzteres läuft abaplints `check_syntax` mit; seine Befunde gelten für das Objekt der Datei und, über die `INCLUDE`-Zeilen, für Programme und ihre Includes, und sie zählen nicht als Abweichung; offene Abweichungen und Einträge, die in keinem der beiden Läufe passen, lassen den Test scheitern. Ausgegeben werden je Regel gleiche, begründete und offene Befunde, je Ausnahme die Treffer und die Laufzeiten beider Werkzeuge. Die CI ruft ihn in jedem PR auf. Die abaplint-Version wird bewusst angehoben, nicht von Dependabot.
6. **Privater Korpus:** `cargo xtask parity --path <ordner>` und `cargo xtask bench --path <ordner>` laufen lokal auf Kundencode; festgehalten werden nur anonyme Kennzahlen.
7. **Fuzzing** mit `cargo-fuzz` in einem eigenen Workspace `fuzz/`: das Ziel `lex` prüft die Lexer auf Abstürze und lückenlose Überdeckung, das Ziel `parse` den Parser auf Abstürze, Verlustfreiheit und Fehlerbereiche innerhalb der Quelle. Jeder PR fuzzt eine Minute, `fuzz.yml` jede Nacht eine Stunde mit dem Korpus als Saat und meldet Funde als Issue.
8. **Benchmarks:** `cargo xtask bench` misst je Repo das Binary `kirigami` (Release-Build, Start eingerechnet, beste von drei Läufen) mit Profil `all` und mit der Konfiguration des Paritätstests gegen die gepinnte abaplint-Version, dazu im größten Repo einen Lauf auf einem Thread gegen alle Kerne, den Editorfall (QS-2: im größten Repo werden die 20 größten Dateien einzeln geändert und gegen die Registry aller Dateien geprüft; Median und Maximum, auch in `corpus lint`) und den Höchststand des Heaps während einer Prüfung je Codezeile (Zählallokator `peak_alloc`). Ausgegeben werden die Tabelle je Repo und die Ziele aus NFR-01 (50.000 Zeilen unter 1 s, mindestens 10-mal schneller als abaplint, Editor unter 10 ms, alle Kerne, Speicher linear) als erreicht oder verfehlt. Die Kennzahlen werden mit `corpus/bench-baseline.toml` für das Betriebssystem verglichen; ist eine um mehr als 25 % schlechter, gibt es eine Warnung (`--strict` macht daraus einen Fehler), `--write-baseline` schreibt die Werte neu. Die CI misst auf Linux und macOS (Referenzsystem), der Job blockiert nicht; `--no-abaplint` lässt den Vergleich weg.
9. **Statische Prüfungen:** Neben Clippy prüft der CI-Job `korsai` den ganzen Workspace mit [korsai](https://github.com/PfauLabs/korsai) (Regeln in `Cargo.toml`, `[workspace.metadata.korsai]`; eine bewusste Ausnahme steht als `// korsai-ignore[<regel>]: <grund>` über der Zeile), `quality` prüft Lizenzen und Sicherheitsmeldungen der Abhängigkeiten mit `cargo deny`, und `semver` prüft die öffentliche API von `abap-syntax` (Kap. 2.2).

## 12. Language Server (`kirigami_lsp`)

`kirigami --lsp` startet `kirigami_lsp::run`: LSP über stdio mit `lsp-server` und `lsp-types`, synchron in einem Thread; die Regeln laufen parallel über `rayon`.

- **Start:** Wurzel ist der erste Workspace-Ordner (sonst `rootUri`, sonst das Arbeitsverzeichnis). Die `kirigami.toml` wird dort und darüber gesucht, Git-Abhängigkeiten werden aufgelöst, alle Dateien der Wurzel einmal gelesen und in einen `Workspace` geparst. Konfigurationsfehler kommen als `window/showMessage`; dann gilt `recommended`.
- **Synchronisation:** voller Text (`TextDocumentSyncKind::FULL`). `didOpen` und `didChange` ersetzen die Datei im `Workspace`; `didClose` liest sie wieder von der Platte. `workspace/didChangeWatchedFiles` liest geänderte Dateien neu; eine geänderte `kirigami.toml` oder `.gitignore` lädt alles neu.
- **Befunde:** Nach einer Änderung wird zuerst nur die Datei gegen die Registry aller Dateien geprüft und veröffentlicht, danach die Dateien ihres abapGit-Objekts gemeinsam (eine Klassendefinition meldet fehlende Methoden in `locals_imp`). Global ausgeschlossene Dateien bekommen keine Befunde. Ein Befund trägt die Regel-ID als `code` und `source = "kirigami"`; Zeilen und Spalten sind 0-basiert in UTF-16-Einheiten.
- **Code Actions:** Jeder Fix eines Befunds im angefragten Bereich wird ein `quickfix` (sichere Fixes bevorzugt). `source.fixAll.kirigami` wendet `fix` auf die Datei an und ersetzt sie als Ganzes, im Zeilenende des Puffers.
- **URIs:** nur `file:`; Pfade werden prozentkodiert, Windows-Laufwerke als `/c:/…`.

## 13. VS Code Extension (`editors/vscode`)

TypeScript mit `vscode-languageclient`, mit esbuild zu `dist/extension.js` gebündelt; das VSIX enthält keine `node_modules`.

- **Start:** beim Öffnen eines Workspace mit `.abap`-Dateien oder `kirigami.toml`. Die Extension startet `kirigami --lsp` über stdio (ohne `transport`-Angabe, damit der Client kein `--stdio` anhängt; die CLI akzeptiert `--lsp --stdio` trotzdem, wie es Language Clients mit stdio-Transport übergeben): `kirigami.path`, sonst das mitgelieferte `bin/kirigami[.exe]`, sonst `kirigami` aus dem `PATH`. Startet der Server nicht, erklärt eine Fehlermeldung die Einstellung.
- **Sprachen:** `abap` (`.abap`) und `abap-cds` (`.asddls`, `.asddlxs`, `.asdcls`, `.asbdef`, `.srvdsrv`); geprüft werden Dateien dieser Sprachen und die XML-Metadaten. Ein Dateiwächter meldet Änderungen an Quellen, Metadaten, `kirigami.toml` und `.gitignore` an den Server.
- **Einstellungen:** `kirigami.path`, `kirigami.trace.server`. **Befehle:** „kirigami: Lint Workspace“, „kirigami: Show Problems“, „kirigami: Restart Server“, „kirigami: Show Output“, „kirigami: Open Configuration“. Eine Änderung von `kirigami.path` startet den Server neu.
- **Statusleiste:** ein Eintrag rechts zeigt den Zustand des Servers (startet, läuft, gestoppt, nicht gestartet mit Fehlerhintergrund) und im laufenden Zustand das kirigami-Logo (`$(kirigami-logo)`, eine Icon-Schrift `images/kirigami-icons.woff` aus `docs/assets/logo-mono.svg`, gebaut von `scripts/icon-font.py`) und die Befunde der aktiven Datei mit dem Symbol der schwersten Stufe (`$(kirigami-logo) kirigami $(warning) 3`). Der Hover nennt Serverversion (aus `serverInfo`), Befunde der aktiven Datei und aller geprüften Dateien, die `kirigami.toml` (Suche ab dem ersten Workspace-Ordner aufwärts, wie der Server) mit ihrem Profil aus `extends`, das Binary mit seiner Herkunft und den Startfehler; Befehlslinks prüfen den Workspace, starten den Server neu, zeigen die Ausgabe oder öffnen die Konfiguration. Ein Klick öffnet das Problems-Panel. Die Hover-Verzögerung ist VS Codes `workbench.hover.delay`; eine Extension kann sie für ihren Eintrag nicht ändern (`tooltip2` ist proposed API).
- **Workspace prüfen:** „kirigami: Lint Workspace“ sendet die Anfrage `kirigami/lintWorkspace`. Der Server liest Konfiguration und Dateien neu von der Platte, prüft alle Dateien (ohne `exclude`), veröffentlicht die Befunde jeder Datei und antwortet mit `{ files, errors, warnings, infos }`. Danach prüft ein Neuladen der Konfiguration wieder alle Dateien. Sonst prüft der Server nur geöffnete Dateien und ihr abapGit-Objekt. Text und Hover entstehen in `src/status.ts` ohne `vscode`-Import, die Wahl des Binarys in `src/binary.ts`.
- **Tests:** `npm test` prüft `binary.ts` und `status.ts` mit `node:test`. `npm run test:e2e` startet mit `@vscode/test-electron` ein echtes VS Code mit der Extension und dem Binary aus `bin/` in einem temporären Workspace: Aktivierung, Start des mitgelieferten Servers in der Version der Extension, Befund und Quickfix, Statusleiste, Logo-Schrift, Lint Workspace, Neustart und ein falscher `kirigami.path`. `activate` gibt dafür `status()` zurück.
- **Icon:** `images/icon.png`, 256 px aus `docs/assets/logo-tile.svg`.
- **Build und Release:** `npm run check` (TypeScript), `npm run build` (esbuild). Die CI führt die Unit-Tests aus, baut ein VSIX für `linux-x64` mit dem Binary des Commits, prüft, dass es auf `initialize` antwortet, und führt die End-to-End-Tests unter `xvfb-run` aus. Der Release-Workflow baut je Plattform ein VSIX mit dem passenden Binary und veröffentlicht es im Marketplace und auf Open VSX; release-please hält die Version in `package.json` gleich mit `Cargo.toml`.

## 14. MCP-Server (`kirigami_mcp`)

`kirigami --mcp` startet `kirigami_mcp::run`: Model Context Protocol über stdio, JSON-RPC 2.0 mit einer Nachricht je Zeile. Das Protokoll braucht hier nur `initialize`, `ping`, `tools/list` und `tools/call`; es ist direkt mit `serde_json` umgesetzt, synchron und ohne Async-Laufzeit. Protokollversionen: `2025-11-25`, `2025-06-18`, `2025-03-26`, `2024-11-05`; verlangt der Client eine andere, antwortet der Server mit der neuesten.

| Werkzeug | Eingabe | Ergebnis |
|---|---|---|
| `check` | `paths` (Dateien und Ordner, Standard das Arbeitsverzeichnis) oder `source` mit `filename` im abapGit-Format; `format` `agent` (Standard) oder `json` | Befunde im Format `agent` bzw. JSON |
| `fix` | wie `check` | mit `source`: der korrigierte Quelltext; mit `paths`: die Dateien werden geschrieben; dazu die verbleibenden Befunde |
| `model` | `paths`, `statements`, `root_package` | Projektmodell wie `kirigami model` (Kap. 17) |
| `rules` | – | Regelliste wie `kirigami rules` |
| `rule` | `id` | Doku einer Regel wie `kirigami rules <id>` (Modul `docs` der Engine) |

- Die Konfiguration ist die `kirigami.toml` ab dem ersten Pfad bzw. dem Ordner von `filename`, sonst `recommended`; Git-Abhängigkeiten werden aufgelöst, Warnungen stehen vor dem Ergebnis.
- Fehler eines Werkzeugs (unbekannte Regel, fehlender `filename`, Konfigurationsfehler) kommen als Ergebnis mit `isError: true`, Protokollfehler als JSON-RPC-Fehler (`-32700`, `-32601`, `-32602`).
- Die Werkzeuge tragen Annotationen (`readOnlyHint`, `idempotentHint`); `fix` ist das einzige, das schreibt.

## 15. GitHub Action (`action.yml`)

Eine Composite Action im Wurzelverzeichnis, Shell `bash` auf allen Runnern.

1. **Installieren:** Mit `binary` wird dieses Binary genutzt. Sonst lädt `gh release download` das Release-Binary `kirigami-<version>-<ziel>[.exe]` für Betriebssystem und Architektur des Runners (Linux, macOS, Windows, je x86_64 und arm64) samt `.sha256` und prüft die Prüfsumme. Version: `version`, sonst der Tag der Action-Referenz (`uses: nimble-123/kirigami@v0.1.0`), sonst das neueste Release.
2. **Prüfen:** `kirigami check <paths> --format github` schreibt die Annotationen; mit `sarif` zusätzlich ein SARIF-Bericht für `github/codeql-action/upload-sarif`; ein Lauf mit `--format json` liefert die Zählungen als Ausgaben `errors`, `warnings`, `infos` und für die Job-Zusammenfassung.
3. **Ergebnis:** `fail-on` (`error` Standard, `warning`, `info`, `never`) entscheidet, ob der Schritt scheitert; Konfigurations- und Aufruffehler (Exit-Code 2) lassen ihn immer scheitern.

Eingaben: `paths` (Standard `.`), `config`, `version`, `binary`, `sarif`, `fail-on`, `token` (Standard `github.token`, zum Laden des Releases). Die CI führt die Action auf Linux und Windows mit dem Binary des Commits über `tests/action` aus.

## 16. Website und Playground (`site/`, `kirigami_wasm`)

Eine statische Seite auf Englisch, im Aufbau wie die origami-Website (Tokyo Night, Inter und Geist Mono selbst gehostet, Gläser und Kacheln), mit dem Akzent von kirigami (Orange, [docs/brand.md](docs/brand.md)). `site/build.sh` baut sie nach `site/dist`, `.github/workflows/site.yml` veröffentlicht sie bei jedem Push auf `main` über GitHub Pages; der CI-Job `site` baut sie in jedem PR.

- **`kirigami_wasm`:** die Engine für `wasm32-unknown-unknown`, ohne wasm-bindgen, mit einer C-ABI: `alloc`/`dealloc`, `lint(name, source, profile, fix)` und `rules()`; Ergebnisse als JSON (`result_len`). `lint` prüft eine Datei mit einem eingebauten Profil (`recommended`, `clean`, `all`) und liefert Befunde (Zeilen und Spalten 1-basiert, Spalten in UTF-16 wie in JavaScript), die Ausgaben `pretty`, `compact`, `json` und `sarif` und mit `fix` den Text nach `kirigami fix`. Rayon läuft im Browser auf einem Thread. `tests/smoke.mjs` prüft die ABI in Node.
- **Seite:** `worker.js` lädt `kirigami.wasm` in einem Web Worker, wärmt die Engine auf und startet sie nach einem Absturz oder einer Zeitüberschreitung neu. `render.js` macht aus Quelltext und Befunden HTML (Hervorhebung, Unterstreichungen, Diff); `fill.mjs` füllt mit demselben Code beim Bauen die Ansichten, die die Seite ohne JavaScript zeigt (Hero, Regelkatalog, Ausgaben, Fix-Diff). Die Beispiele liegen in `site/samples/`.
- **Playground:** Quelltext und abapGit-Dateiname (bestimmt Objekttyp und Sprache), Profil, Modus Check oder Fix, Ansicht Befunde oder eine der vier Ausgaben. Nichts verlässt den Browser; die Content Security Policy erlaubt nur eigene Quellen.
- **Vorschaubild:** `docs/assets/social-preview.png` wird mit `node site/og/render.cjs` (Playwright) aus `site/og/og.html` erzeugt.

## 17. Projektmodell (`kirigami model`, Modul `model`)

`kirigami model` liefert Fakten über ein Repository für Werkzeuge und Agenten, die selbst bewerten (FR-36); es meldet keine Befunde und vergibt keine Schweregrade. `Workspace::model(config, options)` nutzt die geparsten Dateien und die Registry des Lint-Laufs, aber keine Regeln. Die Ausgabe ist deterministisch (sortiert, `serde_json` mit Einrückung) und folgt [docs/schema/model.schema.json](docs/schema/model.schema.json); das Demo-Projekt `tests/model` zeigt jeden Teil, sein Modell ist ein Snapshot-Test.

| Teil | Inhalt |
|---|---|
| `version`, `kirigami`, `syntax_version` | Schemaversion (`1`), kirigami-Version, Sprachversion mit Herkunft (`config` oder `default`) |
| `totals`, `objects` | je Objekt Typ, Name, Paket, Dateien, Zeilen (Code, Kommentar, leer), Zahl der Methoden, Formroutinen und Funktionsbausteine, Anweisungen, unbekannte Anweisungen, Parse-Fehler, Einstiegspunkt, Erreichbarkeit, Prozeduren mit Kennzahlen, bei CDS und DCL deren Fakten |
| `packages` | Pakete aus `package.devc.xml`: Ordner als `id`, Name, Beschreibung, Elternpaket. Mit `FULL` in `.abapgit.xml` ist der Name der Ordner, sonst (`PREFIX`) Elternname, `_` und Ordnername, beginnend mit `--root-package` |
| `references` | Kanten mit Ort, Quelle (Objekt und Prozedur), Ziel (Art, Name, Member, Objekt, Auflösung `project`, `dependency`, `external` oder `dynamic`) und Art |
| `reachability` | Einstiegspunkte, unerreichte, nur von Tests erreichte und wegen dynamischer Aufrufe unbestimmte Objekte und Prozeduren, die dynamischen Referenzen |
| `security_facts` | je Prozedur geprüfte Berechtigungsobjekte und kritische Anweisungen, je Einstiegspunkt die auf dem Weg geprüften Objekte und die ungeschützt erreichten Anweisungen |
| `catalog`, `changed`, `statements` | nur mit Katalog, `--changed-since` bzw. `--statements` |

- **Anweisungsstrom (`statements`):** je Datei die Anweisungen der Quelle mit stabilem Namen der Art (Knotenart ohne `Stmt`, unbekannte als `Unknown`), Anfang und Ende (Zeile, Spalte), Text mit zusammengefassten Leerzeichen und ohne Kommentare, der Art des umgebenden Blocks und bei Makroaufrufen den Arten der Expansion. Die Namen stehen in [docs/model/statement-kinds.md](docs/model/statement-kinds.md), die ein Test mit `UPDATE_DOCS=1` erzeugt und sonst vergleicht.
- **Kennzahlen (`metrics`):** je Methode, Formroutine und Funktionsbaustein `cyclomatic` (McCabe mit `AND`, `OR`, `EQUIV` und den `WHEN` von `COND`/`SWITCH`), `cyclomatic_abaplint` (wie die Regel `cyclomatic_complexity`), `cognitive` (nach G. Ann Campbell), `max_nesting`, `statements` (wie `method_length`), `lines` und `parameters`.
- **Referenzen (`refs`):** `inherits`, `implements`, `calls_static`, `calls_instance` (über die Typanalyse, auch für Ketten und Referenzvariablen auf fremde Klassen), `calls_function`, `calls_form`, `rfc` (mit `destination`, auch `STARTING NEW TASK` und `IN BACKGROUND TASK`; ein erst zur Laufzeit bekanntes Ziel hat `destination_dynamic: true` und in `destination_operand` den Operanden wie geschrieben, etwa die Variable), `call_transaction`, `submit`, `creates`, `uses_type` (Typen aus dem Lauf, höchstens einmal je Prozedur und Ziel), `uses_static` (Zugriff auf eine Konstante oder ein statisches Attribut, `zif_a=>c_max`, einer Klasse oder eines Interfaces aus dem Lauf, mit `member`, höchstens einmal je Prozedur, Ziel und Member), `db_read` und `db_write` (mit `where`, `star`, `in_loop`, `for_all_entries`; `MODIFY x FROM wa` und `DELETE x FROM wa` ohne `@` schreiben in die Datenbank, wenn kein Datenobjekt `x` deklariert ist), aus CDS `cds_source`, `cds_association`, `protects` (DCL), `exposes` (SRVD), `behavior_implementation` und `behavior_for` (BDEF), aus den XML-Metadaten `metadata` (Namen von Objekten des Projekts in Elementwerten, etwa in einer Service-Bindung oder Transaktion). Ein dynamisches Ziel ist `dynamic: true`; eine nicht auflösbare Referenz bleibt als `external` erhalten.
- **CDS und DCL (`cds`):** Entität, Art, `root`, SQL-View, Annotationen flach (`key`, `value`), Quellen (`from`, `join`, `union`, `projection`), Assoziationen und Kompositionen mit Kardinalität und `to_parent`, Parameter, `@AccessControl.authorizationCheck` und die schützenden DCL-Rollen. Je DCL-Rolle die Grants mit Entität und Bedingungen der Art `literal_true` (auch ein Vergleich gleicher Literale wie `1 = 1`), `literal_false`, `where`, `aspect_pfcg_auth` (mit Berechtigungsobjekten), `inherit`, `projection` (auch die Projektionsregel `as projection on`), `inherit_role` (die obsolete Vererbung einer Rolle, `inherit parent_role`, mit `role`) oder `none`. Quelltext in XML-Objekten (etwa Hook-Implementierungen in ENHO) liest das Modell nicht.
- **Erreichbarkeit (`reach`):** Einstiegspunkte sind ausführbare Programme (`report`), Modulpools, Transaktionen, RFC-Bausteine (`rfc`, an der Funktionsgruppe `rfc_function`), Testmethoden und Testklassen, Methoden eines Interfaces außerhalb des Projekts (`interface_implementation`), Ereignisbehandler, Service-Bindungen, HTTP-Services und Erweiterungen. Ab ihnen folgt eine Breitensuche den Referenzen, dazu Konstruktoren, schützenden DCL-Rollen, Verhaltensdefinitionen, Implementierungen von Interfacemethoden und Redefinitionen in globalen Unterklassen. Nicht Erreichtes ist `unreachable`, oder `unknown`, wenn eine erreichte dynamische Referenz es nennen könnte; nur von Tests Erreichtes ist `test_only`; Objekttypen ohne Code und Referenzen sind `not_applicable`.
- **Sicherheitsfakten (`security`):** kritische Anweisungen sind Datenbankzugriffe, dynamisches SQL, dynamische Aufrufe, `CALL TRANSACTION`, RFC, `SUBMIT`, Dateizugriffe und Codegenerierung. `authority_check_statements` nennt jedes `AUTHORITY-CHECK` mit Zeile, Objekt und den als Literal genannten Feldern (`ID`), `authority_checks` die Objekte ohne Doppelte. `guarded` heißt: ein `AUTHORITY-CHECK` steht davor in derselben Prozedur (oder `CALL TRANSACTION … WITH AUTHORITY-CHECK`). `tainted_by` nennt die Herkunft des dynamischen Teils (`parameter`, `selection_screen`, `none`, `unknown`), über einen Datenfluss je Prozedur, der Strukturen als Ganzes behandelt. Je Einstiegspunkt folgt eine Tiefensuche den Aufrufen und Interface-Implementierungen.
- **Freigabekatalog (`catalog`, `[catalog] path`):** eine lokale JSON-Datei, entweder `{"version": 1, "objects": [{"type", "name", "state", "successor"}]}` (`type` darf fehlen) oder SAPs Liste freigegebener Objekte (`objectReleaseInfo` mit `tadirObject`, `tadirObjName`, `state`, `successors`). Externe Referenzen bekommen `release_state` und `successor`; `catalog` im Modell nennt Einträge, Treffer und externe Ziele ohne Eintrag. kirigami liefert keine Katalogdaten und lädt nichts nach.
- **Cache (`cache`, `--cache-dir`):** die Fakten, die nur aus einer Datei folgen (Zeilen, Anweisungen, Anweisungsstrom, Kennzahlen), je Datei unter einem Schlüssel aus kirigami-Version, Optionen, Pfad und Inhalt samt Makroexpansion (zwei FNV-1a-Hashes); geschrieben über eine temporäre Datei und Umbenennen. Parsen und alles, was andere Dateien braucht, wird immer berechnet; ein Lauf mit Cache gibt dieselben Bytes aus wie einer ohne. Lässt sich der Ordner nicht anlegen oder nicht beschreiben, warnt die CLI auf stderr und läuft ohne Cache weiter (Exit-Code `0`).
- **Geänderte Objekte (`--changed-since <rev>`):** die Dateien aus `git diff --name-only <rev>` und die unversionierten aus `git ls-files --others --exclude-standard`. Gerechnet wird über das ganze Projekt; ausgegeben werden die geänderten Objekte und die, die sie direkt oder indirekt referenzieren (`changed.dependents`), mit ihren Referenzen und Sicherheitsfakten.
- **Kompatibilität der Schemas** ([docs/schema/README.md](docs/schema/README.md)): Innerhalb einer `version` kommen Felder und Werte nur hinzu; Umbenennen, Entfernen oder eine andere Bedeutung erhöhen `version`. Ein Test prüft, dass das Schema jedes Feld des Demo-Modells beschreibt, die CI prüft die Ausgaben `json` und `model` gegen die Schemas.

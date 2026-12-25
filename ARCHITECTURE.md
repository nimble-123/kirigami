# Architektur: kirigami

Gliederung nach [arc42](https://arc42.org/overview). Das Dokument beschreibt den Ist-Zustand; solange kirigami aufgebaut wird, beschreibt es den Soll-Zustand, gegen den entwickelt wird. Details auf Code-Ebene stehen in [DESIGN.md](DESIGN.md).

Diagramme: erstellt mit dem [diagram-design Skill](https://github.com/cathrynlavery/diagram-design), Quellen und Build in [docs/diagrams/](docs/diagrams/).

## 1. Einführung und Ziele

### 1.1 Aufgabenstellung
kirigami ist ein Linter für ABAP und die CDS-Familie, geschrieben in Rust. Er prüft Code im abapGit-Format lokal, im Editor, in CI und für KI-Agenten, und liefert inhaltlich dieselben Befunde wie abaplint bei äquivalentem Profil, nur deutlich schneller. Die Anforderungen stehen im [PRD](PRD.md).

### 1.2 Qualitätsziele
| Priorität | Qualitätsziel | Bedeutung |
|---|---|---|
| 1 | Korrektheit | Befunde stimmen inhaltlich mit abaplint überein (PRD G1). Keine Fehlalarme ohne Konfiguration. |
| 2 | Verlässlichkeit | Kein Absturz bei beliebiger Eingabe; deterministisch und idempotent (NFR-02). |
| 3 | Performance | Mindestens 10-mal schneller als abaplint; eine Datei in unter 10 ms (NFR-01). |
| 4 | Wartbarkeit | Eine Datei pro Regel; Regeln ändern sich, ohne die Engine anzufassen (NFR-03). |

### 1.3 Stakeholder
| Rolle | Erwartung |
|---|---|
| Owner (Nils) | Schnelle, belastbare Alternative zu abaplint mit derselben Lieferkette wie origami |
| ABAP-Entwickler:innen | Sofortige Befunde und Quickfixes in VS Code |
| CI-Verantwortliche | Stabiles Qualitätstor mit SARIF und klaren Exit-Codes |
| KI-Agenten (als Nutzer) | Kompakte, eindeutige Befunde über MCP |
| KI-Agenten (als Entwickler) | Klare Dokumente, Issues und Tests, an denen sie zuverlässig arbeiten können |

## 2. Randbedingungen

### 2.1 Technisch
- Rust (Edition 2024), Cargo-Workspace; MSRV 1.100 wie origami, festgehalten in `rust-toolchain.toml`.
- Plattformen: macOS, Linux, Windows.
- Eingabe ausschließlich im abapGit-Format; kein Zugriff auf SAP-Systeme.
- Syntax-Grundlagen werden mit origami geteilt: origami bindet `abap-syntax` von crates.io ein, das deshalb eine eigene Versionslinie hat ([ADR-0001](docs/adr/0001-gemeinsame-syntax-basis-mit-origami.md)).

### 2.2 Organisatorisch
- Lizenz MIT.
- Entwicklung weitgehend mit KI-Agenten, Regeln in [AGENTS.md](AGENTS.md).
- Arbeit über GitHub Issues und Meilensteine; PRD, ARCHITECTURE und DESIGN werden in jedem PR mitgepflegt.
- Releases mit release-please; Veröffentlichung auf crates.io, GitHub Releases, Homebrew-Tap und VS Code Marketplace.

### 2.3 Konventionen
- Dokumentation auf Deutsch; README, Commit-Nachrichten und PRs auf Englisch.
- Architekturentscheidungen als ADR in `docs/adr/`.
- Diagramme mit dem diagram-design Skill und dem Profil [`kirigami`](docs/diagrams/style-kirigami.md).

## 3. Kontextabgrenzung

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/kontext-dark.svg">
  <img alt="kirigami im Systemkontext: Entwickler:innen über LSP, CI-Pipelines über die CLI und KI-Agenten über MCP rufen kirigami auf; kirigami liest das abapGit-Repo, lädt Abhängigkeiten und importiert einmalig eine abaplint.json." src="docs/assets/kontext.svg" width="860">
</picture>

### 3.1 Fachlicher Kontext
| Nachbar | Eingabe an kirigami | Ausgabe von kirigami |
|---|---|---|
| Entwickler:in (VS Code) | Geöffnete Dateien, Speichern, Quickfix-Anfragen | Befunde, Quickfixes |
| CI-Pipeline | Verzeichnis, Konfiguration | Befunde als Text oder SARIF, Exit-Code |
| KI-Agent | Dateien oder Code-Ausschnitte | Kompakte Befunde mit nächstem Schritt |
| abapGit-Repo | ABAP-, CDS- und Metadaten-Dateien, `kirigami.toml` | Korrigierte Dateien bei `kirigami fix` |
| Abhängigkeiten | Beschreibungen von SAP-Standardobjekten (Git-Repos oder Ordner) | – |
| abaplint.json | Vorhandenes Profil (einmalig beim Import) | `kirigami.toml` |

### 3.2 Technischer Kontext
| Kanal | Technik |
|---|---|
| CLI | Ein Binary `kirigami`; Unterbefehle `check` (Standard), `fix`, `import` |
| Editor | Language Server Protocol über stdio, gestartet von der VS Code Extension |
| Agenten | Model Context Protocol über stdio (`kirigami --mcp`) |
| CI | GitHub Action, SARIF-Upload in Code Scanning |
| Dateisystem | Lesen der Quellen, Schreiben bei `fix` und `import` |
| Netzwerk | Nur zum Laden von Abhängigkeiten aus Git-Repos über den Befehl `git`; Ergebnis wird lokal zwischengespeichert |

## 4. Lösungsstrategie

| Ziel | Ansatz |
|---|---|
| Korrektheit | Vollständiger, verlustfreier Syntaxbaum (CST) für jede Anweisung; Paritätstest gegen eine gepinnte abaplint-Version auf öffentlichem Korpus |
| Verlässlichkeit | Fehlertoleranter Parser, der nie abbricht; Fuzzing; keine `panic` im Produktionscode |
| Performance | Native Rust-Implementierung; Lexen, Parsen und Regeln parallel je Datei; ein Durchlauf je Baum für alle Regeln |
| Wartbarkeit | Eine Datei pro Regel, Registrierung zur Compile-Zeit, Regeln melden sich für Knotentypen an |
| Wiederverwendung | Syntax-Grundlagen in einem mit origami geteilten Crate |
| Umstieg | Import von `abaplint.json`, Unterdrückung über dieselben Pragmas und Pseudo-Kommentare wie abaplint |

## 5. Bausteinsicht

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/bausteine-dark.svg">
  <img alt="Schichten von kirigami: Schnittstellen (CLI, LSP, MCP), Engine, Regeln, Semantik, Parser und die mit origami geteilte Syntax-Basis." src="docs/assets/bausteine.svg" width="860">
</picture>

### 5.1 Ebene 1: Crates
Jede Schicht nutzt nur Schichten unter sich.

| Crate | Verantwortung |
|---|---|
| `abap-syntax` | Quelltext und Zeilenindex, Lexer für ABAP und CDS, Tokens, Kommentare, Pragmas, Diagnose-Grundtypen. Geteilt mit origami, das die Lexer über crates.io nutzt; eigene Version, API-Prüfung mit `cargo-semver-checks`. |
| `kirigami_parser` | Fehlertoleranter Parser, verlustfreier Syntaxbaum (CST) für ABAP-Anweisungen, CDS-Quellen und BDEF |
| `kirigami_semantic` | Objekt-Registry über alle Dateien und Abhängigkeiten, Symbole, Typen, Objektbezüge |
| `kirigami_rules` | Alle Regeln, eine Datei pro Regel, mit Metadaten und optionalem Fix |
| `kirigami_engine` | Konfiguration und Profile, Dateiauswahl, Ausführung der Regeln, Unterdrückung, Fixes, Reporter, Projektmodell (`model`) |
| `kirigami_cli` | Binary `kirigami` (Paket `abap-kirigami`, weil der Name `kirigami` auf crates.io vergeben ist): Befehle, Terminal-Ausgabe, Exit-Codes |
| `kirigami_lsp` | Language Server für die VS Code Extension |
| `kirigami_mcp` | MCP-Server für Agenten |
| `kirigami_wasm` | Engine als WebAssembly mit kleiner C-ABI für den Playground der Website; nicht veröffentlicht |

Dazu kommen außerhalb des Rust-Workspaces die VS Code Extension (`editors/vscode`, startet `kirigami --lsp`), die gesperrten Veröffentlichungswerkzeuge für sie (`tools/publish`) die GitHub Action (`action.yml`) und die Website mit Playground (`site/`, veröffentlicht über GitHub Pages unter <https://nimble-123.github.io/kirigami/>).

## 6. Laufzeitsicht

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/ablauf-dark.svg">
  <img alt="Sechs Schritte eines Lint-Laufs: Finden, Lexen und Parsen, Semantik, Regeln, Filtern, Ausgeben; die Regeln sind der Kern." src="docs/assets/ablauf.svg" width="860">
</picture>

### 6.1 Lint-Lauf über ein Repository
1. **Finden:** `kirigami.toml` suchen, Profil und Überschreibungen auflösen, Dateien unter Beachtung von `.gitignore` und Ausschlussmustern sammeln.
2. **Lexen und Parsen:** je Datei parallel; jede Datei ergibt einen CST, auch bei Syntaxfehlern.
3. **Semantik:** Objekt-Registry aus allen Dateien und den Abhängigkeiten aufbauen. Dieser Schritt braucht alle Bäume.
4. **Regeln:** je Datei parallel ein Durchlauf über den Baum; jede Regel wird nur für die Knotentypen aufgerufen, für die sie sich angemeldet hat. Objektübergreifende Regeln lesen die Registry.
5. **Filtern:** Pragmas, Pseudo-Kommentare und Ausschlüsse je Regel anwenden; Befunde stabil sortieren.
6. **Ausgeben:** Reporter für Terminal, JSON oder SARIF; Exit-Code nach höchstem Schweregrad.

### 6.2 Eine Datei im Editor
Die Extension startet `kirigami --lsp` als Language Server. Beim Öffnen und Ändern einer Datei wird nur diese neu geparst und zuerst allein geprüft, danach mit den übrigen Dateien ihres Objekts; die geparsten Dateien des Workspace bleiben im Speicher, die Registry entsteht je Prüfung aus ihren Dateiinfos. Quickfixes kommen als Code Actions aus den Fixes der Regeln, „Fix all“ aus `kirigami fix`.

### 6.3 `kirigami fix`
Wie der Lint-Lauf, danach werden die Fixes der gefundenen Befunde angewendet, sich überlappende Fixes verworfen und das Ergebnis erneut geparst. Ein Fix, nach dem die Datei nicht mehr fehlerfrei parst, wird nicht geschrieben.

### 6.4 `kirigami import`
Liest eine `abaplint.json`, ordnet Regeln und Optionen den kirigami-Regeln zu, übernimmt Abhängigkeiten und schreibt eine `kirigami.toml`. Nicht übertragbare Einstellungen werden als Kommentar in der Datei und als Warnung ausgegeben.

### 6.5 `kirigami model`
Finden, Lexen und Parsen und Semantik wie beim Lint-Lauf, aber ohne Regeln. Danach entstehen je Datei parallel die Fakten, die nur die Datei brauchen (Zeilen, Anweisungen, Kennzahlen, Anweisungsstrom; aus dem Cache, wenn er den Inhalt kennt), und die Fakten, die die Registry brauchen (Referenzen, CDS und DCL, Einstiegspunkte, Sicherheitsfakten). Über alle Dateien folgen der Referenzgraph, die Erreichbarkeit ab den Einstiegspunkten, der Abgleich mit dem Freigabekatalog und die Sicherheitsfakten je Einstiegspunkt. Das Ergebnis ist ein JSON-Dokument nach `docs/schema/model.schema.json` (DESIGN Kap. 17).

## 7. Verteilungssicht

| Artefakt | Kanal |
|---|---|
| Crates | crates.io (`cargo install abap-kirigami`) |
| Binaries macOS, Linux, Windows mit `.sha256` | GitHub Releases |
| Homebrew-Formel | Tap `nimble-123/tap` |
| VS Code Extension (`.vsix`, enthält oder lädt das Binary) | VS Code Marketplace und GitHub Releases |
| GitHub Action | `action.yml` im Repo |

Releases erzeugt release-please aus Conventional Commits. Die Workflows nutzen die Repo-Secrets `RELEASE_PLEASE_TOKEN`, `CARGO_REGISTRY_TOKEN` und `HOMEBREW_TAP_TOKEN`. Ablauf, Zielplattformen und Secrets: [docs/releasing.md](docs/releasing.md).

## 8. Querschnittliche Konzepte

### 8.1 Syntaxbaum
Verlustfreier CST: jedes Zeichen der Quelle, auch Leerraum und Kommentare, gehört zu genau einem Token im Baum. Typisierte Zugriffe darüber erleichtern Regeln das Lesen. Fehlerhafte Stellen werden als Fehlerknoten eingehängt, der Rest des Baums bleibt nutzbar.

### 8.2 Diagnosen
Ein Befund hat Regel-ID, Schweregrad (Fehler, Warnung, Hinweis), Datei, Bereich (Byte-Offsets, daraus Zeile und Spalte), Meldung und optional einen Fix. Reihenfolge: Datei, Position, Regel-ID.

### 8.3 Konfiguration
`kirigami.toml` im Projektwurzelverzeichnis; `extends` wählt ein eingebautes Profil, Abschnitte je Regel setzen Schweregrad, Optionen und Ausschlüsse. Ohne Datei gilt `recommended`.

### 8.4 Unterdrückung
Pragmas und Pseudo-Kommentare in der Semantik von abaplint; Ausschlüsse ganzer Dateien über gitignore-Muster, global und je Regel.

### 8.5 Abhängigkeiten
Standardobjekte kommen aus Git-Repos oder Ordnern, die in der Konfiguration stehen. Fehlen sie, gilt Unbekanntes nicht als Fehler.

### 8.6 Fehlerbehandlung
Kein Abbruch wegen Eingabedaten. Interne Fehler einer Regel werden als eigener Befund gemeldet, die übrigen Regeln laufen weiter.

### 8.7 Tests
Fixtures je Regel mit Snapshots, öffentlicher Korpus mit gepinnten Commits, Paritätstest gegen abaplint, Fuzzing, Benchmarks, statische Prüfung des ganzen Workspaces mit korsai und API-Prüfung von `abap-syntax`. Details in [DESIGN.md](DESIGN.md) Kap. 11.

## 9. Architekturentscheidungen

| ADR | Titel | Status |
|---|---|---|
| [ADR-0001](docs/adr/0001-gemeinsame-syntax-basis-mit-origami.md) | Gemeinsame Syntax-Basis mit origami | akzeptiert |
| [ADR-0002](docs/adr/0002-regeln-zur-compile-zeit.md) | Regeln werden zur Compile-Zeit eingebunden | akzeptiert |
| [ADR-0003](docs/adr/0003-anweisungsgrammatik-als-tabelle.md) | ABAP-Anweisungen werden über eine Grammatiktabelle geparst | akzeptiert |
| [ADR-0004](docs/adr/0004-kein-check-syntax.md) | Keine Regel `check_syntax` | akzeptiert |

## 10. Qualitätsanforderungen

### 10.1 Qualitätsbaum
- **Korrektheit:** Parität mit abaplint, keine Fehlalarme ohne Konfiguration
- **Verlässlichkeit:** Robustheit, Determinismus, Idempotenz
- **Performance:** Durchsatz im Repository, Latenz im Editor, Speicher
- **Wartbarkeit:** Regeln isoliert änderbar, agententauglich dokumentiert

### 10.2 Qualitätsszenarien
| ID | Szenario | Erwartung |
|---|---|---|
| QS-1 | Ein Repo mit 50.000 Zeilen wird mit allen Regeln der ersten Version geprüft | Unter 1 s auf einem aktuellen Mac, mindestens 10-mal schneller als abaplint |
| QS-2 | Eine Datei wird im Editor geändert | Neue Befunde in unter 10 ms |
| QS-3 | Eine Datei enthält beliebige Bytes | Kein Absturz, Befund `parser_error` |
| QS-4 | Derselbe Lauf wird zweimal ausgeführt | Identische Ausgabe, Byte für Byte |
| QS-5 | Öffentlicher Korpus mit Clean-Profil | Dieselben Befunde wie abaplint, Abweichungen dokumentiert |
| QS-6 | Eine neue Regel wird ergänzt | Neue Datei und Fixtures, keine Änderung an der Engine |
| QS-7 | `kirigami fix` läuft zweimal | Der zweite Lauf ändert nichts |

## 11. Risiken und technische Schulden

| Risiko | Maßnahme |
|---|---|
| ABAP-Grammatik ist groß und kontextabhängig | Parser schrittweise nach Häufigkeit im Korpus, Fehlertoleranz von Anfang an, Korpus und Fuzzing in CI |
| Parität hängt an abaplints Details und Eigenheiten | Gepinnte abaplint-Version, automatischer Vergleich, dokumentierte Abweichungen |
| Semantik braucht Wissen über Standardobjekte | Abhängigkeiten wie bei abaplint, standardmäßig tolerant |
| Gemeinsames Crate koppelt kirigami und origami | Eigene Versionslinie von `abap-syntax`, SemVer-Prüfung in der CI, Tokengrenzen nur mit einer Minor-Version ändern |

## 12. Glossar

| Begriff | Bedeutung |
|---|---|
| ABAP | Programmiersprache von SAP |
| ABAP Cloud | Eingeschränkte ABAP-Sprachversion für Cloud-taugliche Entwicklung |
| abapGit | Werkzeug und Dateiformat, um ABAP-Objekte in Git abzulegen |
| abaplint | Linter für ABAP in TypeScript, Vorbild für kirigamis Regeln |
| BDEF | Behavior Definition eines RAP-Business-Objekts |
| CDS | Core Data Services; Familie aus DDLS, DDLX, DCL, BDEF, SRVD |
| CST | Concrete Syntax Tree, verlustfreier Syntaxbaum inklusive Leerraum und Kommentaren |
| LSP | Language Server Protocol |
| MCP | Model Context Protocol, Schnittstelle für KI-Agenten |
| origami | Formatter für ABAP und CDS in Rust, Geschwisterprojekt |
| Pragma, Pseudo-Kommentar | Markierungen im ABAP-Code (`##…`, `"#EC …`), die Prüfbefunde unterdrücken |
| RAP | ABAP RESTful Application Programming Model |
| SARIF | Static Analysis Results Interchange Format |

# Product Requirements Document: kirigami

Owner: Nils

Dieses Dokument beschreibt Vision und Anforderungen. Wie kirigami gebaut ist, steht in [ARCHITECTURE.md](ARCHITECTURE.md) und [DESIGN.md](DESIGN.md); Arbeit und Planung stehen in GitHub Issues und Meilensteinen.

## 1. Problem und Motivation

kirigami löst dasselbe Problem wie [abaplint](https://github.com/abaplint/abaplint): statische Analyse von ABAP-Code außerhalb des SAP-Systems, lokal, im Editor und in CI. abaplint ist in TypeScript geschrieben und entsprechend langsam. kirigami ist eine schnellere Alternative in Rust. Es soll abaplint nicht ablösen, sondern eine gleichwertige Option bieten.

Vorbild ist das Geschwisterprojekt [origami](https://github.com/nimble-123/origami): origami ist die Rust-Alternative zu ABAP Cleaner, deckt dessen Regeln ab und geht darüber hinaus, etwa mit CDS-Formatierung. kirigami steht im gleichen Sinne zu abaplint. origami faltet den Code in Form, kirigami schneidet die Problemstellen heraus.

## 2. Nutzergruppen

| Gruppe | Nutzung |
|---|---|
| ABAP-Entwickler:innen | In VS Code: Befunde und Quickfixes beim Tippen; `kirigami` und `kirigami fix` im Terminal |
| CI-Pipelines | GitHub Action, SARIF für Code Scanning, Exit-Code als Qualitätstor |
| KI-Agenten, die ABAP schreiben | MCP-Server und kompakte Agenten-Ausgabe |
| Teams, die von abaplint umsteigen | Import der vorhandenen `abaplint.json` |

## 3. Ziele und Nicht-Ziele

### Ziele
- **G1 Ergebnisgleichheit mit abaplint:** Dieselbe Codebasis, einmal mit abaplint und einem abaplint-Profil, einmal mit kirigami und der entsprechenden kirigami-Konfiguration geprüft, liefert inhaltlich dieselben Befunde.
- **G2 Schneller als abaplint** durch eine native Rust-Implementierung (Zielwerte in NFR-01).
- **G3 Moderne Ausgabe:** Struktur und Darstellung der Befunde sind neu gedacht, nach aktuellen Best Practices für Rust-CLIs.
- **G4 Einfacher Umstieg:** Ein Import-Befehl übersetzt eine vorhandene `abaplint.json` in eine `kirigami.toml`.
- **G5 Gleiche Lieferkette wie origami:** VS Code Extension, Versionierung mit release-please, GitHub-Workflows, Veröffentlichung auf crates.io und Homebrew.
- **G6 Tauglich für Agentic Development:** kirigami wird weitgehend mit KI-Agenten entwickelt. Dokumente, Issues, Tests und Projektstruktur sind so klar, dass Agenten zuverlässig daran arbeiten können.

### Nicht-Ziele
- abaplint ablösen. kirigami ist eine Alternative.
- abaplints Implementierung nachbauen. abaplint ist Ideengeber für Prüfungen und Regeln; umgesetzt wird nach Rust Best Practices.
- Formatgleiche Ausgabe zu abaplint. Gleich ist nur der Inhalt der Befunde.
- `abaplint.json` direkt lesen. Der Umstieg läuft über den Import.
- ABAP-Releases vor S/4HANA (SAP_BASIS unter 7.50).
- Formatieren. Das ist Aufgabe von origami.
- Direkter Zugriff auf ein SAP-System. kirigami arbeitet auf Dateien im abapGit-Format.
- Integration in Eclipse ADT. Sie wird später geprüft.

## 4. Erfolgskriterien der ersten Version

- abaplint (gepinnte Version) und kirigami liefern auf dem öffentlichen Korpus mit dem Clean-Profil für die Regeln der ersten Version dieselben Befunde. Abweichungen sind einzeln dokumentiert und begründet.
- Die Performance-Ziele aus NFR-01 sind erreicht.
- kirigami stürzt auf dem Korpus und beim Fuzzing nie ab.
- Ein privater Korpus aus Kundencode (modern und Legacy) läuft vollständig durch, ohne Parserfehler auf gültigem Code.

## 5. Funktionale Anforderungen

Jede Anforderung hat eine stabile ID, auf die Issues und Tests verweisen.

### Eingabe und Sprachumfang
| ID | Anforderung | Umfang |
|---|---|---|
| FR-01 | Eingabe sind Verzeichnisse und Dateien im abapGit-Format. Editor und Agenten übergeben einzelne Dateien auch ohne Dateisystem (LSP, MCP, stdin). | Erste Version |
| FR-02 | ABAP ab S/4HANA (SAP_BASIS 7.50) bis 8.16, Standard ABAP und ABAP Cloud. | Erste Version |
| FR-03 | Alle Objekttypen, die im abapGit-Format vorkommen, inklusive Nachrichtenklassen, Dynpros und Dictionary-Objekten. | Schrittweise |
| FR-04 | CDS-Familie (DDLS, DDLX, DCL, BDEF, SRVD) und RAP-Artefakte (Behavior-Definitionen, Events). | Erste Version |
| FR-05 | Vollständiger, fehlertoleranter Syntaxbaum für jede Anweisung als Grundlage aller Regeln. | Erste Version |
| FR-06 | Abhängigkeiten auf SAP-Standardobjekte als Git-Repos oder Ordner in der `kirigami.toml`. Standardmäßig tolerant: ohne Abhängigkeiten werden unbekannte Objekte nicht als Fehler gemeldet. | Erste Version |

### Regeln
| ID | Anforderung | Umfang |
|---|---|---|
| FR-10 | Regeln nach dem Vorbild von abaplint, gruppiert wie dort (siehe [Regelkatalog](docs/rules/abaplint-catalog.md)). Ziel ist der vollständige Katalog. | Schrittweise |
| FR-11 | Die erste Version enthält aus jedem Bereich mindestens eine Regel: `parser_error`, `begin_end_names` (Syntax); `line_length`, `sequential_blank` (Stil); `preferred_compare_operator`, `obsolete_statement`, `method_length` (Clean ABAP); `unreachable_code`, `implement_methods` (Semantik). | Erste Version |
| FR-12 | Unterdrückung im Code über alle Pragmas (`##…`) und Pseudo-Kommentare (`"#EC …`), die abaplint versteht. Kein eigenes Format. | Erste Version |
| FR-13 | Ausschluss ganzer Dateien über Muster im gitignore-Stil, global und je Regel. Die `.gitignore` wird beachtet. | Erste Version |
| FR-14 | Automatische Korrekturen: `kirigami fix` und Quickfixes in VS Code. Jede Regel kann einen Fix mitbringen. | Erste Version |

### Konfiguration
| ID | Anforderung | Umfang |
|---|---|---|
| FR-20 | Konfiguration in einer `kirigami.toml`. | Erste Version |
| FR-21 | Eingebaute Profile `recommended`, `clean` (entspricht dem Profil [abaplint-clean-code „clean“](https://github.com/mbtools/abaplint-clean-code/blob/master/configs/clean/abaplint.json)) und `all`, wählbar mit `extends` und einzeln überschreibbar. Ohne `kirigami.toml` gilt `recommended`. | Erste Version |
| FR-22 | `kirigami import` erzeugt aus einer `abaplint.json` eine gleichwertige `kirigami.toml`, inklusive Abhängigkeiten. | Erste Version |
| FR-23 | Eigene Anforderungen von Teams (z. B. Namenskonventionen, verbotene Anweisungen) werden über Optionen eingebauter Regeln abgedeckt. | Erste Version |

### Ausgabe und Integration
| ID | Anforderung | Umfang |
|---|---|---|
| FR-30 | Terminal: farbige Darstellung mit Codeausschnitt und Markierung (Stil rustc/clippy) und eine kompakte Einzeiler-Variante. | Erste Version |
| FR-31 | JSON und SARIF; JSON-Schemas der eigenen Formate unter `docs/schema/` mit Kompatibilitätsregel, SARIF-Regeln mit Tags und `security-severity` für Sicherheitsregeln. | Erste Version |
| FR-32 | GitHub Action mit Annotationen. | Erste Version |
| FR-33 | Checkstyle bzw. JUnit für GitLab und Azure Pipelines. | Später |
| FR-34 | MCP-Server (`kirigami --mcp`) und kompakte Agenten-Ausgabe. | Erste Version |
| FR-35 | VS Code Extension auf Basis eines Language Servers. | Erste Version |
| FR-36 | Projektmodell (`kirigami model`, MCP-Werkzeug `model`): maschinenlesbare Fakten über ein Repository für Werkzeuge und Agenten, die selbst bewerten. Objekte mit Paket, Größe und Parse-Statistik; Kennzahlen je Prozedur (McCabe, kognitive Komplexität, Schachtelung); Referenzen (Aufrufe, Vererbung, Datenbankzugriffe, RFC, dynamische Aufrufe); CDS- und DCL-Fakten; Erreichbarkeit ab Einstiegspunkten und ungenutzte Objekte; Abdeckung durch `AUTHORITY-CHECK` und Herkunft von Eingaben an kritischen Anweisungen; optional der Anweisungsstrom. Ein lokaler Freigabekatalog ergänzt Referenzen auf Objekte außerhalb des Repositorys um ihren Freigabestatus. Ein Cache je Datei und `--changed-since` halten große Repositorys schnell. kirigami liefert Fakten, keine Bewertung. | Erste Version |

## 6. Nicht-funktionale Anforderungen

| ID | Merkmal | Anforderung |
|---|---|---|
| NFR-01 | Performance | Auf einem aktuellen Mac: ein Korpus von 50.000 Zeilen mit allen Regeln der ersten Version in unter 1 s (Start eingerechnet) und mindestens 10-mal schneller als abaplint mit gleichem Profil; eine Datei im Editor in unter 10 ms; alle Kerne werden genutzt; Speicher wächst linear mit der Codegröße. Benchmarks laufen in CI und blockieren erst, wenn eine Baseline festgelegt ist. |
| NFR-02 | Verlässlichkeit | Kein Absturz bei beliebiger Eingabe. Deterministisch und idempotent: gleiche Eingabe, gleiche Befunde in gleicher Reihenfolge. Befunde sind aussagekräftig und belastbar. |
| NFR-03 | Wartbarkeit der Regeln | Jede Regel ist eine eigene Datei. Regeln lassen sich hinzufügen, austauschen und pflegen, ohne die Engine zu ändern. |
| NFR-04 | Erweiterbarkeit | Die Regel-Schnittstelle lässt Plugins (z. B. WebAssembly) zu einem späteren Zeitpunkt zu. |
| NFR-05 | Testbarkeit | Fixtures je Regel, ein öffentlicher Korpus aus Open-Source-Repos und ein Paritätstest gegen abaplint. Kundencode wird nie eingecheckt. |
| NFR-06 | Implementierung | Idiomatisches Rust nach gängigen Best Practices; keine Anlehnung an abaplints Code-Struktur. |
| NFR-07 | Distribution | crates.io, Release-Binaries für macOS, Linux und Windows auf GitHub, Homebrew-Tap `nimble-123/tap`, VS Code Marketplace. |
| NFR-08 | Lizenz | MIT. |

## 7. Risiken

- Die ABAP-Grammatik ist groß und kontextabhängig: Schlüsselwörter sind keine reservierten Wörter, dazu Makros, Kettensätze und viele Sprachversionen. Der Parser ist das größte technische Risiko.
- Ergebnisgleichheit hängt an abaplints Verhalten im Detail, auch an seinen Eigenheiten. Abweichungen müssen bewusst entschieden und dokumentiert werden.
- Semantische Regeln brauchen Wissen über SAP-Standardobjekte, das nicht im Repo liegt.
